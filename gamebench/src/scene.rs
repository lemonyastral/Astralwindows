//! The street: what stands where, and what happens at every moment. The same second always looks exactly the same.

use crate::mesh::{mat, Mesh};
use crate::pack::Pack;
use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3, Vec4};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How long one run is.
pub const SECONDS: f32 = 24.0;
pub const SECONDS2: f32 = 16.0;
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
    /// The meshes that are drawn as glass.
    pub glass: Vec<usize>,
    /// First picture and number of pictures of everybody who runs.
    runs: Vec<(usize, usize)>,
    pub meshes: Vec<Mesh>,
    fixed: Vec<Thing>,
    fixed_lights: Vec<Light>,
    shooters: Vec<Shooter>,
}

// Meshes with a fixed number.
const CAR: usize = 0;
const GLASS: usize = 1;
const WHEEL: usize = 2;
const COVERED: usize = 3;
const BAR: usize = 4;
const BULB: usize = 5;
const SIGN: usize = 6;
const CHUNK: usize = 7;
const SHELL: usize = 8;
const LAMP: usize = 9;
const GROUND: usize = 10;
const SMALL: usize = 11;
pub const CARTON_MESH: usize = CARTON;
pub const CRATE_MESH: usize = CRATE;
pub const BULB_MESH: usize = BULB;
const PISTOL: usize = 12;
const HYDRANT: usize = 13;
const BIN: usize = 14;
const BAG: usize = 15;
const BOX: usize = 16;
const BARRIER: usize = 17;
const CABINET: usize = 18;
const COVER: usize = 19;
const DRUM: usize = 20;
const TREE: usize = 21;
const CARTON: usize = 22;
const CRATE: usize = 23;
const TABLE: usize = 24;
const PLANT: usize = 25;
const PLANTER: usize = 26;
const BENCH: usize = 27;
const HOUSES: usize = 28;
/// The shop windows of every kind of house.
const PANES: usize = HOUSES + 6;
const PEOPLE: usize = PANES + 6;

const WHEEL_R: f32 = 0.38;
/// Where the wheels sit: half the width, front and back.
const WHEELS: (f32, f32, f32) = (0.975, -1.487, 1.31);

/// One house. The front looks to +x. The upper floors are ready-made pieces, the shops and the back are built here.
fn house(pack: &Pack, name: &str, wall: u32, seed: u32) -> Result<(Mesh, Mesh), String> {
    let mut m = pack.mesh(name)?;
    let mut glass = Mesh::default();
    let (left, bays, floors) = pack.plan(name)?;
    let (w, deep) = (bays as f32 * 3.0, 14.0);
    let h = 4.5 + floors as f32 * 3.0;
    let mid = left + w * 0.5;
    // The shops go five metres in. Above and behind them the house is closed.
    m.cube(Vec3::new(-deep * 0.5 - 0.32, (h + 4.4) * 0.5, mid), Vec3::new(deep, h - 4.4, w), wall);
    m.cube(Vec3::new(-deep * 0.5 - 0.32 - 2.7, 2.2, mid), Vec3::new(deep - 5.4, 4.4, w), wall);
    m.cube(Vec3::new(-3.0, 3.76, mid), Vec3::new(5.5, 0.08, w), mat::PLASTER);
    m.cube(Vec3::new(-3.0, 0.0, mid), Vec3::new(5.5, 0.06, w), mat::CONCRETE);
    for z in [left + 0.02, left + w - 0.02] {
        m.cube(Vec3::new(-0.17, h * 0.5, z), Vec3::new(0.33, h, 0.04), wall);
        m.cube(Vec3::new(-3.0, 2.2, z), Vec3::new(5.5, 4.4, 0.05), wall);
    }
    m.cube(Vec3::new(-0.3, h + 0.35, mid), Vec3::new(0.4, 0.75, w), wall);
    m.bevel(Vec3::new(-5.0, h + 0.9, mid + 1.0), Vec3::new(2.4, 1.6, 2.0), 0.05, mat::METAL);
    m.tube(Vec3::new(-3.0, h, mid - 2.0), Vec3::new(-3.0, h + 4.5, mid - 2.0), 0.03, 6, mat::METAL);
    // Air conditioners hang under some of the windows.
    for f in 0..floors {
        for b in 0..bays {
            if rnd(seed * 97 + f as u32 * 13, b as u32) > 0.8 {
                let ac = pack.mesh(if (f + b) % 2 == 0 { "exterior_aircon_unit-0" } else { "exterior_aircon_unit-1" })?;
                m.add(&ac, Vec3::new(0.24, 4.5 + f as f32 * 3.0 - 0.42, left + b as f32 * 3.0 + 1.1), Mat3::from_rotation_y(-FRAC_PI_2));
            }
        }
    }
    // Shops.
    let shops = (bays / 2).max(1);
    let sw = w / shops as f32;
    m.cube(Vec3::new(-0.14, 4.08, mid), Vec3::new(0.38, 0.84, w), mat::CONCRETE);
    m.bevel(Vec3::new(0.06, 4.44, mid), Vec3::new(0.34, 0.14, w), 0.03, mat::CONCRETE);
    for s in 0..=shops {
        let z = (left + s as f32 * sw).clamp(left + 0.3, left + w - 0.3);
        m.bevel(Vec3::new(-0.1, 1.85, z), Vec3::new(0.5, 3.7, 0.6), 0.03, mat::CONCRETE);
        m.bevel(Vec3::new(-0.08, 0.2, z), Vec3::new(0.58, 0.4, 0.7), 0.03, mat::CONCRETE);
        m.bevel(Vec3::new(-0.08, 3.6, z), Vec3::new(0.58, 0.16, 0.7), 0.03, mat::CONCRETE);
    }
    for s in 0..shops {
        let z = left + (s as f32 + 0.5) * sw;
        if closed(seed, s as u32) {
            // Closed, with roller shutters.
            m.cube(Vec3::new(-0.3, 1.9, z), Vec3::new(0.04, 3.7, sw - 0.6), mat::CONCRETE);
            let n = ((sw - 0.7) / 1.5) as i32;
            for i in 0..n {
                let d = pack.mesh(if (i + s) % 2 == 0 { "rollershutter_door-0" } else { "rollershutter_door-1" })?;
                let mut big = Mesh::default();
                big.add(&d, Vec3::ZERO, Mat3::from_diagonal(Vec3::new(1.34, 1.42, 1.0)));
                m.add(&big, Vec3::new(-0.14, 0.02, z + (i as f32 - (n - 1) as f32 * 0.5) * 1.5), Mat3::from_rotation_y(-FRAC_PI_2));
            }
        } else {
            glass.cube(Vec3::new(-0.24, 2.1, z), Vec3::new(0.012, 3.1, sw - 0.6), mat::CAR_GLASS);
            shop(&mut m, pack, z, sw, seed * 10 + s as u32)?;
            m.bevel(Vec3::new(-0.2, 0.3, z), Vec3::new(0.2, 0.6, sw - 0.6), 0.02, mat::CONCRETE);
            let n = 4;
            for i in 0..=n {
                let zz = z + (i as f32 / n as f32 - 0.5) * (sw - 0.65);
                m.bevel(Vec3::new(-0.2, 2.0, zz), Vec3::new(0.09, 3.3, 0.06), 0.01, mat::PLASTIC);
            }
            m.bevel(Vec3::new(-0.2, 2.75, z), Vec3::new(0.09, 0.06, sw - 0.6), 0.01, mat::PLASTIC);
        }
    }
    for s in 1..shops {
        // Walls between the shops.
        m.cube(Vec3::new(-3.0, 1.9, left + s as f32 * sw), Vec3::new(5.4, 3.7, 0.12), mat::PLASTER);
    }
    m.tube(Vec3::new(0.12, 0.1, left + 0.2), Vec3::new(0.12, h, left + 0.2), 0.055, 12, mat::METAL);
    Ok((m, glass))
}

