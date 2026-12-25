//! Builds every shape in the city from code, so nothing has to be downloaded.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What a surface is made of. The numbers are used in `surface.wgsl`.
#[allow(dead_code)]
pub mod mat {
    pub const ASPHALT: u32 = 0;
    pub const PAVERS: u32 = 1;
    pub const BRICK: u32 = 2;
    pub const CONCRETE: u32 = 3;
    pub const METAL: u32 = 4;
    pub const PLASTER: u32 = 5;
    pub const WINDOW: u32 = 6;
    pub const PAINT: u32 = 7;
    pub const CAR_GLASS: u32 = 8;
    pub const RUBBER: u32 = 9;
    pub const CHROME: u32 = 10;
    pub const GLOW: u32 = 11;
    pub const SIGN: u32 = 12;
    pub const PLASTIC: u32 = 13;
    pub const CLOTH: u32 = 14;
    pub const SHOP: u32 = 15;
    pub const HEADLIGHT: u32 = 16;
    pub const TAILLIGHT: u32 = 17;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub mat: u32,
    pub normal: [f32; 3],
    pub pad: f32,
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}

impl Mesh {
    fn vert(&mut self, p: Vec3, n: Vec3, m: u32) -> u32 {
        self.v.push(Vertex { pos: p.into(), mat: m, normal: n.normalize_or_zero().into(), pad: 0.0 });
        self.v.len() as u32 - 1
    }

    /// Two triangles, turned so they face the way their normal points.
    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        let p = |i: u32| Vec3::from(self.v[i as usize].pos);
        let n = Vec3::from(self.v[a as usize].normal) + Vec3::from(self.v[c as usize].normal);
        let g = (p(b) - p(a)).cross(p(c) - p(a)) + (p(c) - p(a)).cross(p(d) - p(a));
        if g.dot(n) >= 0.0 {
            self.i.extend([a, b, c, a, c, d]);
        } else {
            self.i.extend([a, c, b, a, d, c]);
        }
    }

    /// Adds a copy of another mesh, moved and turned.
    pub fn add(&mut self, o: &Mesh, at: Vec3, turn: Mat3) -> &mut Self {
        let base = self.v.len() as u32;
        self.v.extend(o.v.iter().map(|v| Vertex { pos: (turn * Vec3::from(v.pos) + at).into(), normal: (turn * Vec3::from(v.normal)).into(), ..*v }));
        self.i.extend(o.i.iter().map(|i| i + base));
        self
    }

    /// A box whose edges are rounded with radius `r`, so they catch the light like real edges do.
    pub fn bevel(&mut self, at: Vec3, size: Vec3, r: f32, m: u32) -> &mut Self {
        let h = size * 0.5;
        let r = r.min(h.min_element() * 0.95);
        for axis in 0..3 {
            for sign in [-1.0f32, 1.0] {
                let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                let steps = |half: f32| if r > 0.0 { vec![-half, -half + r * 0.35, -half + r, half - r, half - r * 0.35, half] } else { vec![-half, half] };
                let (us, ws) = (steps(h[u]), steps(h[w]));
                let start = self.v.len() as u32;
                for &a in &us {
                    for &b in &ws {
                        let mut p = Vec3::ZERO;
                        p[axis] = h[axis] * sign;
                        p[u] = a;
                        p[w] = b;
                        let inner = p.clamp(-(h - r), h - r);
                        let mut n = p - inner;
                        if n.length_squared() < 1e-10 {
                            n = Vec3::ZERO;
                            n[axis] = sign;
                        }
                        let n = n.normalize();
                        let q = if r > 0.0 { inner + n * r } else { p };
                        self.vert(q + at, n, m);
                    }
                }
                let k = ws.len() as u32;
                for a in 0..us.len() as u32 - 1 {
                    for b in 0..k - 1 {
                        let i = start + a * k + b;
                        self.quad(i, i + 1, i + k + 1, i + k);
                    }
                }
            }
        }
        self
    }

    pub fn cube(&mut self, at: Vec3, size: Vec3, m: u32) -> &mut Self {
        self.bevel(at, size, 0.0, m)
    }

    /// A shape turned around the x axis. `profile` is (x, radius) from one end to the other.
    pub fn lathe_x(&mut self, at: Vec3, profile: &[(f32, f32)], seg: u32, m: u32) -> &mut Self {
        let start = self.v.len() as u32;
        // Every piece gets its own points, so hard corners stay hard.
        for w in profile.windows(2) {
            let ((x0, r0), (x1, r1)) = (w[0], w[1]);
            let n2 = Vec2::new(-(r1 - r0), x1 - x0).normalize_or_zero();
            for s in 0..=seg {
                let (sn, cs) = (s as f32 / seg as f32 * TAU).sin_cos();
                let n = Vec3::new(n2.x, cs * n2.y, sn * n2.y);
                self.vert(at + Vec3::new(x0, cs * r0, sn * r0), n, m);
                self.vert(at + Vec3::new(x1, cs * r1, sn * r1), n, m);
            }
        }
        let ring = (seg + 1) * 2;
        for p in 0..profile.len() as u32 - 1 {
            for s in 0..seg {
                let i = start + p * ring + s * 2;
                self.quad(i, i + 1, i + 3, i + 2);
            }
        }
        self
    }

    /// A tube along any direction.
    pub fn tube(&mut self, a: Vec3, b: Vec3, r: f32, seg: u32, m: u32) -> &mut Self {
        let len = a.distance(b);
        let mut t = Mesh::default();
        t.lathe_x(Vec3::ZERO, &[(0.0, 0.0), (0.0, r), (len, r), (len, 0.0)], seg, m);
        let turn = Mat3::from_quat(glam::Quat::from_rotation_arc(Vec3::X, (b - a).normalize()));
        self.add(&t, a, turn)
    }

    #[cfg(test)]
    /// A pill of height 1 (y from 0 to 1) and radius `r`, for arms, legs and bodies.
    pub fn pill(r: f32, m: u32) -> Mesh {
        let mut out = Mesh::default();
        let (rings, seg) = (12u32, 14u32);
        for i in 0..=rings {
            let a = i as f32 / rings as f32 * PI;
            let (y, rr) = (-a.cos() * r, a.sin());
            let cy = if i * 2 <= rings { r } else { 1.0 - r };
            for s in 0..=seg {
                let (sn, cs) = (s as f32 / seg as f32 * TAU).sin_cos();
                out.vert(Vec3::new(cs * rr * r, cy + y, sn * rr * r), Vec3::new(cs * rr, y / r, sn * rr), m);
            }
        }
        for i in 0..rings {
            for s in 0..seg {
                let k = i * (seg + 1) + s;
                out.quad(k, k + 1, k + seg + 2, k + seg + 1);
            }
        }
        out
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Goes through (x, y) points softly.
fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    for w in points.windows(2) {
        if x <= w[1].0 {
            return w[0].1 + (w[1].1 - w[0].1) * smooth(w[0].0, w[1].0, x);
        }
    }
    points[points.len() - 1].1
}

