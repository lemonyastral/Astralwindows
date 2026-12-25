//! Astral City: a game benchmark that looks and loads like a modern game.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gpu;
mod mesh;
mod pack;
mod scene;
mod stats;
mod text;

use gpu::{Gpu, Setup};
use scene::{Scene, SECONDS};
use serde::Serialize;
use std::sync::Arc;
use std::time::Instant;
use text::{Pen, Picture};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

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
}

fn options() -> Result<Options, String> {
    let mut o = Options { shots: vec![], out: "shot".into(), warm: 24, res: None, material: 2048, rays: 1, ray_tracing: true, backends: None, passes: 3, json: None, windowed: false, seconds: SECONDS };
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
    let tris: usize = scene.at(5.0).things.iter().map(|t| scene.meshes[t.mesh].i.len() / 3).sum();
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
        // Run up to the moment like the real test does, so the picture is what the test shows.
        for i in (0..=o.warm).rev() {
            gpu.render(&scene, (t - i as f32 / 60.0).max(0.0), &view, res);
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

#[derive(Serialize)]
struct Report {
    version: &'static str,
    graphics_card: String,
    driver: String,
    api: String,
    ray_tracing: bool,
    width: u32,
    height: u32,
    materials: u32,
    rays: u32,
    average: f64,
    low1: f64,
    low01: f64,
    passes: Vec<stats::Pass>,
}

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
}

struct App {
    o: Options,
    scene: Scene,
    pack: pack::Pack,
    pen: Pen,
    live: Option<Live>,
    error: Option<String>,
    /// When this run started. Negative time is the warm-up, which is not measured.
    begin: Instant,
    last: Instant,
    ms: Vec<f64>,
    passes: Vec<stats::Pass>,
    hud_from: Instant,
    hud_frames: u32,
    done: bool,
}

const WARM_UP: f32 = 2.0;

impl App {
    fn start(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let mut attr = Window::default_attributes().with_title("Astral City");
        attr = if self.o.windowed { attr.with_inner_size(winit::dpi::PhysicalSize::new(1600, 900)) } else { attr.with_fullscreen(Some(Fullscreen::Borderless(None))) };
        let window = Arc::new(el.create_window(attr).map_err(|e| e.to_string())?);
        window.set_cursor_visible(self.o.windowed);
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
        let res = self.o.res.unwrap_or((config.width, config.height));
        let gpu = pollster::block_on(Gpu::new(&adapter, &self.scene, &self.pack, &Setup { res, material: self.o.material, rays: self.o.rays, ray_tracing: self.o.ray_tracing, format }))?;
        surface.configure(&gpu.device, &config);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        self.live = Some(Live { window, surface, config, gpu });
        self.begin = Instant::now();
        self.last = self.begin;
        self.hud_from = self.begin;
        Ok(())
    }

    fn report(&self) -> Option<Report> {
        let g = &self.live.as_ref()?.gpu;
        if self.passes.is_empty() {
            return None;
        }
        let mid = |f: fn(&stats::Pass) -> f64| stats::median(self.passes.iter().map(f).collect());
        Some(Report {
            version: env!("CARGO_PKG_VERSION"),
            graphics_card: g.info.name.clone(),
            driver: g.info.driver_info.clone(),
            api: g.info.backend.to_string(),
            ray_tracing: g.ray_tracing,
            width: g.res.0,
            height: g.res.1,
            materials: self.o.material,
            rays: self.o.rays,
            average: mid(|p| p.average),
            low1: mid(|p| p.low1),
            low01: mid(|p| p.low01),
            passes: self.passes.clone(),
        })
    }

    fn save(&mut self) -> Result<(), String> {
        let Some(r) = self.report() else { return Ok(()) };
        let mut p = Picture::new(900, 420);
        self.pen.write(&mut p, "Astral City", 40.0, 72.0, 38.0, true);
        for (i, (name, v)) in [("Average", r.average), ("1% low", r.low1), ("0.1% low", r.low01)].into_iter().enumerate() {
            let x = 40.0 + i as f32 * 285.0;
            self.pen.write(&mut p, &format!("{v:.1}"), x, 190.0, 78.0, true);
            self.pen.write(&mut p, &format!("{name}, FPS"), x, 232.0, 22.0, false);
        }
        let rt = if r.ray_tracing { "ray tracing on" } else { "ray tracing off" };
        self.pen.write(&mut p, &format!("{} x {}, {rt}, {}", r.width, r.height, r.api), 40.0, 310.0, 22.0, false);
        self.pen.write(&mut p, &r.graphics_card, 40.0, 342.0, 22.0, false);
        self.pen.write(&mut p, "Press Esc to close", 40.0, 388.0, 20.0, false);
        if let Some(l) = &mut self.live {
            l.gpu.set_hud(&p);
            l.gpu.hud_at = Some((((l.config.width as f32 - 900.0) * 0.5).max(0.0), ((l.config.height as f32 - 420.0) * 0.5).max(0.0)));
        }
        if let Some(path) = &self.o.json {
            std::fs::write(path, serde_json::to_string_pretty(&r).map_err(|e| e.to_string())?).map_err(|e| format!("The result could not be saved: {e}"))?;
        }
        Ok(())
    }

    fn frame(&mut self) -> Result<(), String> {
        let now = Instant::now();
        let mut t = now.duration_since(self.begin).as_secs_f32() - WARM_UP;
        if !self.done && t > 0.0 {
            self.ms.push(now.duration_since(self.last).as_secs_f64() * 1000.0);
        }
        self.last = now;
        if !self.done && t >= self.o.seconds {
            self.passes.extend(stats::pass(&self.ms));
            self.ms.clear();
            self.begin = now;
            t = -WARM_UP;
            if let Some(l) = &mut self.live {
                l.gpu.cut();
            }
            if self.passes.len() >= self.o.passes {
                self.done = true;
                self.save()?;
            }
        }
        let Some(l) = &mut self.live else { return Ok(()) };
        self.hud_frames += 1;
        let el = now.duration_since(self.hud_from).as_secs_f32();
        if !self.done && el > 0.5 {
            let mut p = Picture::new(330, 74);
            self.pen.write(&mut p, &format!("{:.0} FPS", self.hud_frames as f32 / el), 18.0, 36.0, 28.0, true);
            let run = format!("Run {} of {}", (self.passes.len() + 1).min(self.o.passes), self.o.passes);
            self.pen.write(&mut p, &run, 18.0, 61.0, 17.0, false);
            l.gpu.set_hud(&p);
            l.gpu.hud_at = Some((24.0, 24.0));
            self.hud_from = now;
            self.hud_frames = 0;
        }
        use wgpu::CurrentSurfaceTexture as C;
        let frame = match l.surface.get_current_texture() {
            C::Success(f) | C::Suboptimal(f) => f,
            C::Outdated | C::Lost => {
                l.surface.configure(&l.gpu.device, &l.config);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let view = frame.texture.create_view(&Default::default());
        let show = if self.done { SECONDS } else { t.max(0.0) };
        l.gpu.render(&self.scene, show, &view, (l.config.width, l.config.height));
        l.gpu.queue.present(frame);
        Ok(())
    }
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
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && event.logical_key == Key::Named(NamedKey::Escape) => el.exit(),
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                if let Some(l) = &mut self.live {
                    l.config.width = s.width;
                    l.config.height = s.height;
                    l.surface.configure(&l.gpu.device, &l.config);
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.frame() {
                    self.error = Some(e);
                    el.exit();
                }
            }
            _ => {}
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
    let now = Instant::now();
    let mut app = App { o, scene, pack, pen: Pen::new(), live: None, error: None, begin: now, last: now, ms: Vec::with_capacity(1 << 16), passes: vec![], hud_from: now, hud_frames: 0, done: false };
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    app.error.map_or(Ok(()), Err)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        // The app that starts the test reads this file, because a window program has no text output.
        let _ = std::fs::write(std::env::temp_dir().join("astral-city-error.txt"), &e);
        std::process::exit(1);
    }
}
