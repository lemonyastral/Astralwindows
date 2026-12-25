//! The processor test: thousands of things that fall, collide and get blown away. It uses every core.
//! The work and the result are exactly the same on every PC, no matter how many cores it has.

use glam::{Quat, Vec3};
use rayon::prelude::*;

pub const BODIES: usize = 6000;
const STEP: f32 = 1.0 / 60.0;
const PARTS: usize = 4;
const ROUNDS: usize = 4;
const CELL: f32 = 0.52;
const LOW: Vec3 = Vec3::new(-11.0, 0.0, -34.0);
const SIZE: [usize; 3] = [43, 96, 86];

#[derive(Clone, Copy)]
pub struct Body {
    pub pos: Vec3,
    pub vel: Vec3,
    pub turn: Quat,
    pub radius: f32,
}

pub struct World {
    pub bodies: Vec<Body>,
    /// Cars and other things that do not move, as balls.
    solid: Vec<(Vec3, f32)>,
    start: Vec<u32>,
    list: Vec<u32>,
    pub steps: u32,
}

fn cell(p: Vec3) -> [usize; 3] {
    let q = (p - LOW) / CELL;
    [0, 1, 2].map(|i| (q[i].max(0.0) as usize).min(SIZE[i] - 1))
}
fn key(c: [usize; 3]) -> usize {
    c[0] + SIZE[0] * (c[2] + SIZE[2] * c[1])
}

impl World {
    pub fn new(solid: Vec<(Vec3, f32)>) -> World {
        let r = crate::scene::rnd;
        let bodies = (0..BODIES as u32)
            .map(|i| {
                // Falls down in a long curtain over the street.
                let layer = (i / 200) as f32;
                Body {
                    pos: Vec3::new((r(i, 1) - 0.5) * 11.0, 5.0 + layer * 1.25 + r(i, 2), -29.0 + r(i, 3) * 31.0),
                    vel: Vec3::new(r(i, 4) - 0.5, -2.0, r(i, 5) - 0.5),
                    turn: Quat::from_euler(glam::EulerRot::XYZ, r(i, 6) * 6.0, r(i, 7) * 6.0, 0.0),
                    radius: 0.13 + 0.11 * r(i, 8) * r(i, 9),
                }
            })
            .collect();
        World { bodies, solid, start: vec![0; SIZE.iter().product::<usize>() + 1], list: vec![0; BODIES], steps: 0 }
    }

    /// Puts every body in a square of a grid, so that only neighbours have to be compared.
    fn sort(&mut self, pos: &[Vec3]) {
        let keys: Vec<u32> = pos.par_iter().map(|p| key(cell(*p)) as u32).collect();
        self.start.fill(0);
        for &k in &keys {
            self.start[k as usize + 1] += 1;
        }
        for i in 1..self.start.len() {
            self.start[i] += self.start[i - 1];
        }
        let mut next = self.start.clone();
        for (i, &k) in keys.iter().enumerate() {
            self.list[next[k as usize] as usize] = i as u32;
            next[k as usize] += 1;
        }
    }