pub struct CarShape {
    /// Highest point of the roof.
    pub roof: f32,
    /// Where the windscreen starts and the rear window ends, along the car.
    pub cabin: [f32; 4],
    pub nose: f32,
    pub tail: f32,
    pub width: f32,
}

pub const WHEEL_Z: f32 = 1.38;
pub const WHEEL_R: f32 = 0.335;

/// A car body made of many cross sections. The front points to -z.
pub fn car(s: &CarShape) -> Mesh {
    let mut out = Mesh::default();
    let half = 2.3;
    let n = 110;
    let around = 26;
    let [c0, c1, c2, c3] = s.cabin;
    let shoulder = |z: f32| curve(&[(-half, s.nose - 0.12), (-2.0, s.nose), (c0, 0.93), (0.6, 0.97), (c3, s.tail), (2.1, s.tail - 0.02), (half, s.tail - 0.12)], z);
    let top = |z: f32| {
        let up = ((z - c0) / (c1 - c0)).clamp(0.0, 1.0);
        let down = ((c3 - z) / (c3 - c2)).clamp(0.0, 1.0);
        let k = up.min(down);
        let k = 1.0 - (1.0 - k).powf(1.55);
        let b = shoulder(z) + 0.035;
        b + (s.roof - b) * k
    };
    let wide = |z: f32| s.width * (1.0 - 0.16 * smooth(1.75, half, z.abs()) - 0.03 * smooth(0.0, 1.8, z.abs()));
    let low = |z: f32| {
        let d = (z.abs() - WHEEL_Z).abs();
        let arch = WHEEL_R + 0.065;
        let base = 0.2 + 0.09 * smooth(1.95, half, z.abs());
        if d < arch { (WHEEL_R + (arch * arch - d * d).sqrt()).max(base) } else { base }
    };
    let mut grid: Vec<Vec<(Vec3, u32)>> = Vec::new();
    for i in 0..=n {
        let z = -half + 2.0 * half * i as f32 / n as f32;
        let (sh, tp, w, lo) = (shoulder(z), top(z), wide(z), low(z));
        let cabin = tp - sh;
        // Pillars between the windows are painted.
        let pillar = (z - 0.32).abs() < 0.045 || cabin < 0.07;
        let screen = (z > c0 + 0.03 && z < c1 - 0.03) || (z > c2 + 0.03 && z < c3 - 0.05);
        let mut row = Vec::new();
        for k in 0..=around {
            let t = k as f32 / around as f32;
            // 0..0.5 door side, 0.5..0.8 side window, 0.8..1 roof to the middle.
            let (x, y, m) = if t <= 0.5 {
                let u = t / 0.5;
                let belly = (u * PI).sin();
                let inset = 0.05 * (1.0 - smooth(0.0, 0.25, u)) + 0.035 * smooth(0.7, 1.0, u);
                let crease = 0.012 * (-((u - 0.62) / 0.05).powi(2)).exp();
                (w - inset + 0.02 * belly + crease, lo.min(sh - 0.1) + (sh - lo.min(sh - 0.1)) * u, mat::PAINT)
            } else if t <= 0.8 {
                let u = (t - 0.5) / 0.3;
                let lean = 0.05 + 0.23 * (cabin / 0.45).clamp(0.0, 1.0);
                (w - 0.035 - lean * u, sh + (tp - 0.05 * (cabin / 0.45).min(1.0) - sh) * u, if pillar || !(0.12..0.93).contains(&u) { mat::PAINT } else { mat::CAR_GLASS })
            } else {
                let u = (t - 0.8) / 0.2;
                let lean = 0.05 + 0.23 * (cabin / 0.45).clamp(0.0, 1.0);
                let edge = w - 0.035 - lean;
                (edge * (1.0 - u), tp - 0.05 * (cabin / 0.45).min(1.0) * (1.0 - u).powi(3), if screen && u > 0.12 { mat::CAR_GLASS } else { mat::PAINT })
            };
            row.push((Vec3::new(x, y, z), m));
        }
        grid.push(row);
    }
    for side in [1.0f32, -1.0] {
        let p = |i: usize, k: usize| grid[i][k].0 * Vec3::new(side, 1.0, 1.0);
        let normal = |i: usize, k: usize| {
            let dz = p((i + 1).min(n), k) - p(i.saturating_sub(1), k);
            let dk = p(i, (k + 1).min(around)) - p(i, k.saturating_sub(1));
            let c = dz.cross(dk) * -side;
            if c.length_squared() < 1e-12 { Vec3::Y } else { c.normalize() }
        };
        for i in 0..n {
            for k in 0..around {
                let m = grid[i][k].1;
                let ids: Vec<u32> = [(i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)].iter().map(|&(a, b)| out.vert(p(a, b), normal(a, b), m)).collect();
                out.quad(ids[0], ids[1], ids[2], ids[3]);
            }
        }
        // Closed ends.
        for (i, dir) in [(0usize, -1.0f32), (n, 1.0)] {
            for k in 0..around {
                let (a, b) = (p(i, k), p(i, k + 1));
                let c = |q: Vec3| Vec3::new(0.0, q.y, q.z);
                let d = Vec3::Z * dir;
                let ids = [a, b, c(b), c(a)].map(|q| out.vert(q, d, mat::PAINT));
                out.quad(ids[0], ids[1], ids[2], ids[3]);
            }
        }
    }
    let w = s.width;
    // A dark floor and wheel wells, so nobody can look through the car.
    out.cube(Vec3::new(0.0, 0.42, 0.0), Vec3::new(w * 1.55, 0.36, 4.1), mat::PLASTIC);
    // Bumpers, grille, lights, mirrors, door handles and number plates.
    out.bevel(Vec3::new(0.0, 0.4, -half - 0.01), Vec3::new(1.05, 0.2, 0.07), 0.03, mat::PLASTIC);
    for i in 0..5 {
        out.bevel(Vec3::new(0.0, 0.33 + i as f32 * 0.035, -half - 0.045), Vec3::new(0.98, 0.009, 0.02), 0.004, mat::CHROME);
    }
    out.bevel(Vec3::new(0.0, 0.27, half - 0.02), Vec3::new(1.5, 0.13, 0.1), 0.04, mat::PLASTIC);
    out.bevel(Vec3::new(0.0, 0.52, half + 0.01), Vec3::new(0.5, 0.12, 0.02), 0.008, mat::CHROME);
    out.bevel(Vec3::new(0.0, 0.66, half + 0.005), Vec3::new(1.15, 0.025, 0.03), 0.01, mat::TAILLIGHT);
    for x in [-1.0f32, 1.0] {
        out.bevel(Vec3::new(x * w * 0.7, 0.585, -half + 0.03), Vec3::new(0.36, 0.085, 0.12), 0.035, mat::HEADLIGHT);
        out.bevel(Vec3::new(x * w * 0.69, 0.66, half - 0.03), Vec3::new(0.4, 0.085, 0.1), 0.03, mat::TAILLIGHT);
        out.bevel(Vec3::new(x * (w + 0.09), 0.98, c0 + 0.42), Vec3::new(0.2, 0.13, 0.1), 0.045, mat::PAINT);
        for z in [0.12f32, 1.0] {
            out.bevel(Vec3::new(x * (w - 0.012), 0.8, z), Vec3::new(0.025, 0.025, 0.17), 0.01, mat::CHROME);
        }
        out.bevel(Vec3::new(x * (w - 0.03), 0.23, 0.0), Vec3::new(0.09, 0.08, 1.85), 0.03, mat::PLASTIC);
    }
    out
}

