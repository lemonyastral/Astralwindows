//! Astral City: a game benchmark that looks and loads like a modern game.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gpu;
mod memory;
mod mesh;
mod pack;
mod physics;
mod scene;
mod score;
mod stats;
mod tests;
mod text;
mod ui;

use gpu::{Gpu, Setup, Show};
use scene::{Camera, Scene, SECONDS};
use score::{Outcome, Round};
use tests::{Next, Runner, Test};
use std::sync::Arc;
use std::time::Instant;
use text::Pen;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

#[derive(Clone)]
struct Options {
    shots: Vec<f32>,
    out: String,
    warm: u32,
    res: Option<(u32, u32)>,
    material: u32,
    rays: u32,
    ray_tracing: bool,
    backends: Option<wgpu::Backends>,
    passes: usize,
    json: Option<String>,
    windowed: bool,
    seconds: f32,
    /// Which test or page `--shot` draws.
    scene: String,
    /// Starts right away and closes when it is done.
    auto: bool,
    label: String,
}

fn options() -> Result<Options, String> {
    let mut o = Options { shots: vec![], out: "shot".into(), warm: 24, res: None, material: 2048, rays: 1, ray_tracing: true, backends: None, passes: 3, json: None, windowed: false, seconds: SECONDS, scene: "1".into(), auto: false, label: String::new() };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().ok_or(format!("{k} needs a value"));
        let bad = |k: &str| format!("{k} has a value that cannot be read");
        match k.as_str() {
            "--shot" => o.shots = v()?.split(',').map(|x| x.parse().map_err(|_| bad("--shot"))).collect::<Result<_, _>>()?,
            "--out" => o.out = v()?,
            "--warm" => o.warm = v()?.parse().map_err(|_| bad("--warm"))?,
            "--size" => {
                let s = v()?;
                let (w, h) = s.split_once('x').ok_or(bad("--size"))?;
                let r: (u32, u32) = (w.parse().map_err(|_| bad("--size"))?, h.parse().map_err(|_| bad("--size"))?);
                if !(320..=7680).contains(&r.0) || !(180..=4320).contains(&r.1) {
                    return Err("The size must be between 320x180 and 7680x4320".into());
                }
                o.res = Some(r);
            }
            "--materials" => {
                o.material = v()?.parse().map_err(|_| bad("--materials"))?;
                if ![512, 1024, 2048, 4096, 8192].contains(&o.material) {
                    return Err("Materials can be 512, 1024, 2048, 4096 or 8192".into());
                }
            }
            "--rays" => o.rays = v()?.parse::<u32>().map_err(|_| bad("--rays"))?.clamp(1, 16),
            "--extreme" => {
                // 4K picture, 8K materials and four times as many rays.
                o.res = Some((3840, 2160));
                o.material = 8192;
                o.rays = 4;
            }
            "--no-ray-tracing" => o.ray_tracing = false,
            "--api" => o.backends = Some(match v()?.as_str() { "dx12" => wgpu::Backends::DX12, "vulkan" => wgpu::Backends::VULKAN, _ => return Err("--api can be dx12 or vulkan".into()) }),
            "--passes" => o.passes = v()?.parse::<usize>().map_err(|_| bad("--passes"))?.clamp(1, 10),
            "--seconds" => o.seconds = v()?.parse::<f32>().map_err(|_| bad("--seconds"))?.clamp(1.0, SECONDS),
            "--json" => o.json = Some(v()?),
            "--window" => o.windowed = true,
            "--scene" => o.scene = v()?,
            "--run" => o.auto = true,
            "--label" => o.label = v()?.chars().take(40).collect(),
            _ => return Err(format!("Unknown choice: {k}")),
        }
    }
    Ok(o)
}

/// DirectX 12 first, like most games. Vulkan only when it is the one that can do ray tracing here.
async fn pick(want_rt: bool, only: Option<wgpu::Backends>, window: Option<&Arc<Window>>) -> Result<(wgpu::Adapter, Option<wgpu::Surface<'static>>), String> {
    let tries = match only {
        Some(b) => vec![b],
        None if cfg!(windows) => vec![wgpu::Backends::DX12, wgpu::Backends::VULKAN],
        None => vec![wgpu::Backends::VULKAN],
    };
    let mut spare = None;
    for b in tries {
        let inst = gpu::instance(b);
        let surface = match window {
            Some(w) => match inst.create_surface(w.clone()) { Ok(s) => Some(s), Err(_) => continue },
            None => None,
        };
        let found = inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), ..Default::default() }).await;
        if let Ok(a) = found {
            if !want_rt || a.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
                return Ok((a, surface));
            }
            spare.get_or_insert((a, surface));
        }
    }
    spare.ok_or("No graphics card with DirectX 12 or Vulkan was found".into())
}

