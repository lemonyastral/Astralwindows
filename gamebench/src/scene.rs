//! The street: what stands where, and what happens at every moment. The same second always looks exactly the same.

use crate::mesh::{car, mat, wheel, CarShape, Mesh, WHEEL_R, WHEEL_Z};
use crate::people;
use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, Vec4};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How long one run is.
pub const SECONDS: f32 = 24.0;
const BLAST_AT: f32 = 9.0;
const CROSS: f32 = -30.0;

pub const SIGNS: [&str; 15] = ["ASTRAL", "RAMEN", "ARCADE", "CLUB 24", "PHARMACY", "PIZZA", "RECORDS", "COFFEE", "|HOTEL", "|BAR", "|OPEN", "|KARAOKE", "|TAXI", "|SUSHI", "POLICE"];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Inst {
    pub model: Mat4,
    pub prev: Mat4,
    pub color: Vec4,
    pub glow: f32,
    pub layer: f32,
    pub first_index: u32,
    pub base_vertex: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Light {
    pub pos: Vec3,
    pub radius: f32,
    pub color: Vec3,
    /// 1: a cone. 2: a big sign, seen in reflections by itself.
    pub kind: u32,
    pub dir: Vec3,
    pub cone: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Bit {
    pub pos: Vec3,
    pub size: f32,
    pub dir: Vec3,
    /// 0 smoke, 1 streak, 3 flash, 5 flame.
    pub kind: u32,
    pub color: Vec4,
    pub seed: f32,
    pub turn: f32,
    pub pad: [f32; 2],
}

#[derive(Clone, Copy)]
pub struct Thing {
    pub mesh: usize,
    pub at: Mat4,
    pub color: Vec4,
    pub glow: f32,
    pub layer: f32,
    /// Throws shadows.
    pub solid: bool,
}

pub struct Camera {
    pub pos: Vec3,
    pub look: Vec3,
    pub fov: f32,
}

#[derive(Default)]
pub struct Moment {
    pub things: Vec<Thing>,
    pub lights: Vec<Light>,
    pub bits: Vec<Bit>,
    pub blast: Vec3,
    pub blast_age: f32,
}

pub fn rnd(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(747796405).wrapping_add(b.wrapping_mul(2891336453)).wrapping_add(1013904223);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277803737);
    x = (x >> 22) ^ x;
    x = x.wrapping_mul(1664525).wrapping_add(1013904223);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32
}

struct Shooter {
    pos: Vec3,
    aim: f32,
    mesh: usize,
    color: Vec4,
    muzzle: Vec3,
    seed: u32,
}

pub struct Scene {
    pub meshes: Vec<Mesh>,
    fixed: Vec<Thing>,
    fixed_lights: Vec<Light>,
    shooters: Vec<Shooter>,
}

// Meshes with a fixed number.
const SEDAN: usize = 0;
const COUPE: usize = 1;
const SUV: usize = 2;
const WHEEL: usize = 3;
const BAR: usize = 4;
const BULB: usize = 5;
const SIGN: usize = 6;
const COP_STAND: usize = 7;
const COP_KNEEL: usize = 8;
const BAD_STAND: usize = 9;
const BAD_KNEEL: usize = 10;
const CHUNK: usize = 11;
const SHELL: usize = 12;
const LAMP: usize = 13;
const GROUND: usize = 14;
const PROPS: usize = 15;
const HOUSES: usize = 16;

/// One house. The front looks to +x, the ground floor is 4.5 m and every floor above is 3.4 m.
fn house(bays: i32, floors: i32, wall: u32, seed: u32) -> Mesh {
    let mut m = Mesh::default();
    let (w, deep, base) = (bays as f32 * 3.0, 14.0, 4.5);
    let h = base + floors as f32 * 3.4;
    let left = -w * 0.5 - if bays % 2 == 1 { 1.5 } else { 0.0 };
    // Windows sit on a 3 m grid that the shader knows about, so the middle may be half a window off.
    let mid = left + w * 0.5;
    m.cube(Vec3::new(-deep * 0.5 - 0.3, h * 0.5, mid), Vec3::new(deep, h, w), wall);
    let trim = if wall == mat::BRICK { mat::CONCRETE } else { mat::PLASTER };
    for b in 0..=bays {
        let z = left + b as f32 * 3.0;
        let wide = if b == 0 || b == bays { 0.65 } else { 1.3 };
        let zz = if b == 0 { z + 0.325 } else if b == bays { z - 0.325 } else { z };
        m.cube(Vec3::new(-0.15, base + (h - base) * 0.5, zz), Vec3::new(0.32, h - base, wide), wall);
    }
    for f in 0..floors {
        let y = base + f as f32 * 3.4;
        m.cube(Vec3::new(-0.165, y + 0.4, mid), Vec3::new(0.29, 0.8, w), wall);
        m.cube(Vec3::new(-0.165, y + 3.15, mid), Vec3::new(0.29, 0.5, w), wall);
        for b in 0..bays {
            let z = left + b as f32 * 3.0 + 1.5;
            // Glass, frame, sill and lintel.
            m.cube(Vec3::new(-0.27, y + 1.85, z), Vec3::new(0.02, 2.1, 1.72), mat::WINDOW);
            for (dy, dz, sy, sz) in [(1.85, -0.83, 2.1, 0.07), (1.85, 0.83, 2.1, 0.07), (1.85, 0.0, 2.1, 0.045), (0.84, 0.0, 0.07, 1.72), (2.86, 0.0, 0.07, 1.72), (1.95, 0.0, 0.05, 1.72)] {
                m.bevel(Vec3::new(-0.225, y + dy, z + dz), Vec3::new(0.08, sy, sz), 0.01, mat::PLASTIC);
            }
            m.bevel(Vec3::new(0.04, y + 0.78, z), Vec3::new(0.22, 0.09, 1.95), 0.02, trim);
            m.bevel(Vec3::new(0.02, y + 3.0, z), Vec3::new(0.12, 0.2, 1.95), 0.02, trim);
            let k = rnd(seed * 97 + f as u32 * 13, b as u32);
            if k > 0.72 {
                // Air conditioner on brackets.
                m.bevel(Vec3::new(0.27, y + 0.42, z + 0.25), Vec3::new(0.42, 0.55, 0.8), 0.03, mat::METAL);
                m.lathe_x(Vec3::new(0.482, y + 0.42, z + 0.17), &[(0.0, 0.0), (0.0, 0.21), (0.012, 0.21), (0.012, 0.19), (0.002, 0.19)], 20, mat::PLASTIC);
                m.tube(Vec3::new(0.0, y + 0.1, z + 0.55), Vec3::new(0.44, y + 0.14, z + 0.55), 0.015, 6, mat::METAL);
            } else if k < 0.1 {
                // Flower box.
                m.bevel(Vec3::new(0.2, y + 0.92, z), Vec3::new(0.24, 0.2, 1.5), 0.02, mat::PLASTIC);
            }
        }
        if f == 0 || f + 1 == floors || seed % 2 == 0 {
            m.bevel(Vec3::new(0.05, y + 0.02, mid), Vec3::new(0.2, 0.16, w), 0.03, trim);
        }
    }
    // Cornice and roof.
    m.bevel(Vec3::new(0.12, h - 0.05, mid), Vec3::new(0.6, 0.22, w + 0.1), 0.05, trim);
    m.bevel(Vec3::new(0.02, h + 0.4, mid), Vec3::new(0.32, 0.75, w), 0.05, wall);
    m.bevel(Vec3::new(0.06, h + 0.82, mid), Vec3::new(0.5, 0.12, w + 0.06), 0.03, trim);
    for b in 0..bays * 2 {
        m.bevel(Vec3::new(0.16, h - 0.28, left + b as f32 * 1.5 + 0.75), Vec3::new(0.36, 0.3, 0.16), 0.03, trim);
    }
    m.bevel(Vec3::new(-5.0, h + 0.9, mid + 1.0), Vec3::new(2.4, 1.6, 2.0), 0.05, mat::METAL);
    m.tube(Vec3::new(-3.0, h, mid - 2.0), Vec3::new(-3.0, h + 4.5, mid - 2.0), 0.03, 6, mat::METAL);

    // Shops.
    let shops = (bays / 2).max(1);
    let sw = w / shops as f32;
    m.cube(Vec3::new(-0.16, 4.08, mid), Vec3::new(0.34, 0.84, w), mat::CONCRETE);
    for s in 0..=shops {
        let z = (left + s as f32 * sw).clamp(left + 0.3, left + w - 0.3);
        m.bevel(Vec3::new(-0.1, 1.85, z), Vec3::new(0.5, 3.7, 0.6), 0.04, mat::CONCRETE);
        m.bevel(Vec3::new(-0.08, 0.2, z), Vec3::new(0.58, 0.4, 0.7), 0.04, trim);
    }
    for s in 0..shops {
        let z = left + (s as f32 + 0.5) * sw;
        let k = rnd(seed, 40 + s as u32);
        if k < 0.24 {
            // Closed, with a roller shutter.
            m.cube(Vec3::new(-0.24, 1.9, z), Vec3::new(0.06, 3.6, sw - 0.6), mat::METAL);
        } else {
            m.cube(Vec3::new(-0.27, 2.0, z), Vec3::new(0.03, 3.3, sw - 0.6), mat::SHOP);
            m.bevel(Vec3::new(-0.2, 0.3, z), Vec3::new(0.2, 0.6, sw - 0.6), 0.02, mat::PAINT);
            let n = 4;
            for i in 0..=n {
                let zz = z + (i as f32 / n as f32 - 0.5) * (sw - 0.65);
                m.bevel(Vec3::new(-0.2, 2.0, zz), Vec3::new(0.09, 3.3, 0.06), 0.01, mat::PLASTIC);
            }
            m.bevel(Vec3::new(-0.2, 2.75, z), Vec3::new(0.09, 0.06, sw - 0.6), 0.01, mat::PLASTIC);
            if k > 0.5 {
                // Awning.
                let mut a = Mesh::default();
                a.bevel(Vec3::ZERO, Vec3::new(1.5, 0.04, sw - 0.7), 0.01, mat::CLOTH);
                m.add(&a, Vec3::new(0.62, 3.28, z), Mat3::from_rotation_z(-0.36));
                m.cube(Vec3::new(1.32, 2.93, z), Vec3::new(0.02, 0.2, sw - 0.7), mat::CLOTH);
            }
        }
    }
    // Rain pipe.
    m.tube(Vec3::new(0.1, 0.1, left + 0.2), Vec3::new(0.1, h, left + 0.2), 0.055, 10, mat::METAL);
    if wall == mat::BRICK && bays >= 4 {
        // Fire escape.
        let z = left + 4.5;
        for f in 0..floors {
            let y = base + f as f32 * 3.4 + 0.72;
            for i in 0..9 {
                m.cube(Vec3::new(0.2 + i as f32 * 0.115, y, z), Vec3::new(0.035, 0.03, 4.4), mat::PLASTIC);
            }
            for i in 0..=3 {
                m.cube(Vec3::new(0.65, y - 0.03, z - 2.15 + i as f32 * 1.43), Vec3::new(1.2, 0.05, 0.05), mat::PLASTIC);
            }
            for e in [1.05f32, 0.55] {
                m.tube(Vec3::new(1.2, y + e, z - 2.2), Vec3::new(1.2, y + e, z + 2.2), 0.018, 6, mat::PLASTIC);
                for s in [-2.2f32, 2.2] {
                    m.tube(Vec3::new(0.1, y + e, z + s), Vec3::new(1.2, y + e, z + s), 0.018, 6, mat::PLASTIC);
                }
            }
            for i in 0..=18 {
                m.cube(Vec3::new(1.2, y + 0.53, z - 2.2 + i as f32 * 0.244), Vec3::new(0.014, 1.05, 0.014), mat::PLASTIC);
            }
            if f + 1 < floors {
                let dir = if f % 2 == 0 { 1.0 } else { -1.0 };
                for x in [0.55f32, 1.02] {
                    m.tube(Vec3::new(x, y, z - 1.7 * dir), Vec3::new(x, y + 3.4, z + 1.2 * dir), 0.022, 6, mat::PLASTIC);
                }
                for i in 1..13 {
                    let t = i as f32 / 13.0;
                    m.cube(Vec3::new(0.785, y + 3.4 * t, z + (-1.7 + 2.9 * t) * dir), Vec3::new(0.47, 0.02, 0.14), mat::PLASTIC);
                }
            }
        }
    }
    m
}

fn lamp() -> Mesh {
    let mut m = Mesh::default();
    m.bevel(Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.34, 0.6, 0.34), 0.05, mat::PLASTIC);
    m.tube(Vec3::Y * 0.5, Vec3::Y * 7.0, 0.07, 14, mat::PLASTIC);
    m.tube(Vec3::Y * 0.6, Vec3::Y * 0.75, 0.12, 14, mat::PLASTIC);
    for i in 0..8 {
        let p = |t: f32| Vec3::new((t * FRAC_PI_2).sin() * 2.3, 7.0 + (1.0 - (t * FRAC_PI_2).cos()) * 0.7, 0.0);
        m.tube(p(i as f32 / 8.0), p((i + 1) as f32 / 8.0), 0.05, 10, mat::PLASTIC);
    }
    m.bevel(Vec3::new(2.55, 7.7, 0.0), Vec3::new(0.85, 0.11, 0.3), 0.045, mat::PLASTIC);
    m
}

