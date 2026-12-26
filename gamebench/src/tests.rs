//! The tests themselves: what they show, how long they last and what they measure.

use crate::gpu::Show;
use crate::memory::Memory;
use crate::physics::World;
use crate::scene::{Scene, Thing, BULB_MESH, CARTON_MESH, CRATE_MESH, SECONDS, SECONDS2};
use crate::score::Round;
use crate::stats;
use glam::{Mat4, Vec4};
use std::sync::mpsc::Receiver;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Test {
    Graphics1,
    Graphics2,
    Cpu,
    Memory,
    Combined,
}

pub const ALL: [Test; 5] = [Test::Graphics1, Test::Graphics2, Test::Cpu, Test::Memory, Test::Combined];

/// The picture runs this long before anything is measured, so that nothing from the start disturbs.
const WARM: f32 = 1.5;
/// The physics test always does exactly this many steps, and the combined test this many frames.
const STEPS: u32 = 600;
const FRAMES: u32 = 480;
const LIMIT: f32 = 45.0;

impl Test {
    pub fn name(self) -> &'static str {
        match self {
            Test::Graphics1 => "Graphics test 1",
            Test::Graphics2 => "Graphics test 2",
            Test::Cpu => "Processor test",
            Test::Memory => "Memory test",
            Test::Combined => "Combined test",
        }
    }
}

/// The loose things as they are drawn: crates, and some that glow.
pub fn loose(w: &World) -> Vec<Thing> {
    let r = crate::scene::rnd;
    w.bodies
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let i = i as u32;
            let glow = r(i, 20) > 0.97;
            let h = r(i, 21);
            let color = if glow {
                [Vec4::new(1.0, 0.12, 0.5, 0.0), Vec4::new(0.1, 0.6, 1.0, 0.0), Vec4::new(1.0, 0.5, 0.1, 0.0)][(h * 3.0) as usize % 3]
            } else {
                Vec4::new(0.5 + 0.4 * h, 0.35 + 0.3 * r(i, 22), 0.25 + 0.3 * r(i, 23), h)
            };
            // The boxes stand on the ground in the file, so they are moved to turn round their middle.
            let crate_ = h > 0.45;
            let (mesh, long, tall) = if glow { (BULB_MESH, 1.0, 0.0) } else if crate_ { (CRATE_MESH, 0.82, 0.35) } else { (CARTON_MESH, 0.52, 0.34) };
            let size = b.radius * if glow { 1.3 } else { 2.1 } / long;
            Thing {
                mesh,
                at: Mat4::from_scale_rotation_translation(glam::Vec3::splat(size), b.turn, b.pos) * Mat4::from_translation(glam::Vec3::new(0.0, -tall * 0.5, 0.0)),
                color,
                glow: if glow { 5.0 } else { 0.0 },
                layer: 7.0,
                solid: !glow,
            }
        })
        .collect()
}

/// One time through all tests. It is told when a frame has been drawn and says what the next one shows.
pub struct Runner {
    pub at: usize,
    /// Shortens everything, for quick checks. 1 is the real test.
    short: f32,
    begin: Instant,
    last: Instant,
    pub ms: Vec<f64>,
    pub first_ms: Vec<f32>,
    world: Option<World>,
    things: Vec<Thing>,
    memory: Option<Receiver<Memory>>,
    got: [Option<stats::Pass>; 3],
    cpu: f64,
    mem: Option<Memory>,
    count: u32,
}

pub enum Next {
    Go,
    /// Another test starts: forget earlier frames.
    Cut,
    Done(Box<Round>),
    Failed(String),
}

impl Runner {
    pub fn new(short: f32) -> Runner {
        let now = Instant::now();
        Runner { at: 0, short, begin: now, last: now, ms: Vec::with_capacity(1 << 16), first_ms: vec![], world: None, things: vec![], memory: None, got: [None; 3], cpu: 0.0, mem: None, count: 0 }
    }

    pub fn test(&self) -> Test {
        ALL[self.at]
    }

    fn time(&self) -> f32 {
        self.last.duration_since(self.begin).as_secs_f32() - WARM
    }

    fn length(&self) -> f32 {
        self.short * match self.test() {
            Test::Graphics1 => SECONDS,
            Test::Graphics2 => SECONDS2,
            _ => LIMIT,
        }
    }

