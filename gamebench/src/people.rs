//! People, shaped as soft volumes that melt together and then turned into triangles.

use crate::mesh::{mat, Mesh, Vertex};
use glam::Vec3;

struct Part {
    a: Vec3,
    b: Vec3,
    ra: f32,
    rb: f32,
    mat: u32,
}

/// Where the joints are. The person looks to -z.
pub struct Pose {
    pub hip: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    pub knees: [Vec3; 2],
}

pub fn standing() -> Pose {
    Pose {
        hip: Vec3::new(0.0, 0.95, 0.05),
        chest: Vec3::new(0.0, 1.38, -0.02),
        head: Vec3::new(0.05, 1.67, -0.09),
        hands: [Vec3::new(-0.02, 1.42, -0.62), Vec3::new(0.12, 1.4, -0.3)],
        feet: [Vec3::new(-0.17, 0.06, -0.2), Vec3::new(0.18, 0.06, 0.28)],
        knees: [Vec3::new(-0.15, 0.51, -0.14), Vec3::new(0.16, 0.5, 0.1)],
    }
}

pub fn kneeling() -> Pose {
    let mut p = standing();
    let down = Vec3::Y * 0.43;
    p.hip -= down;
    p.chest -= down;
    p.head -= down;
    p.hands = p.hands.map(|h| h - down);
    p.feet = [Vec3::new(-0.16, 0.06, -0.38), Vec3::new(0.17, 0.09, 0.42)];
    p.knees = [Vec3::new(-0.17, 0.5, -0.36), Vec3::new(0.16, 0.1, 0.0)];
    p
}

fn parts(p: &Pose, armor: bool) -> Vec<Part> {
    let mut v = Vec::new();
    let mut add = |a: Vec3, b: Vec3, ra: f32, rb: f32, mat: u32| v.push(Part { a, b, ra, rb, mat });
    let up = (p.chest - p.hip).normalize();
    let r = Vec3::X;
    add(p.hip - r * 0.07, p.hip + r * 0.07, 0.125, 0.125, mat::CLOTH);
    for s in [-1.0f32, 1.0] {
        add(p.hip + up * 0.06 + r * s * 0.045, p.chest - up * 0.02 + r * s * 0.075, 0.108, 0.108, mat::CLOTH);
    }
    add(p.chest + up * 0.05 - r * 0.13, p.chest + up * 0.05 + r * 0.13, 0.1, 0.1, mat::CLOTH);
    add(p.chest + up * 0.13, p.head - up * 0.08, 0.06, 0.055, mat::PLASTIC);
    add(p.head - Vec3::Z * 0.025 - up * 0.035, p.head + up * 0.05, 0.068, 0.088, mat::CLOTH);
    if armor {
        // Vest, pouches, helmet and knee pads.
        for s in [-1.0f32, 1.0] {
            add(p.chest - up * 0.22 + r * s * 0.065, p.chest + up * 0.05 + r * s * 0.085, 0.118, 0.122, mat::RUBBER);
        }
        // Belt, radio and a flat bag on the back.
        add(p.hip + up * 0.1 - r * 0.075, p.hip + up * 0.1 + r * 0.075, 0.122, 0.122, mat::RUBBER);
        add(p.chest + up * 0.09 + r * 0.1 + Vec3::Z * 0.1, p.chest - up * 0.04 + r * 0.1 + Vec3::Z * 0.13, 0.034, 0.034, mat::PLASTIC);
        add(p.chest - up * 0.14 - r * 0.05 + Vec3::Z * 0.12, p.chest - up * 0.14 + r * 0.05 + Vec3::Z * 0.12, 0.055, 0.055, mat::PLASTIC);
        for i in -1..=1 {
            add(p.chest - up * 0.2 + r * 0.1 * i as f32 - Vec3::Z * 0.12, p.chest - up * 0.1 + r * 0.1 * i as f32 - Vec3::Z * 0.125, 0.045, 0.045, mat::PLASTIC);
        }
        add(p.head + up * 0.07 - Vec3::Z * 0.025, p.head + up * 0.07 + Vec3::Z * 0.03, 0.108, 0.108, mat::PLASTIC);
        // Rim of the helmet, ear covers and goggles.
        add(p.head + up * 0.045 - Vec3::Z * 0.105 - r * 0.05, p.head + up * 0.045 - Vec3::Z * 0.105 + r * 0.05, 0.022, 0.022, mat::PLASTIC);
        for s in [-1.0f32, 1.0] {
            add(p.head + r * s * 0.092 + up * 0.0, p.head + r * s * 0.092 - up * 0.03, 0.034, 0.03, mat::RUBBER);
        }
        add(p.head + up * 0.012 - Vec3::Z * 0.088 - r * 0.045, p.head + up * 0.012 - Vec3::Z * 0.088 + r * 0.045, 0.027, 0.027, mat::CAR_GLASS);
        add(p.hip - r * 0.17, p.hip - r * 0.17 - up * 0.14, 0.05, 0.045, mat::PLASTIC);
    } else {
        // Hooded jacket and a bag on the back.
        add(p.head + up * 0.045 + Vec3::Z * 0.025, p.head - up * 0.08 + Vec3::Z * 0.05, 0.108, 0.1, mat::CLOTH);
        add(p.chest - up * 0.22 + Vec3::Z * 0.17, p.chest + Vec3::Z * 0.19, 0.13, 0.12, mat::PLASTIC);
    }
    for (i, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = p.chest + up * 0.07 + r * side * 0.19;
        let hand = p.hands[i];
        let mid = (shoulder + hand) * 0.5;
        let reach = ((0.29f32 * 2.0).powi(2) - shoulder.distance_squared(hand)).max(0.0).sqrt() * 0.5;
        let elbow = mid + (Vec3::NEG_Y + r * side * 0.55).normalize() * reach;
        add(shoulder, elbow, 0.068, 0.05, mat::CLOTH);
        add(elbow, hand, 0.05, 0.036, mat::CLOTH);
        add(hand, hand - Vec3::Z * 0.04, 0.045, 0.042, mat::PLASTIC);
        let hip = p.hip + r * side * 0.095 - up * 0.05;
        add(hip, p.knees[i], 0.092, 0.06, mat::CLOTH);
        add(p.knees[i], p.feet[i] + Vec3::Y * 0.08, 0.062, 0.05, mat::CLOTH);
        add(p.feet[i] + Vec3::new(0.0, 0.01, 0.05), p.feet[i] + Vec3::new(0.0, -0.01, -0.13), 0.055, 0.045, mat::PLASTIC);
        if armor {
            add(p.knees[i] - Vec3::Z * 0.035, p.knees[i] - Vec3::Z * 0.035 - Vec3::Y * 0.07, 0.062, 0.055, mat::PLASTIC);
        }
    }
    v
}