/// A wheel around the x axis.
pub fn wheel() -> Mesh {
    let mut out = Mesh::default();
    let r = WHEEL_R;
    out.lathe_x(Vec3::ZERO, &[(-0.105, r * 0.66), (-0.115, r * 0.72), (-0.11, r * 0.92), (-0.08, r), (0.08, r), (0.11, r * 0.92), (0.115, r * 0.72), (0.105, r * 0.66)], 40, mat::RUBBER);
    out.lathe_x(Vec3::ZERO, &[(-0.1, r * 0.6), (-0.106, r * 0.68), (0.106, r * 0.68), (0.1, r * 0.6), (-0.02, r * 0.58), (-0.1, r * 0.6)], 40, mat::CHROME);
    out.lathe_x(Vec3::ZERO, &[(-0.03, 0.0), (-0.03, r * 0.5), (0.03, r * 0.5), (0.03, 0.0)], 30, mat::METAL);
    for side in [-1.0f32, 1.0] {
        for k in 0..5 {
            let turn = Mat3::from_rotation_x(k as f32 / 5.0 * TAU);
            let mut s = Mesh::default();
            s.bevel(Vec3::new(0.085 * side, r * 0.34, 0.03), Vec3::new(0.022, r * 0.6, 0.026), 0.008, mat::CHROME);
            s.bevel(Vec3::new(0.085 * side, r * 0.34, -0.03), Vec3::new(0.022, r * 0.6, 0.026), 0.008, mat::CHROME);
            out.add(&s, Vec3::ZERO, turn);
        }
        out.lathe_x(Vec3::new(0.085 * side, 0.0, 0.0), &[(-0.02, 0.0), (-0.02, 0.05), (0.02, 0.05), (0.02, 0.0)], 20, mat::CHROME);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn closed_up(m: &Mesh) {
        assert_eq!(m.i.len() % 3, 0);
        assert!(m.i.iter().all(|&i| (i as usize) < m.v.len()));
        for v in &m.v {
            assert!(v.pos.iter().chain(&v.normal).all(|x| x.is_finite()));
        }
    }

    #[test]
    fn shapes_are_sound_and_cars_have_a_sensible_size() {
        let c = car(&CarShape { roof: 1.44, cabin: [-0.95, -0.2, 0.75, 1.75], nose: 0.72, tail: 0.95, width: 0.92 });
        closed_up(&c);
        closed_up(&wheel());
        closed_up(&Mesh::pill(0.2, 0));
        let hi = c.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((1.35..1.5).contains(&hi), "roof at {hi}");
    }

    #[test]
    fn boxes_face_outwards() {
        let mut m = Mesh::default();
        m.bevel(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), 0.1, 0);
        for t in m.i.chunks(3) {
            let p: Vec<Vec3> = t.iter().map(|&i| m.v[i as usize].pos.into()).collect();
            let g = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(g.dot(p[0] + p[1] + p[2]) > -1e-6);
        }
    }
}