fn shots(o: &Options) -> Result<(), String> {
    let start = Instant::now();
    let pack = pack::Pack::load()?;
    let scene = Scene::new(&pack)?;
    let tris: usize = scene.at(5.0, false).things.iter().map(|t| scene.meshes[t.mesh].i.len() / 3).sum();
    println!("{} triangles in the street, shapes made in {:.1} s", tris, start.elapsed().as_secs_f32());
    let (adapter, _) = pollster::block_on(pick(o.ray_tracing, o.backends, None))?;
    let res = o.res.unwrap_or((1280, 720));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = pollster::block_on(Gpu::new(&adapter, &scene, &pack, &Setup { res, material: o.material, rays: o.rays, ray_tracing: o.ray_tracing, format }))?;
    println!("{} ({}), ray tracing: {}", gpu.info.name, gpu.info.backend, gpu.ray_tracing);
    let size = wgpu::Extent3d { width: res.0, height: res.1, depth_or_array_layers: 1 };
    let tex = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, texture_binding_view_dimension: None, view_formats: &[] });
    let view = tex.create_view(&Default::default());
    for &t in &o.shots {
        gpu.cut();
        let mut world = physics::World::new(Scene::obstacles());
        if matches!(o.scene.as_str(), "cpu" | "combined") {
            for _ in 0..((t * 60.0) as u32).saturating_sub(o.warm) {
                world.step();
            }
        }
        page(&mut gpu, o, res)?;
        // Run up to the moment like the real test does, so the picture is what the test shows.
        for i in (0..=o.warm).rev() {
            still(&mut gpu, &scene, &mut world, &o.scene, (t - i as f32 / 60.0).max(0.0), &view, res);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        }
        let row = (res.0 * 4).next_multiple_of(256);
        let buf = gpu.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * res.1) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(tex.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, size);
        gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| ());
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let data = buf.slice(..).get_mapped_range().map_err(|e| e.to_string())?;
        let path = format!("{}-{:05.2}.png", o.out, t);
        let file = std::fs::File::create(&path).map_err(|e| format!("{path}: {e}"))?;
        let mut png = png::Encoder::new(std::io::BufWriter::new(file), res.0, res.1);
        png.set_color(png::ColorType::Rgb);
        png.set_depth(png::BitDepth::Eight);
        let rgb: Vec<u8> = data.chunks(row as usize).flat_map(|r| r[..res.0 as usize * 4].chunks(4).flat_map(|p| [p[0], p[1], p[2]])).collect();
        png.write_header().and_then(|mut w| w.write_image_data(&rgb)).map_err(|e| e.to_string())?;
        println!("{path} after {:.0} s", start.elapsed().as_secs_f32());
    }
    Ok(())
}

/// Draws one frame of any test, for pictures without a window.
fn still(gpu: &mut Gpu, scene: &Scene, world: &mut physics::World, which: &str, t: f32, view: &wgpu::TextureView, res: (u32, u32)) {
    let mut extra = vec![];
    if matches!(which, "cpu" | "combined") {
        world.step();
        extra = tests::loose(world);
    }
    let show = match which {
        "2" => Show { t: Scene::slow(t), cam: scene.camera2(t), calm: false, day: false, extra: &[], rays: 3 },
        "cpu" => Show { t, cam: scene.camera3(t), calm: true, day: true, extra: &extra, rays: 1 },
        "combined" => Show { t: 7.0 + t, cam: scene.camera3(t + 20.0), calm: false, day: false, extra: &extra, rays: 1 },
        // "look:x,y,z,x,y,z" stands somewhere and looks at something.
        _ if which.starts_with("look:") => {
            let v: Vec<f32> = which[5..].split(',').filter_map(|x| x.parse().ok()).collect();
            let g = |i: usize| v.get(i).copied().unwrap_or(1.0);
            Show { t, cam: Camera { pos: glam::Vec3::new(g(0), g(1), g(2)), look: glam::Vec3::new(g(3), g(4), g(5)), fov: 58.0 }, calm: false, day: true, extra: &[], rays: 1 }
        }
        _ => Show { t, cam: scene.camera(t), calm: false, day: which != "night", extra: &[], rays: 1 },
    };
    gpu.render(scene, show, view, res);
}