fn dist(parts: &[Part], p: Vec3) -> (f32, u32) {
    let mut d = f32::MAX;
    let mut near = f32::MAX;
    let mut m = mat::CLOTH;
    for q in parts {
        let ab = q.b - q.a;
        let t = ((p - q.a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let e = p.distance(q.a + ab * t) - (q.ra + (q.rb - q.ra) * t);
        if e < near {
            near = e;
            m = q.mat;
        }
        let k = 0.016;
        let h = (k - (d - e).abs()).max(0.0) / k;
        d = d.min(e) - h * h * k * 0.25;
    }
    // Folds in the clothes.
    if m == mat::CLOTH {
        d += ((p.y * 46.0 + (p.x * 21.0).sin() * 2.0).sin() * (p.z * 17.0 + p.y * 9.0).sin()) * 0.0042;
    }
    (d, m)
}

/// Turns the soft shape into triangles (surface nets).
fn skin(parts: &[Part], out: &mut Mesh) {
    let s = 0.019;
    let lo = Vec3::new(-0.62, -0.02, -0.85);
    let n = [66usize, 102, 78];
    let id = |x: usize, y: usize, z: usize| x + n[0] * (y + n[1] * z);
    let at = |x: usize, y: usize, z: usize| lo + Vec3::new(x as f32, y as f32, z as f32) * s;
    let mut f = vec![0.0f32; n[0] * n[1] * n[2]];
    for z in 0..n[2] {
        for y in 0..n[1] {
            for x in 0..n[0] {
                f[id(x, y, z)] = dist(parts, at(x, y, z)).0;
            }
        }
    }
    let mut vert = vec![u32::MAX; f.len()];
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let c = |k: usize| (x + (k & 1), y + (k >> 1 & 1), z + (k >> 2));
                let v: Vec<f32> = (0..8).map(|k| { let (a, b, d) = c(k); f[id(a, b, d)] }).collect();
                if v.iter().all(|a| *a < 0.0) || v.iter().all(|a| *a >= 0.0) {
                    continue;
                }
                let (mut sum, mut cnt) = (Vec3::ZERO, 0.0);
                for a in 0..8usize {
                    for bit in [1usize, 2, 4] {
                        let b = a | bit;
                        if b != a && (v[a] < 0.0) != (v[b] < 0.0) {
                            let (p, q) = (c(a), c(b));
                            sum += at(p.0, p.1, p.2).lerp(at(q.0, q.1, q.2), v[a] / (v[a] - v[b]));
                            cnt += 1.0;
                        }
                    }
                }
                let p = sum / cnt;
                let e = 0.006;
                let g = Vec3::new(
                    dist(parts, p + Vec3::X * e).0 - dist(parts, p - Vec3::X * e).0,
                    dist(parts, p + Vec3::Y * e).0 - dist(parts, p - Vec3::Y * e).0,
                    dist(parts, p + Vec3::Z * e).0 - dist(parts, p - Vec3::Z * e).0,
                );
                vert[id(x, y, z)] = out.v.len() as u32;
                out.v.push(Vertex { pos: p.into(), mat: dist(parts, p).1, normal: g.normalize_or_zero().into(), pad: 0.0 });
            }
        }
    }
    for z in 1..n[2] - 1 {
        for y in 1..n[1] - 1 {
            for x in 1..n[0] - 1 {
                let a = f[id(x, y, z)] < 0.0;
                for (b, q) in [
                    (f[id(x + 1, y, z)] < 0.0, [id(x, y - 1, z - 1), id(x, y, z - 1), id(x, y, z), id(x, y - 1, z)]),
                    (f[id(x, y + 1, z)] < 0.0, [id(x - 1, y, z - 1), id(x - 1, y, z), id(x, y, z), id(x, y, z - 1)]),
                    (f[id(x, y, z + 1)] < 0.0, [id(x - 1, y - 1, z), id(x, y - 1, z), id(x, y, z), id(x - 1, y, z)]),
                ] {
                    if a != b {
                        let q = q.map(|k| vert[k]);
                        if a {
                            out.i.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
                        } else {
                            out.i.extend([q[0], q[2], q[1], q[0], q[3], q[2]]);
                        }
                    }
                }
            }
        }
    }
}