    fn goal(&self) -> u32 {
        ((if self.test() == Test::Cpu { STEPS } else { FRAMES }) as f32 * self.short).max(4.0) as u32
    }

    pub fn progress(&self) -> f32 {
        match self.test() {
            Test::Graphics1 | Test::Graphics2 => self.time() / self.length(),
            Test::Cpu | Test::Combined => self.count as f32 / self.goal() as f32,
            Test::Memory => (self.time() + WARM) / 8.0,
        }
    }

    /// Called right before a frame is drawn.
    pub fn tick(&mut self, free_ram: u64) -> Next {
        let now = Instant::now();
        let gap = now.duration_since(self.last).as_secs_f64() * 1000.0;
        // Only frames that both began and ended after the warm-up count.
        let counts = self.time() > 0.0;
        self.last = now;
        let t = self.time();
        let over = t >= self.length();
        let done = match self.test() {
            Test::Graphics1 | Test::Graphics2 => {
                if counts {
                    self.ms.push(gap);
                }
                over && self.ms.len() >= 3
            }
            Test::Cpu => {
                let w = self.world.get_or_insert_with(|| World::new(Scene::obstacles()));
                if t > 0.0 {
                    let s = Instant::now();
                    w.step();
                    self.ms.push(s.elapsed().as_secs_f64() * 1000.0);
                    self.count += 1;
                }
                self.things = loose(w);
                (self.count >= self.goal() || over) && self.count >= 3
            }
            Test::Memory => {
                let short = self.short < 1.0;
                let rx = self.memory.get_or_insert_with(|| {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || tx.send(crate::memory::run(free_ram, short)));
                    rx
                });
                match rx.try_recv() {
                    Ok(m) => self.mem = Some(m),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return Next::Failed("The memory test stopped. There may be too little free memory.".into()),
                    // The picture stands still, so that drawing does not take memory speed away.
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
                }
                self.mem.is_some()
            }
            Test::Combined => {
                let w = self.world.get_or_insert_with(|| World::new(Scene::obstacles()));
                if counts {
                    self.ms.push(gap);
                    self.count += 1;
                }
                // The same steps are done for the same frames on every PC.
                w.step();
                self.things = loose(w);
                (self.count >= self.goal() || over) && self.count >= 3
            }
        };
        if !done {
            return Next::Go;
        }
        let pass = stats::pass(&self.ms);
        match (self.test(), pass) {
            (Test::Memory, _) => {}
            (_, None) => return Next::Failed("Too few frames were drawn to measure anything.".into()),
            (Test::Graphics1, p) => {
                self.got[0] = p;
                self.first_ms = self.ms.iter().map(|m| *m as f32).collect();
            }
            (Test::Graphics2, p) => self.got[1] = p,
            (Test::Combined, p) => self.got[2] = p,
            (Test::Cpu, Some(p)) => self.cpu = p.average,
        }
        self.ms.clear();
        self.world = None;
        self.things.clear();
        self.count = 0;
        self.at += 1;
        self.begin = Instant::now();
        self.last = self.begin;
        if self.at < ALL.len() {
            return Next::Cut;
        }
        self.at = 0;
        match (self.got, self.mem) {
            ([Some(graphics1), Some(graphics2), Some(combined)], Some(memory)) => Next::Done(Box::new(Round { graphics1, graphics2, cpu: self.cpu, memory, combined })),
            _ => Next::Failed("A test gave no result.".into()),
        }
    }

    pub fn show<'a>(&'a self, scene: &Scene) -> Show<'a> {
        let t = self.time().max(0.0);
        match self.test() {
            Test::Graphics1 => Show { t, cam: scene.camera(t), calm: false, day: true, extra: &[], rays: 1 },
            Test::Graphics2 => Show { t: Scene::slow(t), cam: scene.camera2(t), calm: false, day: false, extra: &[], rays: 3 },
            Test::Cpu => {
                let s = self.count as f32 / 60.0;
                Show { t: s, cam: scene.camera3(s), calm: true, day: true, extra: &self.things, rays: 1 }
            }
            Test::Memory => Show { t: 5.0, cam: scene.camera(3.0), calm: true, day: true, extra: &[], rays: 1 },
            Test::Combined => {
                let s = self.count as f32 / 60.0;
                Show { t: 7.0 + s, cam: scene.camera3(s + 20.0), calm: false, day: false, extra: &self.things, rays: 1 }
            }
        }
    }
}