/// Is the shop closed? Used for the shutter, the furniture and the light, so it is decided in one place.
fn closed(seed: u32, s: u32) -> bool {
    rnd(seed, 40 + s) < 0.3
}

/// The inside of a shop, a cafe or a lounge. The window is at x = -0.24 and the back wall at x = -5.7.
fn shop(m: &mut Mesh, pack: &Pack, z: f32, wide: f32, seed: u32) -> Result<(), String> {
    let mut put = |name: &str, x: f32, y: f32, dz: f32, turn: f32| -> Result<(), String> {
        m.add(&pack.mesh(name)?, Vec3::new(x, y, z + dz), Mat3::from_rotation_y(turn));
        Ok(())
    };
    let side = wide * 0.5 - 0.6;
    // Turned like this, things look out at the street.
    let out = -FRAC_PI_2;
    let r = |k: u32| rnd(seed, 60 + k);
    let small = ["ceramic_vase_01-0", "ceramic_vase_03-0", "brass_vase_03-0", "long_life_food-0", "long_life_food-1", "long_life_food-3", "wine_bottles_01-0", "wine_bottles_01-2"];
    match seed % 3 {
        0 => {
            // Cafe.
            let n = ((wide - 1.0) / 2.1) as i32;
            for i in 0..n {
                let dz = (i as f32 - (n - 1) as f32 * 0.5) * 2.1;
                let x = if i % 2 == 0 { -1.5 } else { -2.5 };
                put("round_wooden_table_01-0", x, 0.03, dz, r(i as u32) * 3.0)?;
                put("ceramic_vase_03-0", x + 0.1, 1.04, dz - 0.1, r(i as u32) * 6.0)?;
                for (k, a) in [0.4f32, 2.3, 4.4].into_iter().enumerate() {
                    let a = a + r(i as u32 + 9) + k as f32 * 0.1;
                    put("dining_chair_02-0", x + a.sin() * 0.95, 0.03, dz + a.cos() * 0.95, a)?;
                }
            }
            for i in 0..((wide - 1.4) / 2.5) as i32 + 1 {
                let dz = i as f32 * 2.5 - side + 1.4;
                if dz + 1.2 > wide * 0.5 {
                    break;
                }
                put("modern_wooden_cabinet-0", -4.4, 0.03, dz, out)?;
                for k in 0..6u32 {
                    put(small[(r(k + i as u32 * 7) * 8.0) as usize % 8], -4.4, 0.71, dz - 1.0 + k as f32 * 0.4, r(k) * 6.0)?;
                }
            }
            put("CashRegister_01-0", -4.35, 0.71, side - 0.6, out)?;
        }
        1 => {
            // Shop with shelves.
            let n = ((wide - 0.6) / 1.12) as i32;
            for i in 0..n {
                let dz = (i as f32 - (n - 1) as f32 * 0.5) * 1.12;
                put("wooden_display_shelves_01-0", -5.4, 0.03, dz, PI)?;
                for k in 0..4u32 {
                    put(small[(r(k + i as u32 * 5) * 8.0) as usize % 8], -5.4, 1.59, dz - 0.4 + k as f32 * 0.26, r(k) * 6.0)?;
                }
                put("hanging_picture_frame_01-0", -5.62, 2.3, dz, out)?;
            }
            for dz in [-side * 0.5, side * 0.5] {
                put("steel_frame_shelves_03-0", -3.0, 0.03, dz, FRAC_PI_2 * 0.0)?;
                for k in 0..7u32 {
                    put(small[(r(k + 30) * 8.0) as usize % 8], -3.0 + (k as f32 - 3.0) * 0.3, 2.34, dz, r(k) * 6.0)?;
                }
            }
            // The window display.
            for i in 0..(wide / 1.3) as u32 {
                let dz = i as f32 * 1.3 - side + 0.3;
                put(["wooden_crate_01-few-0", "cardboard_box_01-0", "wooden_crate_02-few-0"][i as usize % 3], -0.9, 0.6, dz, r(i) - 0.5)?;
                put(["Television_01-0", "boombox-0", "ceramic_vase_01-0", "potted_plant_04-0"][i as usize % 4], -0.9, [0.95, 0.94, 1.06][i as usize % 3], dz, out + (r(i + 3) - 0.5))?;
            }
        }
        _ => {
            // Lounge.
            for (i, dz) in [-side * 0.55, side * 0.55].into_iter().enumerate() {
                put("sofa_02-0", -3.4, 0.03, dz, out)?;
                put("coffee_table_round_01-0", -2.1, 0.03, dz, 0.0)?;
                put("ceramic_vase_03-0", -2.1, 0.52, dz + 0.1, 0.0)?;
                put("mid_century_lounge_chair-0", -1.1, 0.03, dz + 0.9, 1.9 + i as f32)?;
                put("fancy_picture_frame_01-0", -5.62, 1.7, dz, out)?;
                put("hanging_picture_frame_01-0", -5.62, 1.6, dz + 1.0, out)?;
            }
            for k in 0..5u32 {
                put("bar_chair_round_01-0", -4.4, 0.03, (k as f32 - 2.0) * 0.8, r(k) * 3.0)?;
            }
        }
    }
    put("pachira_aquatica_01-2", -0.95, 0.03, -side + 0.1, r(1) * 6.0)?;
    put("pachira_aquatica_01-0", -5.1, 0.03, side, r(2) * 6.0)?;
    // Lamps in the ceiling.
    for x in [-1.6f32, -4.0] {
        for dz in [-side * 0.5, side * 0.5] {
            m.bevel(Vec3::new(x, 3.68, z + dz), Vec3::new(0.14, 0.06, 1.3), 0.02, mat::HEADLIGHT);
        }
    }
    Ok(())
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
    // Posts along the kerb.
    for s in [-1.0f32, 1.0] {
        for (from, n) in [(8.0f32, 5), (30.0, 4), (-14.0, 4)] {
            for k in 0..n {
                let (x, z) = (s * 7.65, from + k as f32 * 1.4);
                m.tube(Vec3::new(x, 0.15, z), Vec3::new(x, 1.1, z), 0.055, 18, mat::PLASTIC);
                m.tube(Vec3::new(x, 0.95, z), Vec3::new(x, 1.02, z), 0.058, 18, mat::CHROME);
            }
        }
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
    pub fn new(pack: &Pack) -> Result<Scene, String> {
        let mut meshes = vec![pack.mesh("car")?, pack.mesh("car-glass")?, pack.mesh("wheel")?, pack.mesh("covered")?];
        let mut bar = Mesh::default();
        bar.bevel(Vec3::ZERO, Vec3::new(0.5, 0.1, 0.24), 0.035, mat::GLOW);
        meshes.push(bar);
        let mut bulb = Mesh::default();
        bulb.bevel(Vec3::ZERO, Vec3::ONE, 0.2, mat::GLOW);
        meshes.push(bulb);
        let mut sign = Mesh::default();
        sign.cube(Vec3::ZERO, Vec3::ONE, mat::SIGN);
        meshes.push(sign);
        let mut chunk = Mesh::default();
        chunk.bevel(Vec3::ZERO, Vec3::new(1.0, 0.45, 0.7), 0.08, mat::METAL);
        meshes.push(chunk);
        let mut shell = Mesh::default();
        shell.lathe_x(Vec3::ZERO, &[(-0.02, 0.0), (-0.02, 0.0055), (0.016, 0.0055), (0.022, 0.004), (0.022, 0.0)], 10, mat::CLOTH);
        meshes.push(shell);
        meshes.push(lamp());
        meshes.push(ground());
        let mut small = Mesh::default();
        props(&mut small);
        meshes.push(small);
        for n in ["service_pistol-2", "fire_hydrant-0", "metal_trash_can-1", "trashbag-0", "cardboard_box_01-0", "concrete_road_barrier-0", "utility_box_01-0", "water_manhole_cover-0", "barrel_03-0", "tree-small", "cardboard_box_01-few-0", "wooden_crate_01-few-0", "outdoor_table_chair_set_01-0", "pachira_aquatica_01-3", "planter_box_02-0", "modular_street_seating-8"] {
            meshes.push(pack.mesh(n)?);
        }
        let mut kinds = Vec::new();
        let mut panes = Vec::new();
        for i in 0..6u32 {
            let name = format!("h{i}");
            let (walls, glass) = house(pack, &name, if i % 2 == 0 { mat::PLASTER } else { mat::BRICK }, i + 1)?;
            meshes.push(walls);
            panes.push(glass);
            kinds.push(pack.plan(&name)?);
        }
        meshes.append(&mut panes);
        let cast = ["cop1", "cop2", "cop3", "bad1", "bad2", "bad3"];
        let mut grips = Vec::new();
        for c in cast {
            for n in [c.to_string(), format!("{c}-low")] {
                meshes.push(pack.mesh(&n)?);
                grips.push(Vec3::from(pack.grip(&n)?));
            }
        }
        let mut runs = Vec::new();
        for r in 1..=4 {
            let first = meshes.len();
            while pack.has(&format!("run{r}-{}", meshes.len() - first)) {
                meshes.push(pack.mesh(&format!("run{r}-{}", meshes.len() - first))?);
            }
            if meshes.len() == first {
                return Err("city.pack does not belong to this version".into());
            }
            runs.push((first, meshes.len() - first));
        }

        let mut fixed = Vec::new();
        let mut lights = Vec::new();
        fixed.push(Thing { mesh: GROUND, at: Mat4::IDENTITY, color: paint(0.42, 0.41, 0.4, 0.3), glow: 0.0, layer: 0.0, solid: true });
        fixed.push(Thing { mesh: SMALL, at: Mat4::IDENTITY, color: paint(0.4, 0.4, 0.4, 0.3), glow: 0.0, layer: 0.0, solid: true });
        let high = meshes[TREE].v.iter().map(|v| v.pos[1]).fold(0.0, f32::max).max(0.1);
        let tree = 7.0 / high;
        let mut trees: Vec<Thing> = Vec::new();
        let mut stand = |mesh: usize, x: f32, y: f32, z: f32, turn: f32| fixed.push(Thing { mesh, at: Mat4::from_translation(Vec3::new(x, y, z)) * Mat4::from_rotation_y(turn), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
        for i in 0..22u32 {
            let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let z = 43.0 - i as f32 * 5.3 + rnd(i, 1) * 2.0;
            if (z - CROSS).abs() < 10.0 {
                continue;
            }
            let (kerb, wall, r) = (s * 8.1, s * 10.45, rnd(i, 2) * TAU);
            match i % 6 {
                0 => stand(HYDRANT, kerb, 0.15, z, r),
                1 => {
                    stand(BIN, wall, 0.15, z, r);
                    stand(BIN, wall - s * 0.1, 0.15, z + 0.95, r * 1.7);
                    stand(BAG, wall - s * 0.55, 0.15, z + 0.5, r * 2.1);
                }
                2 => stand(CABINET, s * 10.6, 0.15, z, if s > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 }),
                3 | 4 => {
                    for k in 0..6u32 {
                        let (a, b) = (rnd(i * 7, k) * 0.9, k as f32 * 0.5);
                        stand(if (k + i) % 3 == 0 { BOX } else { BAG }, wall - s * a, 0.15, z + b, r + k as f32 * 2.3);
                    }
                    stand(BOX, wall, 0.49, z + 0.5, r);
                }
                _ => {
                    stand(DRUM, wall, 0.15, z, r);
                    stand(DRUM, wall - s * 0.2, 0.15, z + 0.75, r + 1.0);
                }
            }
        }
        for i in 0..14u32 {
            let s = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let z = 50.0 - i as f32 * 12.2;
            if (z - CROSS).abs() < 9.0 {
                continue;
            }
            // About seven metres high, never two that look the same.
            let big = 1.0 + (rnd(i, 90) - 0.5) * 0.35;
            trees.push(Thing { mesh: TREE, at: Mat4::from_scale_rotation_translation(Vec3::new(big, big * (0.92 + rnd(i, 91) * 0.2), big) * tree, Quat::from_rotation_y(rnd(i, 92) * TAU), Vec3::new(s * 8.75, 0.1, z)), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
            stand(PLANTER, s * 8.75, 0.1, z + 0.0, FRAC_PI_2);
            let (a, b) = (s * 9.9, z + 3.6);
            if (b - CROSS).abs() > 10.0 {
                match i % 3 {
                    0 => stand(TABLE, a, 0.15, b, rnd(i, 93)),
                    1 => stand(BENCH, s * 8.5, 0.15, b, if s > 0.0 { FRAC_PI_2 } else { -FRAC_PI_2 }),
                    _ => stand(PLANT, s * 10.5, 0.15, b, rnd(i, 94) * 6.0),
                }
            }
        }
        for (x, z, r) in [(-6.0f32, 1.6f32, 0.25f32), (6.2, 1.2, -0.2), (-5.4, -21.5, 0.6), (0.0, 7.2, 1.62)] {
            if x != 0.0 {
                stand(BARRIER, x, 0.0, z, r);
            }
        }
        for (x, z) in [(1.6f32, 16.0f32), (-3.3, 4.0), (2.4, -13.0)] {
            stand(COVER, x, -0.055, z, z);
        }
        fixed.append(&mut trees);
        // The corner houses have a second front, towards the crossing.
        for (x, k, c) in [(-20.4f32, 4usize, (0.55f32, 0.5f32, 0.45f32)), (20.4, 2, (0.6, 0.46, 0.38))] {
            let w = kinds[k].1 as f32 * 3.0;
            let mid = kinds[k].0 + w * 0.5;
            let at = Mat4::from_translation(Vec3::new(x, 0.15, CROSS - 10.6)) * Mat4::from_rotation_y(-FRAC_PI_2) * Mat4::from_translation(Vec3::new(0.0, 0.0, -mid));
            fixed.push(Thing { mesh: HOUSES + k, at, color: paint(c.0, c.1, c.2, 0.37), glow: 0.12, layer: 10.0, solid: true });
            fixed.push(Thing { mesh: PANES + k, at, color: Vec4::ONE, glow: 0.0, layer: 5.0, solid: false });
        }
        // Two big screens on the walls towards the crossing.
        for (x, z, w, y) in [(-18.4f32, CROSS - 9.9, 10.4f32, 14.0f32), (19.0, CROSS - 9.9, 8.6, 12.0)] {
            fixed.push(Thing { mesh: SIGN, at: Mat4::from_scale_rotation_translation(Vec3::new(w, w * 0.5625, 0.3), Quat::IDENTITY, Vec3::new(x, y, z)), color: paint(1.0, 1.0, 1.0, x), glow: 0.85, layer: 99.0, solid: false });
            for o in [-0.28f32, 0.28] {
                lights.push(Light { pos: Vec3::new(x + o * w, y - 1.0, z + 2.0), radius: 26.0, color: Vec3::new(0.75, 0.25, 0.85) * 26.0, kind: 2, dir: Vec3::Y, cone: 0.0 });
            }
        }
        let tints = [(0.6, 0.55, 0.5), (0.55, 0.42, 0.34), (0.5, 0.5, 0.52), (0.6, 0.4, 0.34), (0.42, 0.44, 0.5), (0.46, 0.52, 0.48), (0.66, 0.6, 0.52)];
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
                    let w = kinds[k].1 as f32 * 3.0;
                    let odd = kinds[k].0 + w * 0.5;
                    let turn = if side < 0.0 { 0.0 } else { PI };
                    let c = tints[(rnd(n, 3) * 7.0) as usize % 7];
                    let mid = z - w * 0.5;
                    let zz = mid + if side < 0.0 { -odd } else { odd };
                    fixed.push(Thing { mesh: HOUSES + k, at: Mat4::from_translation(Vec3::new(side * 11.2, 0.15, zz)) * Mat4::from_rotation_y(turn), color: paint(c.0, c.1, c.2, rnd(n, 5)), glow: 0.12, layer: 10.0, solid: true });
                    let at = Mat4::from_translation(Vec3::new(side * 11.2, 0.15, zz)) * Mat4::from_rotation_y(turn);
                    fixed.push(Thing { mesh: PANES + k, at, color: Vec4::ONE, glow: 0.0, layer: 5.0, solid: false });
                    let shops = (kinds[k].1 / 2).max(1);
                    for s in 0..shops {
                        if z > -80.0 && !closed(k as u32 + 1, s as u32) {
                            let p = Vec3::new(-2.4, 3.1, kinds[k].0 + (s as f32 + 0.5) * w / shops as f32);
                            lights.push(Light { pos: at.transform_point3(p), radius: 7.5, color: Vec3::new(1.0, 0.84, 0.64) * 17.0, kind: 0, dir: Vec3::Y, cone: 0.0 });
                        }
                    }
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
            fixed.push(Thing { mesh: HOUSES + 4, at: Mat4::from_scale_rotation_translation(Vec3::new(1.0, 1.0, 1.0), Quat::from_rotation_y(if s < 0.0 { 0.0 } else { PI }), at), color: paint(0.4, 0.4, 0.44, rnd(i, 33)), glow: 0.0, layer: 10.0, solid: false });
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
            fixed.push(Thing { mesh: BULB, at: Mat4::from_scale_rotation_translation(Vec3::new(0.6, 0.03, 0.22), Quat::IDENTITY, p), color: warm.extend(0.0), glow: 30.0, layer: 7.0, solid: false });
            lights.push(Light { pos: p - Vec3::Y * 0.15, radius: 24.0, color: warm * 100.0, kind: 1, dir: Vec3::new(s * 0.08, -1.0, 0.0).normalize(), cone: 0.12 });
        }
        for (x, z, d) in [(7.7f32, CROSS + 8.0, -1.0f32), (-7.7, CROSS - 8.0, 1.0)] {
            for o in [2.2f32, 5.0] {
                fixed.push(Thing { mesh: BULB, at: Mat4::from_scale_rotation_translation(Vec3::splat(0.2), Quat::IDENTITY, Vec3::new(x + d * o, 6.05, z + 0.08)), color: paint(1.0, 0.05, 0.03, 0.0), glow: 9.0, layer: 0.0, solid: false });
            }
        }

        // Who stands where, which way they aim, and whether they crouch.
        let s = |who: usize, low: bool, x: f32, z: f32, aim: f32, seed: u32| Shooter {
            pos: Vec3::new(x, 0.0, z),
            aim,
            mesh: PEOPLE + who * 2 + low as usize,
            color: Vec4::ONE,
            muzzle: grips[who * 2 + low as usize],
            seed,
        };
        let shooters = vec![
            s(0, false, -3.7, 1.9, -0.1, 1),
            s(1, true, -1.2, 1.75, -0.02, 2),
            s(1, false, 3.5, 1.75, 0.1, 3),
            s(0, true, 5.0, 0.9, 0.2, 4),
            s(2, false, 0.75, 2.9, 0.03, 9),
            s(3, false, -1.6, -18.6, PI - 0.05, 5),
            s(4, true, 2.8, -18.4, PI + 0.08, 6),
            s(5, false, 4.6, -20.9, PI + 0.12, 7),
        ];
        Ok(Scene { glass: std::iter::once(GLASS).chain(PANES..PANES + 6).collect(), runs, meshes, fixed, fixed_lights: lights, shooters })
    }

    /// `layer`: 1 for police colours, 3 for burnt.
    fn car(&self, m: &mut Moment, at: Mat4, color: Vec4, roll: f32, lamps: f32, layer: f32) {
        m.things.push(Thing { mesh: CAR, at, color, glow: lamps, layer, solid: true });
        if layer < 2.5 {
            m.things.push(Thing { mesh: GLASS, at, color, glow: 0.0, layer: 0.0, solid: false });
        }
        let (wx, front, back) = WHEELS;
        for (x, z) in [(-wx, front), (wx, front), (-wx, back), (wx, back)] {
            m.things.push(Thing { mesh: WHEEL, at: at * Mat4::from_translation(Vec3::new(x, WHEEL_R, z)) * Mat4::from_rotation_x(roll) * Mat4::from_rotation_y(if x > 0.0 { PI } else { 0.0 }), color: Vec4::ONE, glow: 0.0, layer: if layer > 2.5 { 3.0 } else { 0.0 }, solid: true });
        }
        if lamps > 0.0 {
            let dir = at.transform_vector3(Vec3::new(0.0, -0.1, -1.0)).normalize();
            m.lights.push(Light { pos: at.transform_point3(Vec3::new(0.0, 0.64, -2.5)), radius: 26.0, color: Vec3::new(1.0, 0.92, 0.8) * 34.0 * lamps, kind: 1, dir, cone: 0.8 });
        }
    }

    fn police(&self, m: &mut Moment, at: Mat4, t: f32, off: f32) {
        self.car(m, at, paint(0.5, 0.52, 0.55, 0.0), 0.0, 1.0, 1.0);
        for (x, c, ph) in [(-0.3f32, Vec3::new(1.0, 0.03, 0.02), 0.0f32), (0.3, Vec3::new(0.03, 0.12, 1.0), 0.5)] {
            let k = ((t * 2.3 + off + ph).fract() * 2.0).min(1.0);
            let on = if k < 1.0 && (k * 3.0).fract() < 0.6 { 1.0 } else { 0.05 };
            m.things.push(Thing { mesh: BAR, at: at * Mat4::from_translation(Vec3::new(x, 1.2, 0.12)), color: c.extend(0.0), glow: 26.0 * on, layer: 0.0, solid: false });
            m.lights.push(Light { pos: at.transform_point3(Vec3::new(x * 1.5, 1.55, 0.12)), radius: 17.0, color: c * 38.0 * on, kind: 0, dir: Vec3::Y, cone: 0.0 });
        }
    }

    /// Everything as it is `t` seconds in.
    pub fn fixed_lights(&self) -> usize {
        self.fixed_lights.len()
    }

    /// Balls that stand for the cars in the physics test.
    pub fn obstacles() -> Vec<(Vec3, f32)> {
        let mut v = Vec::new();
        for (x, z, turn) in [(-2.6f32, -0.2f32, 1.12f32), (3.0, -0.6, -1.2), (1.0, -16.3, 1.25), (4.7, -12.2, PI + 0.35)] {
            for k in [-1.55f32, -0.55, 0.45, 1.4] {
                let d = Mat3::from_rotation_y(turn) * Vec3::Z * k;
                v.push((Vec3::new(x + d.x, 0.1, z + d.z), 0.98));
            }
        }
        v
    }

    /// `calm` leaves out the people, the shooting and the explosion.
    pub fn at(&self, t: f32, calm: bool) -> Moment {
        let mut m = Moment { things: self.fixed.clone(), lights: self.fixed_lights.clone(), ..Default::default() };
        let place = |x: f32, z: f32, turn: f32| Mat4::from_translation(Vec3::new(x, 0.0, z)) * Mat4::from_rotation_y(turn);
        self.police(&mut m, place(-2.6, -0.2, 1.12), t, 0.0);
        self.police(&mut m, place(3.0, -0.6, -1.2), t, 0.37);
        // Getaway cars.
        self.car(&mut m, place(1.0, -16.3, 1.25), paint(0.03, 0.03, 0.036, 0.0), 0.0, 0.0, 0.0);
        self.car(&mut m, place(4.7, -12.2, PI + 0.35), paint(0.55, 0.02, 0.025, 0.0), 0.0, 0.7, 0.0);
        // Parked.
        for (i, (x, z)) in [(-5.7f32, 15.5f32), (5.75, 12.0), (-5.75, 25.0), (5.7, 24.5), (-5.75, 33.0), (5.75, 36.0), (5.75, -46.0), (-5.75, -52.0)].into_iter().enumerate() {
            let c = [paint(0.02, 0.2, 0.42, 0.0), paint(0.42, 0.42, 0.44, 0.0), Vec4::ZERO, paint(0.7, 0.3, 0.02, 0.0), paint(0.3, 0.02, 0.03, 0.0), Vec4::ZERO, paint(0.02, 0.14, 0.07, 0.0), paint(0.6, 0.6, 0.62, 0.0)][i];
            let at = place(x, z, if x < 0.0 { PI } else { 0.0 });
            if c == Vec4::ZERO {
                m.things.push(Thing { mesh: COVERED, at, color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
            } else {
                self.car(&mut m, at, c, 0.0, 0.0, 0.0);
            }
        }
        if calm {
            return m;
        }
        // People who run for their lives: from where, how fast and which of them.
        for (i, (x, z, who, from, speed)) in [(-9.0f32, -6.0f32, 0usize, 0.6f32, 3.4f32), (9.3, -9.0, 1, 0.2, 3.3), (-8.7, -13.0, 2, 1.4, 5.2), (9.0, 3.0, 0, 0.0, 3.4), (8.8, -17.0, 2, 2.0, 5.2), (-9.4, 6.0, 1, 0.4, 3.3)].into_iter().enumerate() {
            let go = (t - from).max(0.0) * speed;
            let (first, n) = self.runs[who];
            let k = ((t * 30.0) as usize + i * 7) % n;
            m.things.push(Thing { mesh: first + k, at: Mat4::from_translation(Vec3::new(x + (go * 0.21).sin() * 0.25, 0.15, z + go)) * Mat4::from_rotation_y(PI), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
        }
        // More police come running from behind.
        for i in 0..3u32 {
            let go = ((t - 0.5 - i as f32 * 0.5) * 3.6).clamp(0.0, 60.0);
            let (first, n) = self.runs[3];
            let stop = 40.0 - go;
            if stop > 3.4 + i as f32 {
                let x = [-4.6f32, 2.6, 4.2][i as usize];
                m.things.push(Thing { mesh: first + ((t * 30.0) as usize + i as usize * 9) % n, at: place(x, stop, 0.0), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
            }
        }
        // Traffic on the crossing road.
        for i in 0..8u32 {
            let dir = if i % 2 == 0 { 1.0f32 } else { -1.0 };
            let speed = 9.0 + rnd(i, 50) * 5.0;
            let x = ((i as f32 * 27.0 + t * speed) % 200.0 - 100.0) * dir;
            let c = paint(rnd(i, 51) * 0.5, rnd(i, 52) * 0.4, rnd(i, 53) * 0.5, 0.0);
            self.car(&mut m, place(x, CROSS + dir * 2.6 + if i % 4 > 1 { dir * 0.7 } else { 0.0 }, -dir * FRAC_PI_2), c, -t * speed / WHEEL_R, 0.8, 0.0);
        }

        // The car that blows up.
        let home = Vec3::new(-4.7, 0.0, -11.0);
        let b = t - BLAST_AT;
        m.blast = home;
        m.blast_age = b.max(0.0);
        if b < 0.0 {
            self.car(&mut m, place(home.x, home.z, 0.25), paint(0.05, 0.24, 0.26, 0.0), 0.0, 0.0, 0.0);
        } else {
            let air = (b / 1.5).min(1.0);
            let y = 2.7 * 4.0 * air * (1.0 - air) + 0.05;
            let tip = Quat::from_euler(EulerRot::YXZ, 0.25 + air * 0.5, air * 0.35 * (1.0 - air) * 4.0, (1.0 - (1.0 - air).powi(2)) * 0.12);
            let at = Mat4::from_rotation_translation(tip, home + Vec3::new(-0.4 * air, y, -0.8 * air));
            self.car(&mut m, at, paint(0.012, 0.011, 0.01, 0.0), 0.0, 0.0, 3.0);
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
        if age >= life {
            return;
        }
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
        let gap = 0.21;
        let start = 1.0 + rnd(s.seed, 2) * 1.2;
        let mut kick = 0.0f32;
        let turn = Mat4::from_translation(s.pos) * Mat4::from_rotation_y(s.aim);
        let gun = turn.transform_point3(s.muzzle + Vec3::new(0.0, 0.045, -0.2));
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
                    let hot = Vec4::new(16.0, 9.0, 3.2, 0.0) * f;
                    m.bits.push(Bit { pos: gun + dir * 0.1, size: 0.42, dir, kind: 3, color: hot, seed: rnd(id, 3), turn: 0.0, pad: [0.0; 2] });
                    m.bits.push(Bit { pos: gun + dir * 0.3, size: 0.2, dir, kind: 3, color: hot, seed: rnd(id, 4), turn: 0.0, pad: [0.0; 2] });
                    m.lights.push(Light { pos: gun + dir * 0.3, radius: 15.0, color: Vec3::new(1.0, 0.62, 0.28) * 26.0 * f, kind: 0, dir: Vec3::Y, cone: 0.0 });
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
                let from = turn.transform_point3(s.muzzle + Vec3::Y * 0.05);
                let land = (v.y + (v.y * v.y + 2.0 * 9.81 * from.y).sqrt()) / 9.81;
                let a = age.min(land);
                let p = from + v * a - Vec3::Y * 4.905 * a * a + Vec3::Y * 0.01;
                m.things.push(Thing { mesh: SHELL, at: Mat4::from_rotation_translation(Quat::from_euler(EulerRot::XYZ, a * 20.0, a * 31.0 + rnd(id, 11) * 6.0, 0.0), p), color: paint(0.8, 0.55, 0.2, 0.0), glow: 0.0, layer: 0.0, solid: true });
            }
        }
        let sway = (t * 1.3 + s.seed as f32).sin() * 0.012;
        let at = turn * Mat4::from_translation(Vec3::Z * kick * 0.018) * Mat4::from_rotation_y(sway);
        m.things.push(Thing { mesh: s.mesh, at, color: s.color, glow: 0.0, layer: 0.0, solid: true });
        // The pistol jumps a little with every shot.
        let hold = s.muzzle + Vec3::new(0.0, -0.075, -0.045);
        m.things.push(Thing { mesh: PISTOL, at: at * Mat4::from_translation(hold) * Mat4::from_rotation_x(kick * 0.13) * Mat4::from_rotation_y(FRAC_PI_2), color: Vec4::ONE, glow: 0.0, layer: 0.0, solid: true });
    }

    /// The camera of graphics test 1.
    pub fn camera(&self, t: f32) -> Camera {
        // Time, place, what it looks at, angle of view.
        let keys = [
            (0.0, Vec3::new(-1.5, 1.0, 40.0), Vec3::new(0.5, 3.4, 0.0), 58.0),
            (3.5, Vec3::new(0.8, 0.75, 20.0), Vec3::new(0.2, 1.9, -8.0), 56.0),
            (6.0, Vec3::new(-0.1, 1.45, 5.3), Vec3::new(-0.7, 1.25, -10.0), 56.0),
            (8.3, Vec3::new(-0.35, 1.6, 4.4), Vec3::new(-2.6, 1.3, -12.0), 58.0),
            (10.5, Vec3::new(0.3, 1.8, 5.2), Vec3::new(-3.2, 2.6, -12.0), 60.0),
            (13.5, Vec3::new(0.25, 1.0, -0.5), Vec3::new(1.4, 1.1, -16.0), 56.0),
            (16.5, Vec3::new(-0.9, 1.5, -13.6), Vec3::new(-1.0, 1.4, -19.5), 56.0),
            (19.0, Vec3::new(1.4, 6.5, -5.0), Vec3::new(0.0, 1.5, -27.0), 62.0),
            (22.0, Vec3::new(0.0, 14.0, 12.0), Vec3::new(0.0, 4.0, -30.0), 62.0),
            (SECONDS + 1.0, Vec3::new(0.0, 17.0, 24.0), Vec3::new(0.0, 6.0, -30.0), 62.0),
        ];
        let mut c = fly(&keys, t.clamp(0.0, SECONDS));
        // The blast shakes the camera, and it is never completely still.
        shake(&mut c, t, t - BLAST_AT);
        c
    }

    /// Graphics test 2: close to the fire and the water, in slow motion.
    pub fn camera2(&self, t: f32) -> Camera {
        let keys = [
            (0.0, Vec3::new(0.2, 0.55, -3.0), Vec3::new(-4.7, 1.4, -11.0), 58.0),
            (4.0, Vec3::new(0.7, 0.42, -7.6), Vec3::new(-5.0, 2.6, -11.0), 62.0),
            (8.0, Vec3::new(-0.6, 0.6, -13.4), Vec3::new(-5.6, 2.0, -9.6), 60.0),
            (12.0, Vec3::new(-4.2, 1.2, -19.2), Vec3::new(-0.4, 1.3, -12.0), 58.0),
            (SECONDS2 + 1.0, Vec3::new(0.0, 3.4, -27.0), Vec3::new(0.0, 1.8, -6.0), 60.0),
        ];
        let mut c = fly(&keys, t.clamp(0.0, SECONDS2));
        shake(&mut c, t, Self::slow(t) - BLAST_AT);
        c
    }

    /// The moment on the street that graphics test 2 shows.
    pub fn slow(t: f32) -> f32 {
        BLAST_AT - 0.4 + t * 0.5
    }

    /// The camera of the physics test and of the combined test.
    pub fn camera3(&self, t: f32) -> Camera {
        let a = 0.5 + t * 0.07;
        Camera { pos: Vec3::new(a.sin() * 6.0, 4.2 + (t * 0.3).sin() * 1.3, -9.0 + a.cos() * 16.0), look: Vec3::new(0.0, 1.2, -11.0), fov: 62.0 }
    }
}

fn shake(c: &mut Camera, t: f32, e: f32) {
    let shake = 0.006 + if e > 0.0 { 0.09 * (-e * 2.4).exp() } else { 0.0 };
    c.pos += Vec3::new((t * 31.0).sin() + (t * 7.0).sin(), (t * 37.0).sin() + (t * 9.0).cos(), 0.0) * shake * 0.5;
}

/// Goes softly through all places.
fn fly(keys: &[(f32, Vec3, Vec3, f32)], t: f32) -> Camera {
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
        Camera { pos: soft(a.1, b.1, c.1, d.1), look: soft(a.2, b.2, c.2, d.2), fov: b.3 + (c.3 - b.3) * u }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_second_is_always_the_same() {
        let Ok(p) = Pack::load() else { return println!("city.pack is not here") };
        let s = Scene::new(&p).unwrap();
        for t in [0.0, 5.0, 9.3, 20.0] {
            let (a, b) = (s.at(t, false), s.at(t, false));
            assert_eq!(a.things.len(), b.things.len());
            assert_eq!(bytemuck::cast_slice::<_, u8>(&a.lights), bytemuck::cast_slice::<_, u8>(&b.lights));
            assert_eq!(bytemuck::cast_slice::<_, u8>(&a.bits), bytemuck::cast_slice::<_, u8>(&b.bits));
        }
    }

    #[test]
    fn everything_fits_in_the_buffers_and_stays_finite() {
        let Ok(p) = Pack::load() else { return println!("city.pack is not here") };
        let s = Scene::new(&p).unwrap();
        for i in 0..=(SECONDS * 20.0) as i32 {
            let t = i as f32 / 20.0;
            let m = s.at(t, false);
            assert!(m.things.len() < crate::gpu::MAX_THINGS, "{} things", m.things.len());
            assert!(m.lights.len() < crate::gpu::MAX_LIGHTS, "{} lights", m.lights.len());
            assert!(m.bits.len() < crate::gpu::MAX_BITS, "{} bits", m.bits.len());
            assert!(m.things.iter().all(|x| x.at.is_finite() && x.mesh < s.meshes.len()));
            assert!(m.bits.iter().all(|b| b.pos.is_finite() && b.dir.is_finite()));
            for c in [s.camera(t), s.camera2(t), s.camera3(t)] {
                assert!(c.pos.is_finite() && c.pos.y > 0.3 && c.pos.x.abs() < 7.0 && c.pos.distance(c.look) > 1.0, "camera at {t}: {:?}", c.pos);
            }
        }
    }
}