fn ground() -> Mesh {
    let mut m = Mesh::default();
    m.cube(Vec3::new(0.0, -0.5, -20.0), Vec3::new(14.0, 1.0, 260.0), mat::ASPHALT);
    m.cube(Vec3::new(0.0, -0.501, CROSS), Vec3::new(220.0, 1.0, 14.0), mat::ASPHALT);
    for s in [-1.0f32, 1.0] {
        for (a, b) in [(CROSS + 7.0, 110.0f32), (-150.0, CROSS - 7.0)] {
            let (z, l) = ((a + b) * 0.5, b - a);
            m.cube(Vec3::new(s * 60.5, -0.35, z), Vec3::new(106.0, 1.0, l), mat::PAVERS);
            m.bevel(Vec3::new(s * 7.18, -0.34, z), Vec3::new(0.4, 1.02, l + 0.2), 0.035, mat::CONCRETE);
            let edge = if a > CROSS { a } else { b };
            m.bevel(Vec3::new(s * 60.5, -0.34, edge + if a > CROSS { 0.18 } else { -0.18 }), Vec3::new(106.0, 1.02, 0.4), 0.035, mat::CONCRETE);
        }
    }
    m
}

fn props(m: &mut Mesh) {
    // Everything small on the pavements, as one shape.
    for i in 0..26u32 {
        let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
        let z = 44.0 - i as f32 * 6.1 + rnd(i, 1) * 2.0;
        if (z - CROSS).abs() < 9.5 {
            continue;
        }
        let x = s * 8.05;
        let y = 0.15;
        match i % 5 {
            0 => {
                // Hydrant.
                m.tube(Vec3::new(x, y, z), Vec3::new(x, y + 0.6, z), 0.11, 16, mat::PAINT);
                m.tube(Vec3::new(x, y + 0.6, z), Vec3::new(x, y + 0.72, z), 0.075, 14, mat::PAINT);
                m.tube(Vec3::new(x - 0.19, y + 0.42, z), Vec3::new(x + 0.19, y + 0.42, z), 0.055, 12, mat::PAINT);
                m.tube(Vec3::new(x, y, z), Vec3::new(x, y + 0.06, z), 0.16, 16, mat::PAINT);
            }
            1 => {
                // Bin.
                m.tube(Vec3::new(x, y + 0.08, z), Vec3::new(x, y + 0.95, z), 0.27, 22, mat::METAL);
                m.tube(Vec3::new(x, y + 0.95, z), Vec3::new(x, y + 1.02, z), 0.3, 22, mat::PLASTIC);
            }
            2 => {
                // Bench.
                for k in 0..4 {
                    m.bevel(Vec3::new(x + (k as f32 * 0.13 - 0.2) * s, y + 0.46, z), Vec3::new(0.1, 0.04, 1.8), 0.012, mat::CLOTH);
                }
                for e in [-0.75f32, 0.75] {
                    m.bevel(Vec3::new(x, y + 0.22, z + e), Vec3::new(0.46, 0.44, 0.05), 0.012, mat::PLASTIC);
                }
            }
            3 => {
                for k in 0..4 {
                    let zz = z + k as f32 * 1.3;
                    if (zz - CROSS).abs() > 8.0 {
                        m.tube(Vec3::new(x - 0.5 * s, y, zz), Vec3::new(x - 0.5 * s, y + 0.95, zz), 0.055, 14, mat::PLASTIC);
                        m.tube(Vec3::new(x - 0.5 * s, y + 0.8, zz), Vec3::new(x - 0.5 * s, y + 0.87, zz), 0.058, 14, mat::CHROME);
                    }
                }
            }
            _ => {
                // Boxes and bags by the wall.
                for k in 0..5u32 {
                    let sz = 0.35 + rnd(i, k + 5) * 0.35;
                    let mut b = Mesh::default();
                    b.bevel(Vec3::ZERO, Vec3::new(sz, sz * 0.8, sz * 1.1), 0.02, mat::CLOTH);
                    m.add(&b, Vec3::new(s * (10.2 - rnd(i, k) * 0.6), y + sz * 0.4 + if k > 3 { 0.5 } else { 0.0 }, z + k as f32 * 0.55), Mat3::from_rotation_y(rnd(i, k + 9) * 3.0));
                }
            }
        }
    }
    // Manhole covers.
    for (x, z) in [(1.6f32, 16.0f32), (-3.3, 4.0), (2.4, -13.0)] {
        m.tube(Vec3::new(x, -0.04, z), Vec3::new(x, 0.012, z), 0.36, 32, mat::METAL);
    }
    // Cables over the street.
    for k in 0..9u32 {
        let z = 40.0 - k as f32 * 7.7;
        let (a, b) = (Vec3::new(-11.0, 8.5 + rnd(k, 1) * 5.0, z), Vec3::new(11.0, 8.5 + rnd(k, 2) * 5.0, z + rnd(k, 3) * 6.0 - 3.0));
        let p = |t: f32| a.lerp(b, t) - Vec3::Y * (4.0 * t * (1.0 - t)) * (0.7 + rnd(k, 4));
        for i in 0..18 {
            m.tube(p(i as f32 / 18.0), p((i + 1) as f32 / 18.0), 0.017, 5, mat::PLASTIC);
        }
    }
    // Traffic lights.
    for (x, z, d) in [(7.7f32, CROSS + 8.0, -1.0f32), (-7.7, CROSS - 8.0, 1.0)] {
        m.tube(Vec3::new(x, 0.1, z), Vec3::new(x, 6.2, z), 0.09, 14, mat::PLASTIC);
        m.tube(Vec3::new(x, 6.0, z), Vec3::new(x + d * 5.5, 6.0, z), 0.06, 12, mat::PLASTIC);
        for o in [2.2f32, 5.0] {
            m.bevel(Vec3::new(x + d * o, 5.75, z), Vec3::new(0.34, 1.0, 0.24), 0.04, mat::PLASTIC);
        }
    }
}

