//! Builds every shape in the city from code, so nothing has to be downloaded.

use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::TAU;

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
    pub uv: [f32; 2],
    pub pad2: [f32; 2],
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub v: Vec<Vertex>,
    pub i: Vec<u32>,
}

impl Mesh {
    fn vert(&mut self, p: Vec3, n: Vec3, m: u32) -> u32 {
        self.v.push(Vertex { pos: p.into(), mat: m, normal: n.normalize_or_zero().into(), pad: 0.0, uv: [0.0; 2], pad2: [0.0; 2] });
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

}

#[cfg(test)]
mod tests {
    use super::*;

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