fn rifle(out: &mut Mesh, grip: Vec3) {
    let v = |x: f32, y: f32, z: f32| grip + Vec3::new(x, y, z);
    let (m, p) = (mat::METAL, mat::PLASTIC);
    out.bevel(v(0.0, 0.045, -0.1), Vec3::new(0.045, 0.075, 0.34), 0.008, p);
    out.bevel(v(0.0, 0.05, -0.38), Vec3::new(0.05, 0.055, 0.26), 0.01, p);
    out.tube(v(0.0, 0.055, -0.5), v(0.0, 0.055, -0.72), 0.011, 10, m);
    out.tube(v(0.0, 0.055, -0.7), v(0.0, 0.055, -0.79), 0.017, 10, p);
    out.bevel(v(0.0, 0.035, 0.17), Vec3::new(0.038, 0.1, 0.22), 0.01, p);
    out.bevel(v(0.0, -0.06, -0.16), Vec3::new(0.026, 0.17, 0.06), 0.006, p);
    out.bevel(v(0.0, 0.1, -0.12), Vec3::new(0.05, 0.035, 0.36), 0.004, p);
    out.tube(v(0.0, 0.135, -0.04), v(0.0, 0.135, -0.2), 0.024, 14, p);
}

/// How far in front of the person the barrel ends, and how high up.
pub fn muzzle(p: &Pose) -> Vec3 {
    p.hands[1] + Vec3::new(0.0, 0.055, -0.82)
}

pub fn person(p: &Pose, armor: bool) -> Mesh {
    let mut m = Mesh::default();
    skin(&parts(p, armor), &mut m);
    rifle(&mut m, p.hands[1]);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_are_whole_and_face_outwards() {
        for p in [standing(), kneeling()] {
            let mut m = Mesh::default();
            skin(&parts(&p, true), &mut m);
            assert!(m.v.len() > 4000);
            assert!(m.i.iter().all(|&i| (i as usize) < m.v.len()));
            // The volume is positive only when the triangles face outwards.
            let vol: f32 = m.i.chunks(3).map(|t| { let q = |k: usize| Vec3::from(m.v[t[k] as usize].pos); q(0).dot(q(1).cross(q(2))) / 6.0 }).sum();
            assert!((0.04..0.2).contains(&vol), "volume {vol}");
        }
    }
}