/// Lays an example page over the picture, so that the menu can be looked at without a window.
fn page(gpu: &mut Gpu, o: &Options, res: (u32, u32)) -> Result<(), String> {
    let pen = Pen::new();
    let k = ui::scale(res.0, res.1);
    match o.scene.as_str() {
        "menu" => {
            let m = Menu::new(o);
            let items = m.items();
            let p = ui::menu(&pen, k, res.1 as f32 / k, &ui::MenuPage { items: &items, at: 0, about: m.about(), card: "Example graphics card", processor: "Example processor", ram: "32 GB".into(), last: None });
            gpu.overlay(0, 0, p);
        }
        "results" => {
            // Numbers that are made up, and the page says so.
            let (old, now) = example();
            let ms: Vec<f32> = (0..900u32).map(|i| 8.0 + scene::rnd(i, 1) * 1.5 + if i % 211 == 0 { 9.0 } else { 0.0 } + (i as f32 * 0.02).sin() * 2.0).collect();
            let p = ui::results(&pen, k, &now, Some(&old), &ms);
            gpu.overlay((res.0 - p.0 as u32) / 2, (res.1 - p.1 as u32) / 2, p);
        }
        "hud" => {
            let ms: Vec<f32> = (0..160u32).map(|i| 8.0 + scene::rnd(i, 1) * 2.0).collect();
            let p = ui::hud(&pen, k, &ui::Live { name: "Graphics test 1", detail: "Example".into(), done: 0.4, fps: 112.0, low: 74.0, high: 161.0, ms: &ms, unit: "FPS" });
            gpu.overlay((32.0 * k) as u32, (32.0 * k) as u32, p);
        }
        _ => {}
    }
    Ok(())
}

fn example() -> (Outcome, Outcome) {
    let p = |a: f64| stats::Pass { average: a, low1: a * 0.72, low01: a * 0.55, slowest: a * 0.4, fastest: a * 1.5, frames: 1000, seconds: 10.0 };
    let make = |label: &str, when: u64, k: [f64; 3]| {
        let rounds: Vec<Round> = k.into_iter().map(|k| Round { graphics1: p(92.0 * k), graphics2: p(61.0 * k), cpu: 540.0 * (2.0 - k), memory: memory::Memory { gb_per_second: 58.0, nanoseconds: 78.0 }, combined: p(66.0 * k) }).collect();
        Outcome { version: score::VERSION, label: label.into(), when, preset: "Example".into(), width: 2560, height: 1440, materials: 2048, rays: 1, ray_tracing: true, api: "dx12".into(), graphics_card: "Example, not a real result".into(), driver: String::new(), processor: "Example, not a real result".into(), ram_gb: 32.0, points: score::middle(&rounds), rounds }
    };
    (make("Before", 1, [1.0, 1.006, 0.995]), make("After", 2, [1.05, 1.043, 1.056]))
}

/// Name, size of the picture, size of the materials and light rays per pixel.
const PRESETS: [(&str, (u32, u32), u32, u32, &str); 5] = [
    ("Full HD", (1920, 1080), 2048, 1, "1920 x 1080. For most gaming PCs."),
    ("1440p", (2560, 1440), 2048, 1, "2560 x 1440. For fast gaming PCs."),
    ("4K Ultra", (3840, 2160), 2048, 2, "3840 x 2160 and twice the light rays."),
    ("4K Extreme", (3840, 2160), 4096, 4, "4K, 4K materials and four times the light rays."),
    ("8K Extreme", (7680, 4320), 8192, 4, "7680 x 4320 and 8K materials. Needs a very large graphics memory."),
];
const LABELS: [&str; 3] = ["Not marked", "Before", "After"];

struct Menu {
    at: usize,
    preset: usize,
    ray_tracing: bool,
    runs: usize,
    label: usize,
}

impl Menu {
    fn new(o: &Options) -> Menu {
        Menu { at: 0, preset: 0, ray_tracing: o.ray_tracing, runs: o.passes, label: 0 }
    }

    fn items(&self) -> Vec<ui::Item> {
        let v = |name, value: &str| ui::Item { name, value: value.into() };
        vec![
            v("Start benchmark", ""),
            v("Level", PRESETS[self.preset].0),
            v("Ray tracing", if self.ray_tracing { "On" } else { "Off" }),
            v("Runs", if self.runs == 1 { "1, quick" } else { "3, for comparing" }),
            v("Mark the result as", LABELS[self.label]),
            v("Stress test", ""),
            v("Look around freely", ""),
            v("Quit", ""),
        ]
    }