fn paint(r: f32, g: f32, b: f32, seed: f32) -> Vec4 {
    Vec4::new(r, g, b, seed)
}

impl Scene {
    pub fn new() -> Scene {
        let mut meshes = vec![
            car(&CarShape { roof: 1.43, cabin: [-0.98, -0.18, 0.78, 1.72], nose: 0.72, tail: 0.95, width: 0.92 }),
            car(&CarShape { roof: 1.27, cabin: [-0.72, 0.12, 0.7, 2.0], nose: 0.62, tail: 0.86, width: 0.95 }),
            car(&CarShape { roof: 1.7, cabin: [-1.05, -0.42, 1.75, 2.2], nose: 0.92, tail: 1.05, width: 0.95 }),
            wheel(),
        ];
        let mut bar = Mesh::default();
        bar.bevel(Vec3::ZERO, Vec3::new(0.52, 0.11, 0.24), 0.04, mat::GLOW);
        meshes.push(bar);
        let mut bulb = Mesh::default();
        bulb.bevel(Vec3::ZERO, Vec3::ONE, 0.2, mat::GLOW);
        meshes.push(bulb);
        let mut sign = Mesh::default();
        sign.cube(Vec3::ZERO, Vec3::ONE, mat::SIGN);
        meshes.push(sign);
        let (up, down) = (people::standing(), people::kneeling());
        meshes.extend([people::person(&up, true), people::person(&down, true), people::person(&up, false), people::person(&down, false)]);
        let mut chunk = Mesh::default();
        chunk.bevel(Vec3::ZERO, Vec3::new(1.0, 0.45, 0.7), 0.08, mat::METAL);
        meshes.push(chunk);
        let mut shell = Mesh::default();
        shell.lathe_x(Vec3::ZERO, &[(-0.02, 0.0), (-0.02, 0.0055), (0.016, 0.0055), (0.022, 0.004), (0.022, 0.0)], 10, mat::CHROME);
        meshes.push(shell);
        meshes.push(lamp());
        meshes.push(ground());
        let mut small = Mesh::default();
        props(&mut small);
        meshes.push(small);
        let kinds = [(4, 5, mat::BRICK), (5, 7, mat::PLASTER), (4, 9, mat::CONCRETE), (6, 6, mat::BRICK), (4, 14, mat::CONCRETE), (5, 5, mat::PLASTER)];
        for (i, (b, f, w)) in kinds.iter().enumerate() {
            meshes.push(house(*b, *f, *w, i as u32 + 1));
        }

        let mut fixed = Vec::new();
        let mut lights = Vec::new();
        fixed.push(Thing { mesh: GROUND, at: Mat4::IDENTITY, color: paint(0.42, 0.41, 0.4, 0.3), glow: 0.0, layer: 0.0, solid: true });
        fixed.push(Thing { mesh: PROPS, at: Mat4::IDENTITY, color: paint(0.4, 0.05, 0.04, 0.3), glow: 0.0, layer: 0.0, solid: true });
        // Two big screens on the walls towards the crossing.
        for (x, z, w, y) in [(-17.6f32, CROSS - 10.2, 10.4f32, 11.0f32), (17.4, CROSS - 10.2, 8.6, 9.0)] {
            fixed.push(Thing { mesh: SIGN, at: Mat4::from_scale_rotation_translation(Vec3::new(w, w * 0.5625, 0.3), Quat::IDENTITY, Vec3::new(x, y, z)), color: paint(1.0, 1.0, 1.0, x), glow: 1.5, layer: 99.0, solid: false });
            for o in [-0.28f32, 0.28] {
                lights.push(Light { pos: Vec3::new(x + o * w, y - 1.0, z + 2.0), radius: 26.0, color: Vec3::new(0.75, 0.25, 0.85) * 45.0, kind: 2, dir: Vec3::Y, cone: 0.0 });
            }
        }
        let tints = [(0.46, 0.2, 0.14), (0.5, 0.42, 0.33), (0.36, 0.35, 0.36), (0.36, 0.17, 0.13), (0.3, 0.31, 0.35), (0.34, 0.38, 0.36), (0.52, 0.3, 0.2)];
        let neon = [
            Vec3::new(1.0, 0.08, 0.42), Vec3::new(0.05, 0.62, 1.0), Vec3::new(1.0, 0.36, 0.05), Vec3::new(0.45, 0.12, 1.0),
            Vec3::new(0.05, 1.0, 0.55), Vec3::new(1.0, 0.1, 0.08), Vec3::new(0.1, 0.9, 0.95),
        ];
        let mut n = 0u32;
        for side in [-1.0f32, 1.0] {
            // Along the street, with a gap for the crossing.
            for (from, to) in [(62.0f32, CROSS + 11.0), (CROSS - 11.0, -140.0)] {
                let mut z = from;
                let mut first = true;
                while z > to + 6.0 {
                    let mut k = (rnd(n, 7) * 6.0) as usize % 6;
                    if first && from < 0.0 { k = 4; }
                    first = false;
                    let w = kinds[k].0 as f32 * 3.0;
                    let odd = if kinds[k].0 % 2 == 1 { 1.5 } else { 0.0 };
                    let turn = if side < 0.0 { 0.0 } else { PI };
                    let c = tints[(rnd(n, 3) * 7.0) as usize % 7];
                    let mid = z - w * 0.5;
                    let zz = mid + if side < 0.0 { odd } else { -odd };
                    fixed.push(Thing { mesh: HOUSES + k, at: Mat4::from_translation(Vec3::new(side * 11.2, 0.15, zz)) * Mat4::from_rotation_y(turn), color: paint(c.0, c.1, c.2, rnd(n, 5)), glow: 0.0, layer: 0.0, solid: true });
                    if z > -75.0 {
                        // One wide sign above a shop, and one hanging out over the pavement.
                        let col = neon[(rnd(n, 11) * 7.0) as usize % 7];
                        let layer = (n % 8) as f32;
                        let face = Quat::from_rotation_y(-side * FRAC_PI_2);
                        let p = Vec3::new(side * 10.9, 4.25, mid + (rnd(n, 12) - 0.5) * (w - 6.0));
                        fixed.push(Thing { mesh: SIGN, at: Mat4::from_scale_rotation_translation(Vec3::new(4.2, 1.05, 0.12), face, p), color: col.extend(0.0), glow: 2.6, layer, solid: false });
                        lights.push(Light { pos: p - Vec3::new(side * 0.9, 0.2, 0.0), radius: 13.0, color: col * 11.0, kind: 2, dir: Vec3::Y, cone: 0.0 });
                        let col = neon[(rnd(n, 21) * 7.0) as usize % 7];
                        let p = Vec3::new(side * 9.85, 7.6 + rnd(n, 22) * 2.5, z - 0.8);
                        let tall = 3.6;
                        for back in [0.0f32, PI] {
                            // The picture is lying down, so a quarter turn makes it stand.
                            let face = Quat::from_rotation_y(back) * Quat::from_rotation_z(-FRAC_PI_2);
                            fixed.push(Thing { mesh: SIGN, at: Mat4::from_scale_rotation_translation(Vec3::new(tall, 0.95, 0.09), face, p + Vec3::Z * if back == 0.0 { 0.06 } else { -0.06 }), color: col.extend(0.0), glow: 2.8, layer: 8.0 + (n % 6) as f32, solid: false });
                        }
                        lights.push(Light { pos: p + Vec3::Z * 0.7, radius: 14.0, color: col * 9.0, kind: 2, dir: Vec3::Y, cone: 0.0 });
                    }
                    z -= w + 0.02;
                    n += 1;
                }
            }
        }
        // Tall towers far away, half hidden in the haze.
        for i in 0..16u32 {
            let s = if i % 2 == 0 { -1.0f32 } else { 1.0 };
            let at = Vec3::new(s * (30.0 + rnd(i, 31) * 40.0), 0.0, 40.0 - i as f32 * 15.0);
            fixed.push(Thing { mesh: HOUSES + 4, at: Mat4::from_scale_rotation_translation(Vec3::new(1.0, 1.0, 1.0), Quat::from_rotation_y(if s < 0.0 { 0.0 } else { PI }), at), color: paint(0.25, 0.26, 0.3, rnd(i, 33)), glow: 0.0, layer: 0.0, solid: true });
        }
        for i in 0..14 {
            let s = if i % 2 == 0 { -1.0f32 } else { 1.0 };
            let z = 48.0 - i as f32 * 12.5;
            if (z - CROSS).abs() < 8.0 {
                continue;
            }
            let turn = if s < 0.0 { 0.0 } else { PI };
            fixed.push(Thing { mesh: LAMP, at: Mat4::from_translation(Vec3::new(s * 7.75, 0.15, z)) * Mat4::from_rotation_y(turn), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
            let warm = Vec3::new(1.0, 0.66, 0.36);
            let p = Vec3::new(s * 5.2, 7.78, z);
            fixed.push(Thing { mesh: BULB, at: Mat4::from_scale_rotation_translation(Vec3::new(0.6, 0.03, 0.22), Quat::IDENTITY, p), color: warm.extend(0.0), glow: 30.0, layer: 0.0, solid: false });
            lights.push(Light { pos: p - Vec3::Y * 0.15, radius: 24.0, color: warm * 62.0, kind: 1, dir: Vec3::new(s * 0.08, -1.0, 0.0).normalize(), cone: 0.12 });
        }
        for (x, z, d) in [(7.7f32, CROSS + 8.0, -1.0f32), (-7.7, CROSS - 8.0, 1.0)] {
            for o in [2.2f32, 5.0] {
                fixed.push(Thing { mesh: BULB, at: Mat4::from_scale_rotation_translation(Vec3::splat(0.2), Quat::IDENTITY, Vec3::new(x + d * o, 6.05, z + 0.08)), color: paint(1.0, 0.05, 0.03, 0.0), glow: 9.0, layer: 0.0, solid: false });
            }
        }

        let blue = paint(0.05, 0.062, 0.1, 0.0);
        let s = |x: f32, z: f32, aim: f32, mesh: usize, color: Vec4, seed: u32| Shooter {
            pos: Vec3::new(x, 0.0, z),
            aim,
            mesh,
            color,
            muzzle: people::muzzle(&if mesh == COP_STAND || mesh == BAD_STAND { people::standing() } else { people::kneeling() }),
            seed,
        };
        let shooters = vec![
            s(-3.6, 1.7, -0.1, COP_STAND, blue, 1),
            s(-1.15, 1.5, -0.02, COP_KNEEL, blue, 2),
            s(3.35, 1.55, 0.1, COP_STAND, blue, 3),
            s(5.1, 0.2, 0.2, COP_KNEEL, blue, 4),
            s(1.0, 2.6, 0.03, COP_STAND, blue, 9),
            s(-1.5, -18.2, PI - 0.05, BAD_STAND, paint(0.09, 0.02, 0.02, 0.0), 5),
            s(2.8, -17.9, PI + 0.08, BAD_KNEEL, paint(0.07, 0.065, 0.055, 0.0), 6),
            s(4.4, -20.5, PI + 0.12, BAD_STAND, paint(0.05, 0.05, 0.06, 0.0), 7),
        ];
        Scene { meshes, fixed, fixed_lights: lights, shooters }
    }

    fn car(&self, m: &mut Moment, body: usize, at: Mat4, color: Vec4, roll: f32, lamps: f32) {
        m.things.push(Thing { mesh: body, at, color, glow: lamps, layer: 0.0, solid: true });
        for (x, z) in [(-0.82f32, -WHEEL_Z), (0.82, -WHEEL_Z), (-0.82, WHEEL_Z), (0.82, WHEEL_Z)] {
            m.things.push(Thing { mesh: WHEEL, at: at * Mat4::from_translation(Vec3::new(x, WHEEL_R, z)) * Mat4::from_rotation_x(roll), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
        }
        if lamps > 0.0 {
            let dir = at.transform_vector3(Vec3::new(0.0, -0.1, -1.0)).normalize();
            m.lights.push(Light { pos: at.transform_point3(Vec3::new(0.0, 0.62, -2.55)), radius: 26.0, color: Vec3::new(1.0, 0.92, 0.8) * 34.0 * lamps, kind: 1, dir, cone: 0.8 });
        }
    }

    fn police(&self, m: &mut Moment, at: Mat4, t: f32, off: f32) {
        self.car(m, SEDAN, at, paint(0.62, 0.64, 0.68, 0.0), 0.0, 1.0);
        let body = m.things.len() - 5;
        m.things[body].layer = 1.0;
        for (x, c, ph) in [(-0.3f32, Vec3::new(1.0, 0.03, 0.02), 0.0f32), (0.3, Vec3::new(0.03, 0.12, 1.0), 0.5)] {
            let k = ((t * 2.3 + off + ph).fract() * 2.0).min(1.0);
            let on = if k < 1.0 && (k * 3.0).fract() < 0.6 { 1.0 } else { 0.05 };
            m.things.push(Thing { mesh: BAR, at: at * Mat4::from_translation(Vec3::new(x, 1.5, 0.3)), color: c.extend(0.0), glow: 26.0 * on, layer: 0.0, solid: false });
            m.lights.push(Light { pos: at.transform_point3(Vec3::new(x * 1.5, 1.85, 0.3)), radius: 17.0, color: c * 38.0 * on, kind: 0, dir: Vec3::Y, cone: 0.0 });
        }
    }

    /// Everything as it is `t` seconds in.
    pub fn at(&self, t: f32) -> Moment {
        let mut m = Moment { things: self.fixed.clone(), lights: self.fixed_lights.clone(), ..Default::default() };
        let place = |x: f32, z: f32, turn: f32| Mat4::from_translation(Vec3::new(x, 0.0, z)) * Mat4::from_rotation_y(turn);
        self.police(&mut m, place(-2.6, -0.2, 1.12), t, 0.0);
        self.police(&mut m, place(3.0, -0.6, -1.2), t, 0.37);
        // Getaway cars.
        self.car(&mut m, SUV, place(1.0, -16.3, 1.25), paint(0.012, 0.012, 0.015, 0.0), 0.0, 0.0);
        self.car(&mut m, COUPE, place(4.7, -12.2, PI + 0.35), paint(0.5, 0.02, 0.025, 0.0), 0.0, 0.7);
        // Parked.
        for (i, (x, z, k)) in [(-5.75f32, 15.5f32, COUPE), (5.8, 12.0, SEDAN), (-5.8, 25.0, SUV), (5.75, 24.5, COUPE), (-5.8, 33.0, SEDAN), (5.8, 36.0, SUV), (5.8, -46.0, SEDAN), (-5.8, -52.0, COUPE)].into_iter().enumerate() {
            let c = [paint(0.02, 0.16, 0.3, 0.0), paint(0.42, 0.42, 0.44, 0.0), paint(0.03, 0.03, 0.035, 0.0), paint(0.62, 0.3, 0.02, 0.0), paint(0.3, 0.02, 0.03, 0.0), paint(0.5, 0.5, 0.5, 0.0), paint(0.02, 0.1, 0.05, 0.0), paint(0.6, 0.6, 0.62, 0.0)][i];
            self.car(&mut m, k, place(x, z, if x < 0.0 { PI } else { 0.0 }), c, 0.0, 0.0);
        }
        // Traffic on the crossing road.
        for i in 0..8u32 {
            let dir = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let speed = 9.0 + rnd(i, 50) * 5.0;
            let x = ((i as f32 * 27.0 + t * speed) % 200.0 - 100.0) * dir;
            let c = paint(rnd(i, 51) * 0.5, rnd(i, 52) * 0.4, rnd(i, 53) * 0.5, 0.0);
            let k = [SEDAN, SUV, COUPE][i as usize % 3];
            self.car(&mut m, k, place(x, CROSS + dir * 2.6 + if i % 4 > 1 { dir * 0.7 } else { 0.0 }, -dir * FRAC_PI_2), c, -t * speed / WHEEL_R, 0.8);
        }

        // The car that blows up.
        let home = Vec3::new(-4.7, 0.0, -11.0);
        let b = t - BLAST_AT;
        m.blast = home;
        m.blast_age = b.max(0.0);
        if b < 0.0 {
            self.car(&mut m, SEDAN, place(home.x, home.z, 0.25), paint(0.05, 0.2, 0.22, 0.0), 0.0, 0.0);
        } else {
            let air = (b / 1.5).min(1.0);
            let y = 2.7 * 4.0 * air * (1.0 - air) + 0.05;
            let tip = Quat::from_euler(EulerRot::YXZ, 0.25 + air * 0.5, air * 0.35 * (1.0 - air) * 4.0, (1.0 - (1.0 - air).powi(2)) * 0.12);
            let at = Mat4::from_rotation_translation(tip, home + Vec3::new(-0.4 * air, y, -0.8 * air));
            self.car(&mut m, SEDAN, at, paint(0.012, 0.011, 0.01, 0.0), 0.0, 0.0);
            let flash = 900.0 * (-b * 5.0).exp() + 210.0 * (-b * 1.3).exp() + 26.0 * (0.8 + 0.2 * (b * 23.0).sin() * (b * 37.0).sin());
            m.lights.push(Light { pos: home + Vec3::new(0.0, 2.2 + b.min(2.0), 0.3), radius: 48.0, color: Vec3::new(1.0, 0.46, 0.16) * flash, kind: 0, dir: Vec3::Y, cone: 0.0 });
            // Pieces and sparks.
            for i in 0..90u32 {
                let a = rnd(i, 60) * TAU;
                let v = Vec3::new(a.cos(), 0.0, a.sin()) * (2.0 + 9.0 * rnd(i, 61)) + Vec3::Y * (4.0 + 10.0 * rnd(i, 62));
                let size = 0.05 + 0.28 * rnd(i, 63).powi(3);
                let land = (2.0 * v.y / 9.81).min(b);
                let p = home + Vec3::Y * 0.6 + v * land - Vec3::Y * 4.905 * land * land;
                let p = p.max(Vec3::new(-100.0, size * 0.2, -100.0));
                m.things.push(Thing { mesh: CHUNK, at: Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_euler(EulerRot::XYZ, land * 9.0 * rnd(i, 64), land * 7.0, a), p), color: paint(0.06, 0.055, 0.05, 0.0), glow: 0.0, layer: 0.0, solid: true });
            }
            for i in 0..700u32 {
                let life = 0.7 + 1.9 * rnd(i, 72);
                if b > life {
                    continue;
                }
                let a = rnd(i, 70) * TAU;
                let v = Vec3::new(a.cos(), 0.0, a.sin()) * (3.0 + 17.0 * rnd(i, 71)) + Vec3::Y * (2.0 + 15.0 * rnd(i, 73));
                self.spark(&mut m, home + Vec3::Y, v, b, life, 1.0);
            }
            // Burning wreck: smoke that keeps rising.
            for i in 0..46u32 {
                let life = 5.0;
                let age = (b + i as f32 * life / 46.0) % life;
                if age > b {
                    continue;
                }
                let k = age / life;
                let p = home + Vec3::new((rnd(i, 80) - 0.5) * 1.5 + age * 0.4, 0.9 + age * 1.7, (rnd(i, 81) - 0.5) * 1.5);
                m.bits.push(Bit { pos: p, size: 0.6 + 2.3 * k, dir: Vec3::Y, kind: 0, color: Vec4::new(0.1, 0.092, 0.09, 0.62 * (1.0 - k) * (k * 8.0).min(1.0)), seed: rnd(i, 82), turn: age * 0.4 + i as f32, pad: [0.0; 2] });
            }
            for i in 0..26u32 {
                let life = 0.8;
                let age = (b + i as f32 * life / 26.0) % life;
                let p = home + Vec3::new((rnd(i, 85) - 0.5) * 1.7, 0.7 + age * 1.8, (rnd(i, 86) - 0.5) * 2.8 - 0.6);
                m.bits.push(Bit { pos: p, size: 0.95 * (1.0 - age / life) + 0.25, dir: Vec3::Y, kind: 5, color: Vec4::new(1.7, 0.0, 0.0, 0.0) * (b * 0.6).min(1.0) * (age * 9.0).min(1.0), seed: rnd(i, 87), turn: 0.0, pad: [0.0; 2] });
            }
        }

        // Steam from the street.
        for (n, (x, z)) in [(1.6f32, 16.0f32), (-3.3, 4.0), (2.4, -13.0)].into_iter().enumerate() {
            for i in 0..22u32 {
                let life = 3.6;
                let age = (t + i as f32 * life / 22.0) % life;
                let k = age / life;
                let s = i + n as u32 * 100;
                m.bits.push(Bit { pos: Vec3::new(x + (rnd(s, 1) - 0.5) * 0.3 + age * 0.35, 0.1 + age * 0.95, z + (rnd(s, 2) - 0.5) * 0.3), size: 0.25 + 1.05 * k, dir: Vec3::Y, kind: 0, color: Vec4::new(1.0, 1.0, 1.0, 0.36 * (1.0 - k) * (k * 6.0).min(1.0)), seed: rnd(s, 3), turn: i as f32 + age * 0.3, pad: [0.0; 2] });
            }
        }
        for s in &self.shooters {
            self.shoot(&mut m, s, t);
        }
        m
    }

    fn spark(&self, m: &mut Moment, from: Vec3, v: Vec3, age: f32, life: f32, power: f32) {
        let drag = 1.4;
        let e = (1.0 - (-drag * age).exp()) / drag;
        let mut p = from + v * e - Vec3::Y * 3.4 * age * age;
        if p.y < 0.02 {
            p.y = 0.02;
        }
        let vel = v * (-drag * age).exp() - Vec3::Y * 6.8 * age;
        let k = 1.0 - age / life;
        let len = (vel.length() * 0.012).clamp(0.012, 0.22);
        m.bits.push(Bit { pos: p, size: 0.008, dir: vel.normalize_or(Vec3::Y) * len, kind: 1, color: Vec4::new(24.0, 9.0 * k + 2.0, 2.4 * k * k, 0.0) * k * power, seed: 0.0, turn: 0.0, pad: [0.0; 2] });
    }

    fn shoot(&self, m: &mut Moment, s: &Shooter, t: f32) {
        // Short bursts with pauses, different for everyone.
        let cycle = 1.5 + 0.9 * rnd(s.seed, 1);
        let gap = 0.092;
        let start = 1.0 + rnd(s.seed, 2) * 1.2;
        let mut kick = 0.0f32;
        let turn = Mat4::from_translation(s.pos) * Mat4::from_rotation_y(s.aim);
        let gun = turn.transform_point3(s.muzzle);
        let first = ((t - start - 4.0) / cycle).floor().max(0.0) as i32;
        let last = ((t - start) / cycle).floor() as i32;
        for c in first..=last {
            let shots = 3 + (rnd(s.seed + 40, c as u32) * 5.0) as i32;
            for k in 0..shots {
                let age = t - (start + c as f32 * cycle + k as f32 * gap);
                if age < 0.0 {
                    continue;
                }
                let id = s.seed * 10000 + c as u32 * 20 + k as u32;
                let spread = Vec3::new(rnd(id, 1) - 0.5, (rnd(id, 2) - 0.5) * 0.6 - 0.1, 0.0) * 0.09;
                let dir = turn.transform_vector3(Vec3::NEG_Z + spread).normalize();
                if age < 0.045 {
                    let f = 1.0 - age / 0.045;
                    kick = kick.max(f);
                    let hot = Vec4::new(30.0, 17.0, 6.0, 0.0) * f;
                    m.bits.push(Bit { pos: gun + dir * 0.1, size: 0.42, dir, kind: 3, color: hot, seed: rnd(id, 3), turn: 0.0, pad: [0.0; 2] });
                    m.bits.push(Bit { pos: gun + dir * 0.3, size: 0.2, dir, kind: 3, color: hot, seed: rnd(id, 4), turn: 0.0, pad: [0.0; 2] });
                    m.lights.push(Light { pos: gun + dir * 0.3, radius: 15.0, color: Vec3::new(1.0, 0.62, 0.28) * 75.0 * f, kind: 0, dir: Vec3::Y, cone: 0.0 });
                }
                // The bullet flies until it hits a car or the road.
                let reach = 15.0 + 3.0 * rnd(id, 5);
                let fly = age * 210.0;
                if fly < reach {
                    m.bits.push(Bit { pos: gun + dir * (fly + 0.8), size: 0.012, dir: dir * 1.0, kind: 1, color: Vec4::new(30.0, 15.0, 5.0, 0.0), seed: 0.0, turn: 0.0, pad: [0.0; 2] });
                }
                let hit = age - reach / 210.0;
                if hit > 0.0 && hit < 0.55 {
                    let at = gun + dir * reach;
                    let at = Vec3::new(at.x, at.y.max(0.05), at.z);
                    if hit < 0.05 {
                        m.lights.push(Light { pos: at - dir * 0.3, radius: 5.0, color: Vec3::new(1.0, 0.6, 0.25) * 9.0, kind: 0, dir: Vec3::Y, cone: 0.0 });
                    }
                    for i in 0..16u32 {
                        let v = -dir * (1.0 + 4.0 * rnd(id, 20 + i)) + Vec3::new(rnd(id, 40 + i) - 0.5, rnd(id, 60 + i) * 0.9, rnd(id, 80 + i) - 0.5) * 8.0;
                        self.spark(m, at, v, hit, 0.2 + 0.35 * rnd(id, 100 + i), 0.9);
                    }
                }
                if age < 0.9 {
                    let k = age / 0.9;
                    m.bits.push(Bit { pos: gun + dir * (0.3 + age * 0.8) + Vec3::Y * age * 0.35, size: 0.1 + 0.5 * k, dir, kind: 0, color: Vec4::new(0.9, 0.9, 0.9, 0.3 * (1.0 - k)), seed: rnd(id, 7), turn: age, pad: [0.0; 2] });
                }
                // Empty shell.
                let v = turn.transform_vector3(Vec3::new(2.2 + rnd(id, 8), 2.0 + rnd(id, 9), 0.6 * rnd(id, 10)));
                let from = turn.transform_point3(s.muzzle + Vec3::Z * 0.65);
                let land = (v.y + (v.y * v.y + 2.0 * 9.81 * from.y).sqrt()) / 9.81;
                let a = age.min(land);
                let p = from + v * a - Vec3::Y * 4.905 * a * a + Vec3::Y * 0.01;
                m.things.push(Thing { mesh: SHELL, at: Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, a * 20.0, a * 31.0 + rnd(id, 11) * 6.0, 0.0), p), color: paint(0.8, 0.55, 0.2, 0.0), glow: 0.0, layer: 0.0, solid: true });
            }
        }
        let sway = (t * 1.3 + s.seed as f32).sin() * 0.012;
        let at = turn * Mat4::from_translation(Vec3::Z * kick * 0.018) * Mat4::from_rotation_y(sway);
        m.things.push(Thing { mesh: s.mesh, at, color: s.color, glow: 0.0, layer: 2.0, solid: true });
    }

    pub fn camera(&self, t: f32) -> Camera {
        // Time, place, what it looks at, angle of view.
        let keys: [(f32, Vec3, Vec3, f32); 10] = [
            (0.0, Vec3::new(-1.5, 1.0, 40.0), Vec3::new(0.5, 3.4, 0.0), 58.0),
            (3.5, Vec3::new(0.8, 0.75, 20.0), Vec3::new(0.2, 1.9, -8.0), 56.0),
            (6.0, Vec3::new(1.9, 1.55, 7.2), Vec3::new(0.0, 1.2, -10.0), 56.0),
            (8.3, Vec3::new(-0.2, 1.75, 4.6), Vec3::new(-2.6, 1.3, -12.0), 58.0),
            (10.5, Vec3::new(0.3, 1.8, 5.2), Vec3::new(-3.2, 2.6, -12.0), 60.0),
            (13.5, Vec3::new(0.25, 1.0, -0.5), Vec3::new(1.4, 1.1, -16.0), 56.0),
            (16.5, Vec3::new(3.0, 1.5, -8.0), Vec3::new(0.8, 2.4, -24.0), 60.0),
            (19.0, Vec3::new(1.4, 6.5, -5.0), Vec3::new(0.0, 1.5, -27.0), 62.0),
            (22.0, Vec3::new(0.0, 14.0, 12.0), Vec3::new(0.0, 4.0, -30.0), 62.0),
            (SECONDS + 1.0, Vec3::new(0.0, 17.0, 24.0), Vec3::new(0.0, 6.0, -30.0), 62.0),
        ];
        let t = t.clamp(0.0, SECONDS);
        let i = (0..keys.len() - 1).rev().find(|&i| keys[i].0 <= t).unwrap_or(0);
        let k = |j: i32| keys[(i as i32 + j).clamp(0, keys.len() as i32 - 1) as usize];
        let (a, b, c, d) = (k(-1), k(0), k(1), k(2));
        let span = c.0 - b.0;
        let u = (t - b.0) / span;
        let soft = |a0: Vec3, b0: Vec3, c0: Vec3, d0: Vec3| {
            let slope = |p: Vec3, q: Vec3, tp: f32, tq: f32| if tq > tp { (q - p) / (tq - tp) * span } else { Vec3::ZERO };
            let (m0, m1) = (slope(a0, c0, a.0, c.0), slope(b0, d0, b.0, d.0));
            let (u2, u3) = (u * u, u * u * u);
            b0 * (2.0 * u3 - 3.0 * u2 + 1.0) + m0 * (u3 - 2.0 * u2 + u) + c0 * (3.0 * u2 - 2.0 * u3) + m1 * (u3 - u2)
        };
        let mut pos = soft(a.1, b.1, c.1, d.1);
        let look = soft(a.2, b.2, c.2, d.2);
        // The blast shakes the camera, and it is never completely still.
        let e = t - BLAST_AT;
        let shake = 0.006 + if e > 0.0 { 0.09 * (-e * 2.4).exp() } else { 0.0 };
        pos += Vec3::new((t * 31.0).sin() + (t * 7.0).sin(), (t * 37.0).sin() + (t * 9.0).cos(), 0.0) * shake * 0.5;
        Camera { pos, look, fov: b.3 + (c.3 - b.3) * u }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_second_is_always_the_same() {
        let s = Scene::new();
        for t in [0.0, 5.0, 9.3, 20.0] {
            let (a, b) = (s.at(t), s.at(t));
            assert_eq!(a.things.len(), b.things.len());
            assert_eq!(bytemuck::cast_slice::<_, u8>(&a.lights), bytemuck::cast_slice::<_, u8>(&b.lights));
            assert_eq!(bytemuck::cast_slice::<_, u8>(&a.bits), bytemuck::cast_slice::<_, u8>(&b.bits));
        }
    }

    #[test]
    fn everything_fits_in_the_buffers_and_stays_finite() {
        let s = Scene::new();
        for i in 0..=(SECONDS * 20.0) as i32 {
            let t = i as f32 / 20.0;
            let m = s.at(t);
            assert!(m.things.len() < crate::gpu::MAX_THINGS, "{} things", m.things.len());
            assert!(m.lights.len() < crate::gpu::MAX_LIGHTS, "{} lights", m.lights.len());
            assert!(m.bits.len() < crate::gpu::MAX_BITS, "{} bits", m.bits.len());
            assert!(m.things.iter().all(|x| x.at.is_finite() && x.mesh < s.meshes.len()));
            assert!(m.bits.iter().all(|b| b.pos.is_finite() && b.dir.is_finite()));
            let c = s.camera(t);
            assert!(c.pos.is_finite() && c.pos.y > 0.3 && c.pos.x.abs() < 7.0 && c.pos.distance(c.look) > 1.0, "camera at {t}: {:?}", c.pos);
        }
    }
}