    /// One sixtieth of a second.
    pub fn step(&mut self) {
        let dt = STEP / PARTS as f32;
        // Now and then something explodes in the pile.
        if self.steps % 150 == 149 {
            let n = self.steps / 150;
            let at = Vec3::new([-2.0, 3.0, 0.0, -3.0][n as usize % 4], 0.0, [-8.0, -14.0, -22.0, -5.0][n as usize % 4]);
            self.bodies.par_iter_mut().for_each(|b| {
                let d = b.pos - at;
                let l = d.length().max(0.6);
                if l < 7.0 {
                    b.vel += (d / l + Vec3::Y * 0.9) * (15.0 * (1.0 - l / 7.0));
                }
            });
        }
        for _ in 0..PARTS {
            let old: Vec<Vec3> = self.bodies.iter().map(|b| b.pos).collect();
            let mut pos: Vec<Vec3> = self.bodies.par_iter().map(|b| b.pos + (b.vel + Vec3::NEG_Y * 9.81 * dt) * dt).collect();
            self.sort(&pos);
            for _ in 0..ROUNDS {
                let (bodies, solid, start, list, now) = (&self.bodies, &self.solid, &self.start, &self.list, &pos);
                // Everybody looks at the places from the previous round, so the order never matters.
                pos = (0..now.len())
                    .into_par_iter()
                    .map(|i| {
                        let (p, r) = (now[i], bodies[i].radius);
                        let c = cell(p);
                        let (mut push, mut hits) = (Vec3::ZERO, 0.0f32);
                        for y in c[1].saturating_sub(1)..=(c[1] + 1).min(SIZE[1] - 1) {
                            for z in c[2].saturating_sub(1)..=(c[2] + 1).min(SIZE[2] - 1) {
                                let a = key([c[0].saturating_sub(1), y, z]);
                                let b = key([(c[0] + 1).min(SIZE[0] - 1), y, z]);
                                for &j in &list[start[a] as usize..start[b + 1] as usize] {
                                    let j = j as usize;
                                    if j == i {
                                        continue;
                                    }
                                    let d = p - now[j];
                                    let far = r + bodies[j].radius;
                                    let l2 = d.length_squared();
                                    if l2 < far * far && l2 > 1e-12 {
                                        let l = l2.sqrt();
                                        push += d * ((far - l) * 0.5 / l);
                                        hits += 1.0;
                                    }
                                }
                            }
                        }
                        let mut q = if hits > 0.0 { p + push * (1.6 / (hits + 0.6)) } else { p };
                        for (at, big) in solid {
                            let d = q - *at;
                            let l = d.length();
                            if l < big + r && l > 1e-6 {
                                q = *at + d * ((big + r) / l);
                            }
                        }
                        let edge = if q.x.abs() > 7.0 { 0.15 } else { 0.0 };
                        Vec3::new(q.x.clamp(-10.6 + r, 10.6 - r), q.y.max(edge + r), q.z.clamp(-33.5, 9.5))
                    })
                    .collect();
            }
            self.bodies.par_iter_mut().zip(&pos).zip(&old).for_each(|((b, p), o)| {
                let mut v = (*p - *o) / dt;
                // Resting on something slows it down.
                let calm = if v.y > b.vel.y - 9.81 * dt + 1e-3 { 0.985 } else { 0.9995 };
                v *= calm;
                b.vel = v.clamp_length_max(24.0);
                b.pos = *p;
                let spin = Vec3::new(b.vel.z, 0.0, -b.vel.x) / b.radius * dt * 0.8;
                b.turn = (Quat::from_scaled_axis(spin) * b.turn).normalize();
            });
        }
        self.steps += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(threads: usize) -> Vec<[u32; 3]> {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(|| {
            let mut w = World::new(vec![(Vec3::new(0.0, 0.5, -5.0), 1.0)]);
            for _ in 0..90 {
                w.step();
            }
            w.bodies.iter().map(|b| b.pos.to_array().map(f32::to_bits)).collect()
        })
    }

    #[test]
    fn one_core_and_many_cores_give_exactly_the_same_result() {
        assert!(run(1) == run(4));
    }

    #[test]
    fn nothing_falls_through_the_street_or_disappears() {
        let mut w = World::new(vec![]);
        for _ in 0..400 {
            w.step();
        }
        for b in &w.bodies {
            assert!(b.pos.is_finite() && b.turn.is_finite());
            assert!(b.pos.y >= b.radius - 1e-3 && b.pos.x.abs() < 11.0);
        }
        // It ends up as a pile and not as one flat layer inside itself.
        let high = w.bodies.iter().filter(|b| b.pos.y > 0.4).count();
        assert!(high > 300, "{high} on top of others");
    }
}