    fn about(&self) -> &'static str {
        match self.at {
            0 => "Graphics, processor, memory and all of it at once.\nLeave the mouse alone while it runs. Esc stops it.",
            1 => PRESETS[self.preset].4,
            2 => "Real light and mirrors. Some graphics cards cannot do it.",
            3 => "Three runs are needed to tell a real difference from chance.",
            4 => "Mark one result Before and one After your changes.\nAstral City compares them by itself.",
            5 => "Repeats graphics test 1 until you press Esc.\nShows if the PC slows down when it gets hot.",
            6 => "W A S D to move, the mouse to look, Shift for speed.\nSpace stops time. N changes between day and night.",
            _ => "",
        }
    }

    fn change(&mut self, d: isize) {
        let turn = |v: usize, n: usize| (v as isize + d).rem_euclid(n as isize) as usize;
        match self.at {
            1 => self.preset = turn(self.preset, PRESETS.len()),
            2 => self.ray_tracing = !self.ray_tracing,
            3 => self.runs = if self.runs == 1 { 3 } else { 1 },
            4 => self.label = turn(self.label, LABELS.len()),
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Benchmark,
    Stress,
    Free,
}

enum Stage {
    Menu,
    /// The message has to be on the screen before the long loading starts.
    Load(Mode, u8),
    Bench(Box<Runner>, Vec<Round>),
    Stress { begin: Instant, ms: Vec<f64>, loops: Vec<f64> },
    Free { pos: glam::Vec3, yaw: f32, pitch: f32, t: f32, stopped: bool, day: bool },
    Result,
}

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    config: wgpu::SurfaceConfiguration,
    gpu: Option<Gpu>,
    /// The settings the graphics card is loaded with.
    set: Option<((u32, u32), u32, u32, bool)>,
}

struct App {
    o: Options,
    scene: Scene,
    pack: pack::Pack,
    pen: Pen,
    live: Option<Live>,
    error: Option<String>,
    menu: Menu,
    stage: Stage,
    begin: Instant,
    last: Instant,
    recent: Vec<f32>,
    hud_from: Instant,
    hud_frames: u32,
    /// The overlay has to be drawn again.
    stale: bool,
    keys: std::collections::HashSet<KeyCode>,
    mouse: (f32, f32),
    look: (f32, f32),
    system: sysinfo::System,
    history: Vec<Outcome>,
    note: Option<String>,
}

impl App {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let mut attr = Window::default_attributes().with_title("Astral City");
        attr = if self.o.windowed { attr.with_inner_size(winit::dpi::PhysicalSize::new(1600, 900)) } else { attr.with_fullscreen(Some(Fullscreen::Borderless(None))) };
        let window = Arc::new(el.create_window(attr).map_err(|e| e.to_string())?);
        let (adapter, surface) = pollster::block_on(pick(self.o.ray_tracing, self.o.backends, Some(&window)))?;
        let surface = surface.ok_or("The window could not be connected to the graphics card")?;
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm)).ok_or("The screen format is not supported")?;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).ok_or("The screen is not supported by the graphics card")?;
        config.format = format;
        // No waiting for the screen, otherwise the result would only show the screen's Hz.
        config.present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Immediate) { wgpu::PresentMode::Immediate } else { wgpu::PresentMode::AutoNoVsync };
        config.desired_maximum_frame_latency = 2;
        if !adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY) {
            self.menu.ray_tracing = false;
        }
        self.live = Some(Live { window, surface, adapter, config, gpu: None, set: None });
        if self.o.auto {
            self.load(self.wanted())?;
            self.go(Mode::Benchmark);
        } else {
            // The menu does not need the big materials, so it opens faster.
            self.load((self.o.res.unwrap_or((1280, 720)), 1024.min(self.o.material), 1, self.menu.ray_tracing))?;
        }
        Ok(())
    }

    fn wanted(&self) -> ((u32, u32), u32, u32, bool) {
        // A size on the command line goes before the level in the menu.
        if self.o.auto || self.o.res.is_some() {
            return (self.o.res.unwrap_or(PRESETS[0].1), self.o.material, self.o.rays, self.menu.ray_tracing);
        }
        let p = PRESETS[self.menu.preset];
        (p.1, p.2, p.3, self.menu.ray_tracing)
    }

    fn load(&mut self, set: ((u32, u32), u32, u32, bool)) -> Result<(), String> {
        let l = self.live.as_mut().ok_or("There is no window")?;
        if l.set == Some(set) {
            return Ok(());
        }
        // The old one goes first, so that both never need memory at the same time.
        l.gpu = None;
        l.set = None;
        let gpu = pollster::block_on(Gpu::new(&l.adapter, &self.scene, &self.pack, &Setup { res: set.0, material: set.1, rays: set.2, ray_tracing: set.3, format: l.config.format }))?;
        l.surface.configure(&gpu.device, &l.config);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        l.gpu = Some(gpu);
        l.set = Some(set);
        Ok(())
    }

    fn pointer(&self, free: bool) {
        let Some(l) = &self.live else { return };
        l.window.set_cursor_visible(!free);
        let _ = if free { l.window.set_cursor_grab(CursorGrabMode::Confined).or_else(|_| l.window.set_cursor_grab(CursorGrabMode::Locked)) } else { l.window.set_cursor_grab(CursorGrabMode::None) };
    }

    fn go(&mut self, mode: Mode) {
        let now = Instant::now();
        self.stage = match mode {
            Mode::Benchmark => Stage::Bench(Box::new(Runner::new((self.o.seconds / SECONDS).min(1.0))), vec![]),
            Mode::Stress => Stage::Stress { begin: now, ms: vec![], loops: vec![] },
            Mode::Free => Stage::Free { pos: glam::Vec3::new(0.0, 1.7, 12.0), yaw: 0.0, pitch: 0.0, t: 0.0, stopped: false, day: true },
        };
        self.pointer(true);
        self.system.refresh_memory();
        self.recent.clear();
        (self.begin, self.last, self.hud_from, self.hud_frames) = (now, now, now, 0);
        if let Some(g) = self.live.as_mut().and_then(|l| l.gpu.as_mut()) {
            g.cut();
            g.no_overlay();
        }
    }

    fn back(&mut self) {
        self.stage = Stage::Menu;
        self.pointer(false);
        self.stale = true;
        self.begin = Instant::now();
        if let Some(g) = self.live.as_mut().and_then(|l| l.gpu.as_mut()) {
            g.cut();
            g.no_overlay();
        }
    }

    fn finish(&mut self, rounds: Vec<Round>, ms: Vec<f32>) -> Result<(), String> {
        let (Some(l), when) = (&mut self.live, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())) else { return Ok(()) };
        let Some(g) = &mut l.gpu else { return Ok(()) };
        let set = l.set.unwrap_or_default();
        let now = Outcome {
            version: score::VERSION,
            label: if self.o.auto { self.o.label.clone() } else if self.menu.label == 0 { String::new() } else { LABELS[self.menu.label].into() },
            when,
            preset: if self.o.auto || self.o.res.is_some() { "Own settings".into() } else { PRESETS[self.menu.preset].0.into() },
            width: g.res.0,
            height: g.res.1,
            materials: set.1,
            rays: set.2,
            ray_tracing: g.ray_tracing,
            api: g.info.backend.to_string(),
            graphics_card: g.info.name.clone(),
            driver: g.info.driver_info.clone(),
            processor: processor(&self.system),
            ram_gb: self.system.total_memory() as f64 / (1u64 << 30) as f64,
            points: score::middle(&rounds),
            rounds,
        };
        let old = score::earlier(&self.history, &now).cloned();
        let k = ui::scale(l.config.width, l.config.height);
        let page = ui::results(&self.pen, k, &now, old.as_ref(), &thin(&ms, 900));
        g.overlay(l.config.width.saturating_sub(page.0 as u32) / 2, l.config.height.saturating_sub(page.1 as u32) / 2, page);
        if let Some(path) = &self.o.json {
            std::fs::write(path, serde_json::to_string_pretty(&now).map_err(|e| e.to_string())?).map_err(|e| format!("The result could not be saved: {e}"))?;
        }
        self.history.push(now);
        // A result that cannot be saved is still shown.
        if let Some(d) = score::folder() {
            self.note = score::save(&d, &self.history).err();
        }
        self.stage = Stage::Result;
        self.pointer(false);
        self.begin = Instant::now();
        Ok(())
    }

    fn frame(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        if let Stage::Load(mode, n) = self.stage {
            if n >= 3 {
                self.load(self.wanted())?;
                self.go(mode);
                return Ok(());
            }
            self.stage = Stage::Load(mode, n + 1);
        }
        let now = Instant::now();
        let gap = now.duration_since(self.last).as_secs_f64() * 1000.0;
        self.last = now;
        self.recent.push(gap as f32);
        if self.recent.len() > 4000 {
            self.recent.drain(..2000);
        }
        // The next step of the benchmark.
        let mut finished = None;
        if let Stage::Bench(run, rounds) = &mut self.stage {
            let g = self.live.as_mut().and_then(|l| l.gpu.as_mut());
            // The processor and memory tests start from rest: nothing may still be drawing while they measure.
            if matches!(run.test(), Test::Cpu | Test::Memory) {
                if let Some(g) = &g {
                    g.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
                }
            }
            match run.tick(self.system.available_memory()) {
                Next::Go => {}
                Next::Cut => {
                    self.recent.clear();
                    if let Some(g) = g {
                        g.cut();
                    }
                }
                Next::Failed(e) => return Err(e),
                Next::Done(r) => {
                    rounds.push(*r);
                    let ms = std::mem::take(&mut run.first_ms);
                    if rounds.len() >= self.menu.runs {
                        finished = Some((std::mem::take(rounds), ms));
                    } else {
                        self.recent.clear();
                        **run = Runner::new((self.o.seconds / SECONDS).min(1.0));
                        if let Some(g) = g {
                            g.cut();
                        }
                    }
                }
            }
        }
        if let Some((rounds, ms)) = finished {
            self.finish(rounds, ms)?;
            if self.o.auto {
                // Everything is saved. Taking the scene apart piece by piece can be slow, so Windows does it.
                std::process::exit(0);
            }
        }

        let Some(l) = &mut self.live else { return Ok(()) };
        let (w, h) = (l.config.width, l.config.height);
        let k = ui::scale(w, h);
        let Some(g) = &mut l.gpu else { return Ok(()) };
        self.hud_frames += 1;
        let el_s = now.duration_since(self.hud_from).as_secs_f32();
        let tick = el_s > 0.25;
        let fps = self.hud_frames as f64 / el_s.max(1e-3) as f64;
        let age = now.duration_since(self.begin).as_secs_f32();
        let corner = ((32.0 * k) as u32, (32.0 * k) as u32);
        let tail = &self.recent[self.recent.len().saturating_sub(240)..];
        let range = |v: &[f64]| if v.len() < 3 { (0.0, 0.0) } else { (1000.0 / v.iter().copied().fold(0.0, f64::max), 1000.0 / v.iter().copied().fold(f64::MAX, f64::min)) };
        let show = match &mut self.stage {
            Stage::Menu | Stage::Load(..) => {
                if let Stage::Load(mode, _) = &self.stage {
                    let p = ui::message(&self.pen, k, "Loading", if *mode == Mode::Benchmark { "The benchmark starts by itself." } else { "Just a moment." });
                    g.overlay(w.saturating_sub(p.0 as u32) / 2, h.saturating_sub(p.1 as u32) / 2, p);
                } else if self.stale {
                    self.stale = false;
                    let items = self.menu.items();
                    let ram = format!("{:.0} GB", self.system.total_memory() as f64 / (1u64 << 30) as f64);
                    let cpu = processor(&self.system);
                    let p = ui::menu(&self.pen, k, h as f32 / k, &ui::MenuPage { items: &items, at: self.menu.at, about: self.note.as_deref().unwrap_or(self.menu.about()), card: &g.info.name, processor: &cpu, ram, last: self.history.last() });
                    g.overlay(0, 0, p);
                }
                // A slow walk behind the menu.
                let a = age * 0.09;
                let cam = Camera { pos: glam::Vec3::new(a.sin() * 2.2 - 1.0, 1.7 + (a * 1.7).sin() * 0.4, 9.0), look: glam::Vec3::new(-2.5, 2.0, -12.0), fov: 58.0 };
                Show { t: 3.0 + age % 5.5, cam, calm: false, day: true, extra: &[], rays: 1 }
            }
            Stage::Bench(run, rounds) => {
                if tick || self.hud_frames == 1 {
                    let (cpu, mem) = (run.test() == Test::Cpu, run.test() == Test::Memory);
                    let (low, high) = range(&run.ms);
                    let steps: Vec<f32> = run.ms.iter().rev().take(240).rev().map(|m| *m as f32).collect();
                    let speed = if mem { 0.0 } else if cpu { stats::pass(&run.ms).map_or(0.0, |p| p.average) } else { fps };
                    let detail = format!("Run {} of {}, test {} of {}", rounds.len() + 1, self.menu.runs, run.at + 1, tests::ALL.len());
                    let p = ui::hud(&self.pen, k, &ui::Live { name: run.test().name(), detail, done: run.progress(), fps: speed, low, high, ms: if cpu { &steps } else { tail }, unit: if mem { "" } else if cpu { "steps/s" } else { "FPS" } });
                    g.overlay(corner.0, corner.1, p);
                }
                run.show(&self.scene)
            }
            Stage::Stress { begin, ms, loops } => {
                let t = now.duration_since(*begin).as_secs_f32();
                if t > 1.0 {
                    ms.push(gap);
                }
                if t >= SECONDS {
                    loops.extend(stats::pass(ms).map(|p| p.average));
                    ms.clear();
                    *begin = now;
                    g.cut();
                }
                if tick {
                    let (low, high) = (loops.iter().copied().fold(f64::MAX, f64::min), loops.iter().copied().fold(0.0, f64::max));
                    let detail = if loops.len() > 1 { format!("Loop {}, steady {:.1} %", loops.len() + 1, low / high * 100.0) } else { format!("Loop {}", loops.len() + 1) };
                    let (low, high) = range(ms);
                    let p = ui::hud(&self.pen, k, &ui::Live { name: "Stress test", detail, done: t / SECONDS, fps, low, high, ms: tail, unit: "FPS" });
                    g.overlay(corner.0, corner.1, p);
                }
                let t = now.duration_since(*begin).as_secs_f32();
                Show { t, cam: self.scene.camera(t), calm: false, day: true, extra: &[], rays: 1 }
            }
            Stage::Free { pos, yaw, pitch, t, stopped, day } => {
                let dt = (gap / 1000.0).min(0.1) as f32;
                *yaw += self.look.0 * 0.0022;
                *pitch = (*pitch - self.look.1 * 0.0022).clamp(-1.5, 1.5);
                self.look = (0.0, 0.0);
                let dir = glam::Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
                let side = dir.cross(glam::Vec3::Y).normalize();
                let key = |a: KeyCode, b: KeyCode| self.keys.contains(&a) as i32 as f32 - self.keys.contains(&b) as i32 as f32;
                let mv = dir * key(KeyCode::KeyW, KeyCode::KeyS) + side * key(KeyCode::KeyD, KeyCode::KeyA) + glam::Vec3::Y * key(KeyCode::KeyE, KeyCode::KeyQ);
                *pos += mv.normalize_or_zero() * dt * if self.keys.contains(&KeyCode::ShiftLeft) { 14.0 } else { 4.0 };
                *pos = pos.clamp(glam::Vec3::new(-10.6, 0.35, -125.0), glam::Vec3::new(10.6, 40.0, 58.0));
                if !*stopped {
                    *t = (*t + dt) % SECONDS;
                }
                if tick {
                    let p = ui::hud(&self.pen, k, &ui::Live { name: "Look around", detail: if *stopped { "Time stopped".into() } else { "Esc: menu".into() }, done: *t / SECONDS, fps, low: 0.0, high: 0.0, ms: tail, unit: "FPS" });
                    g.overlay(corner.0, corner.1, p);
                }
                Show { t: *t, cam: Camera { pos: *pos, look: *pos + dir, fov: 75.0 }, calm: false, day: *day, extra: &[], rays: 1 }
            }
            Stage::Result => {
                // Nothing to measure any more, so the PC can rest.
                std::thread::sleep(std::time::Duration::from_millis(30));
                let a = age * 0.05;
                Show { t: 14.0, cam: self.scene.camera3(20.0 + a * 10.0), calm: false, day: true, extra: &[], rays: 1 }
            }
        };
        if tick {
            self.hud_from = now;
            self.hud_frames = 0;
        }
        use wgpu::CurrentSurfaceTexture as C;
        let frame = match l.surface.get_current_texture() {
            C::Success(f) | C::Suboptimal(f) => f,
            C::Outdated | C::Lost => {
                l.surface.configure(&g.device, &l.config);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let view = frame.texture.create_view(&Default::default());
        g.render(&self.scene, show, &view, (w, h));
        g.queue.present(frame);
        Ok(())
    }

    fn choose(&mut self, el: &ActiveEventLoop) {
        self.note = None;
        self.stale = true;
        match self.menu.at {
            0 => self.stage = Stage::Load(Mode::Benchmark, 0),
            5 => self.stage = Stage::Load(Mode::Stress, 0),
            6 => self.stage = Stage::Load(Mode::Free, 0),
            7 => el.exit(),
            _ => self.menu.change(1),
        }
    }

    fn key(&mut self, el: &ActiveEventLoop, code: KeyCode) {
        match (&mut self.stage, code) {
            (Stage::Menu, KeyCode::Escape) | (Stage::Result, KeyCode::Escape) => el.exit(),
            (Stage::Menu, KeyCode::ArrowDown) => self.menu.at = (self.menu.at + 1) % 8,
            (Stage::Menu, KeyCode::ArrowUp) => self.menu.at = (self.menu.at + 7) % 8,
            (Stage::Menu, KeyCode::ArrowRight) => self.menu.change(1),
            (Stage::Menu, KeyCode::ArrowLeft) => self.menu.change(-1),
            (Stage::Menu, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space) => self.choose(el),
            (Stage::Result, KeyCode::Enter | KeyCode::NumpadEnter) => self.back(),
            (Stage::Free { stopped, .. }, KeyCode::Space) => *stopped = !*stopped,
            (Stage::Free { day, .. }, KeyCode::KeyN) => *day = !*day,
            // A test that is stopped gives no result.
            (Stage::Bench(..), KeyCode::Escape) if self.o.auto => el.exit(),
            (Stage::Bench(..) | Stage::Stress { .. } | Stage::Free { .. }, KeyCode::Escape) => self.back(),
            _ => {}
        }
        self.stale = true;
    }
}

fn processor(s: &sysinfo::System) -> String {
    s.cpus().first().map_or_else(|| "Unknown".into(), |c| c.brand().split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Fewer values for the graph. The slowest frame of each part is kept, so stutter stays visible.
fn thin(ms: &[f32], n: usize) -> Vec<f32> {
    if ms.len() <= n {
        return ms.to_vec();
    }
    (0..n).map(|i| ms[i * ms.len() / n..(i + 1) * ms.len() / n].iter().copied().fold(0.0, f32::max)).collect()
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            if let Err(e) = self.start(el) {
                self.error = Some(e);
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => el.exit(),
            // Keys that were already held when the window got focus are not new key presses.
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                if let PhysicalKey::Code(c) = event.physical_key {
                    if event.state == ElementState::Pressed {
                        if self.keys.insert(c) || matches!(c, KeyCode::ArrowDown | KeyCode::ArrowUp) {
                            self.key(el, c);
                        }
                    } else {
                        self.keys.remove(&c);
                    }
                }
            }
            WindowEvent::Focused(false) => self.keys.clear(),
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(l) = &self.live {
                    let k = ui::scale(l.config.width, l.config.height);
                    let old = self.mouse;
                    self.mouse = (position.x as f32 / k, position.y as f32 / k);
                    // A mouse that just lies there when the window opens must not choose anything.
                    let moved = old.0 >= 0.0 && old != self.mouse;
                    if let (Stage::Menu, true, Some(i)) = (&self.stage, moved, ui::menu_hit(self.mouse.0, self.mouse.1, 8)) {
                        if i != self.menu.at {
                            self.menu.at = i;
                            self.stale = true;
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => match self.stage {
                Stage::Menu if ui::menu_hit(self.mouse.0, self.mouse.1, 8).is_some() => self.choose(el),
                Stage::Result => self.back(),
                _ => {}
            },
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                self.stale = true;
                if let Some(l) = &mut self.live {
                    l.config.width = s.width;
                    l.config.height = s.height;
                    if let Some(g) = &l.gpu {
                        l.surface.configure(&g.device, &l.config);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.frame(el) {
                    self.error = Some(e);
                    el.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = e {
            if matches!(self.stage, Stage::Free { .. }) {
                self.look.0 += delta.0 as f32;
                self.look.1 += delta.1 as f32;
            }
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(l) = &self.live {
            l.window.request_redraw();
        }
    }
}

fn run() -> Result<(), String> {
    let o = options()?;
    if !o.shots.is_empty() {
        return shots(&o);
    }
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    el.set_control_flow(ControlFlow::Poll);
    let pack = pack::Pack::load()?;
    let scene = Scene::new(&pack)?;
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    system.refresh_cpu_all();
    let now = Instant::now();
    let mut app = App {
        menu: Menu::new(&o),
        o,
        scene,
        pack,
        pen: Pen::new(),
        live: None,
        error: None,
        stage: Stage::Menu,
        begin: now,
        last: now,
        recent: vec![],
        hud_from: now,
        hud_frames: 0,
        stale: true,
        keys: Default::default(),
        mouse: (-1.0, -1.0),
        look: (0.0, 0.0),
        system,
        history: score::folder().map_or_else(Vec::new, |d| score::load(&d)),
        note: None,
    };
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    let note = std::env::temp_dir().join("astral-city-error.txt");
    let _ = std::fs::remove_file(&note);
    if let Err(e) = run() {
        eprintln!("{e}");
        // The app that starts the test reads this file, because a window program has no text output.
        let _ = std::fs::write(note, &e);
        #[cfg(windows)]
        message_box(&e);
        std::process::exit(1);
    }
}

/// Without this the program would just disappear when something is wrong.
#[cfg(windows)]
fn message_box(text: &str) {
    if std::env::args().any(|a| matches!(a.as_str(), "--run" | "--shot")) {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(window: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // SAFETY: both texts end with a zero and live until the call returns.
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Astral City").as_ptr(), 0x10) };
}
