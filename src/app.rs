//! Window, input and the frame loop.
use crate::audio;
use crate::game::*;
use crate::gfx::{self, Gpu, scene};
use crate::sim::*;
use crate::ui;
use crate::util::sstep;
use glam::{Vec2, vec2};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

struct Live {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    egui: egui_winit::State,
}

struct App {
    game: Game,
    live: Option<Live>,
    keys: HashSet<KeyCode>,
    mouse: Vec2,
    left: Option<(Vec2, bool)>, // where the button went down, and whether it became a drag
    right: Option<(Vec2, bool)>,
    last: Instant,
    mix: Arc<Mutex<audio::Mix>>,
    windowed: bool,
    snap: bool,
    frames: (u32, Instant),
    show_fps: bool,
    test: Option<f32>,
    pace: Pace,
    /// The settings as last written, or nothing if they should be left alone.
    kept: Option<String>,
}

pub fn settings_path() -> std::path::PathBuf {
    save_path().with_file_name("settings.txt")
}

/// Watches how smoothly the game runs and lowers the scenery's resolution when the graphics chip falls behind.
struct Pace {
    cut: f32, // how far below the chosen sharpness
    time: f32,
    busy: f32,
    n: u32,
    smooth: f32,   // seconds without trouble
    patience: f32, // how many of those before trying a sharper picture again
    raised: bool,
}
impl Pace {
    const NEW: Pace = Pace { cut: 0.0, time: 0.0, busy: 0.0, n: 0, smooth: 0.0, patience: 30.0, raised: false };
    /// One frame took `dt`, of which `busy` was spent on everything but waiting for the graphics chip. `ideal` is the
    /// time between two pictures on this screen. Returns the sharpness to use.
    fn frame(&mut self, dt: f32, busy: f32, ideal: f32, sharp: f32) -> f32 {
        // Long gaps come from loading, saving or a hidden window.
        if dt < 0.15 {
            self.time += dt;
            self.busy += busy;
            self.n += 1;
        }
        if self.time > 1.5 {
            let (mean, own) = (self.time / self.n as f32, self.busy / self.n as f32);
            let ideal = ideal.max(1.0 / 60.0);
            if mean > ideal * 1.25 && own < mean * 0.6 && sharp - self.cut > 0.45 {
                self.cut += if mean > ideal * 1.8 { 0.15 } else { 0.05 };
                if self.raised {
                    self.patience = (self.patience * 2.0).min(600.0);
                }
                self.smooth = 0.0;
                self.raised = false;
            } else if mean < ideal * 1.08 {
                self.smooth += self.time;
                if self.smooth > self.patience && self.cut > 0.0 {
                    self.cut = (self.cut - 0.05).max(0.0);
                    self.smooth = 0.0;
                    self.raised = true;
                }
            }
            (self.time, self.busy, self.n) = (0.0, 0.0, 0);
        }
        (sharp - self.cut).max(sharp.min(0.4))
    }
}

pub fn run(game: Game, windowed: bool, test: Option<f32>) {
    let el = EventLoop::new().expect("could not reach the desktop");
    el.set_control_flow(ControlFlow::Poll);
    let show_fps = std::env::args().any(|a| a == "--fps");
    let kept = (test.is_none() && !std::env::args().any(|a| a == "--mute")).then(|| game.settings());
    let mut app = App {
        game,
        live: None,
        keys: HashSet::new(),
        mouse: Vec2::ZERO,
        left: None,
        right: None,
        last: Instant::now(),
        mix: audio::start(),
        windowed,
        snap: false,
        frames: (0, Instant::now()),
        show_fps,
        test,
        pace: Pace::NEW,
        kept,
    };
    el.run_app(&mut app).expect("window loop");
    app.mix.lock().unwrap().stop = true;
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_some() {
            return;
        }
        let full = (!self.windowed).then_some(Fullscreen::Borderless(None));
        let at = Window::default_attributes().with_title("Warlords").with_inner_size(winit::dpi::LogicalSize::new(1800, 900)).with_fullscreen(full);
        #[cfg(windows)]
        let at = at.with_window_icon(<winit::window::Icon as winit::platform::windows::IconExtWindows>::from_resource(1, None).ok());
        let window = Arc::new(el.create_window(at).expect("window"));
        let inst = gfx::wgpu_instance();
        let surface = inst.create_surface(window.clone()).expect("surface");
        let (gpu, adapter) = Gpu::new(&inst, Some(&surface));
        let caps = surface.get_capabilities(&adapter);
        assert!(caps.formats.contains(&gfx::OUT), "the screen does not support {:?}; it offers {:?}", gfx::OUT, caps.formats);
        let sz = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: gfx::OUT,
            width: sz.width.max(1),
            height: sz.height.max(1),
            present_mode: if std::env::args().any(|a| a == "--no-vsync") { wgpu::PresentMode::AutoNoVsync } else { wgpu::PresentMode::AutoVsync },
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        surface.configure(&gpu.device, &config);
        let ctx = egui::Context::default();
        ui::setup(&ctx);
        let egui = egui_winit::State::new(ctx, egui::ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, Some(8192));
        self.live = Some(Live { window, surface, config, gpu, egui });
        self.last = Instant::now();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, ev: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        let taken = l.egui.on_window_event(&l.window, &ev).consumed;
        let g = &mut self.game;
        match ev {
            WindowEvent::CloseRequested => {
                if g.mode != Mode::Title {
                    g.save(true);
                }
                el.exit();
            }
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                l.config.width = s.width;
                l.config.height = s.height;
                l.surface.configure(&l.gpu.device, &l.config);
            }
            WindowEvent::Focused(false) => {
                self.keys.clear();
                self.left = None;
                self.right = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let p = vec2(position.x as f32, position.y as f32);
                let d = p - self.mouse;
                self.mouse = p;
                if g.mode != Mode::Play {
                    return;
                }
                if let Some((from, drag)) = &mut self.left {
                    *drag |= (p - *from).length() > 7.0;
                    if *drag {
                        let k = g.cam.dist * 0.5 / g.size.y;
                        g.pan(vec2(-d.x, d.y / g.cam.pitch().sin().max(0.35)) * k);
                        g.cam.at = g.cam.at.lerp(g.goal.at, 0.6);
                    }
                }
                if let Some((from, drag)) = &mut self.right {
                    *drag |= (p - *from).length() > 7.0;
                    if *drag {
                        g.goal.yaw -= d.x * 0.0028;
                        g.goal.tilt += d.y * 0.0022;
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let slot = match button {
                    MouseButton::Left => &mut self.left,
                    MouseButton::Right | MouseButton::Middle => &mut self.right,
                    _ => return,
                };
                if state == ElementState::Pressed {
                    if !taken && g.mode == Mode::Play {
                        *slot = Some((self.mouse, false));
                    }
                } else if let Some((_, false)) = slot.take() {
                    if button == MouseButton::Left {
                        g.ask = None;
                        g.sel = g.pick(self.mouse);
                        g.follow = false;
                        if let Sel::Host(h) = g.sel {
                            g.active = Some(h);
                        }
                    } else if button == MouseButton::Right {
                        g.right_click(self.mouse);
                    }
                }
            }
            // On a Mac's trackpad two fingers move the land, or turn and tilt it with Shift or Option held.
            WindowEvent::MouseWheel { delta: MouseScrollDelta::PixelDelta(p), .. } if MAC && !taken && g.mode == Mode::Play => {
                let d = vec2(p.x as f32, p.y as f32);
                if [KeyCode::ShiftLeft, KeyCode::ShiftRight, KeyCode::AltLeft, KeyCode::AltRight].iter().any(|k| self.keys.contains(k)) {
                    g.goal.yaw -= d.x * 0.0020;
                    g.goal.tilt += d.y * 0.0016;
                } else if d != Vec2::ZERO {
                    let k = g.cam.dist * 0.5 / g.size.y;
                    g.pan(vec2(-d.x, d.y / g.cam.pitch().sin().max(0.35)) * k);
                }
            }
            WindowEvent::PinchGesture { delta, .. } if !taken && delta.is_finite() && g.mode == Mode::Play => zoom(g, self.mouse, delta as f32 * 7.0),
            WindowEvent::RotationGesture { delta, .. } if !taken && delta.is_finite() && g.mode == Mode::Play => g.goal.yaw += delta.to_radians(),
            WindowEvent::MouseWheel { delta, .. } if !taken && g.mode == Mode::Play => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                zoom(g, self.mouse, y);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(k) = event.physical_key else { return };
                if event.state == ElementState::Released {
                    self.keys.remove(&k);
                    return;
                }
                // F5, F11 and F12 are awkward on a Mac, so Command does the same with S, F and P.
                let command = MAC && (self.keys.contains(&KeyCode::SuperLeft) || self.keys.contains(&KeyCode::SuperRight));
                let k = match k {
                    KeyCode::KeyS if command => KeyCode::F5,
                    KeyCode::KeyF if command => KeyCode::F11,
                    KeyCode::KeyP if command => KeyCode::F12,
                    KeyCode::SuperLeft | KeyCode::SuperRight => k,
                    _ if command => return,
                    _ => k,
                };
                if taken || event.repeat {
                    return;
                }
                self.keys.insert(k);
                if k == KeyCode::F11 {
                    let f = l.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                    l.window.set_fullscreen(f);
                }
                if k == KeyCode::F12 {
                    self.snap = true;
                }
                if g.mode == Mode::Title {
                    return;
                }
                match k {
                    KeyCode::Escape => {
                        if g.ask.is_some() {
                            g.ask = None;
                        } else if g.help {
                            g.help = false;
                            g.paused = false;
                        } else if g.mode == Mode::Menu {
                            g.mode = Mode::Play;
                        } else if g.sel != Sel::None {
                            g.sel = Sel::None;
                            g.follow = false;
                        } else {
                            g.mode = Mode::Menu;
                        }
                    }
                    KeyCode::Space => g.paused = !g.paused,
                    KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 => {
                        g.speed = match k { KeyCode::Digit1 => 1.0, KeyCode::Digit2 => 3.0, _ => 8.0 };
                        g.paused = false;
                    }
                    KeyCode::KeyN => g.meet_someone(),
                    KeyCode::KeyT => g.sel = if g.sel == Sel::Trade { Sel::None } else { Sel::Trade },
                    KeyCode::KeyR => g.sel = if g.sel == Sel::Retinue { Sel::None } else { Sel::Retinue },
                    KeyCode::KeyV => g.sel = if g.sel == Sel::Wildlife { Sel::None } else { Sel::Wildlife },
                    KeyCode::KeyF => g.follow = !g.follow,
                    KeyCode::KeyB => g.borders = !g.borders,
                    KeyCode::KeyC => g.news = !g.news,
                    KeyCode::Tab => g.next_captain(),
                    KeyCode::KeyH => {
                        if let Some(v) = g.sim.villages.iter().find(|v| v.realm == PLAYER) {
                            let c = v.c;
                            g.look_at(c, 90.0);
                        }
                    }
                    KeyCode::F5 => g.save(true),
                    KeyCode::Equal | KeyCode::NumpadAdd => g.scale = (g.scale + 0.1).min(2.5),
                    KeyCode::Minus | KeyCode::NumpadSubtract => g.scale = (g.scale - 0.1).max(0.6),
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.frame(el),
            _ => {}
        }
    }

    /// Let go of the window while the connection to the desktop is still open.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Command-Q on a Mac comes straight here, without asking the window first.
        if MAC && self.test.is_none() && self.game.mode != Mode::Title && self.game.since_save > 0.0 {
            self.game.save(true);
        }
        self.keep_settings();
        self.live = None;
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(l) = &self.live {
            l.window.request_redraw();
        }
    }
}

impl App {
    fn keep_settings(&mut self) {
        let now = self.game.settings();
        if self.kept.as_ref().is_some_and(|k| *k != now) {
            let p = settings_path();
            if let Err(e) = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, &now)) {
                eprintln!("could not keep the settings: {e}");
            }
            self.kept = Some(now);
        }
    }
    fn frame(&mut self, el: &ActiveEventLoop) {
        let dt = self.last.elapsed().as_secs_f32().min(0.25);
        self.last = Instant::now();
        if self.game.mode == Mode::Title || self.game.mode == Mode::Play {
            self.keep_settings();
        }
        let g = &mut self.game;
        let l = self.live.as_mut().unwrap();
        g.size = vec2(l.config.width as f32, l.config.height as f32);
        if g.mode == Mode::Play {
            let k = |a: KeyCode, b: KeyCode| (self.keys.contains(&a) || self.keys.contains(&b)) as u8 as f32;
            use KeyCode::*;
            let mv = vec2(k(KeyD, ArrowRight) - k(KeyA, ArrowLeft), k(KeyW, ArrowUp) - k(KeyS, ArrowDown));
            if mv != Vec2::ZERO {
                g.pan(mv.normalize() * dt * (g.goal.dist * 0.75 + 5.0));
            }
            g.goal.yaw += (k(KeyE, KeyE) - k(KeyQ, KeyQ)) * dt * 1.4;
        }
        g.update(dt);
        prepare(g, &mut l.gpu, dt);
        let ctx = l.egui.egui_ctx().clone();
        if (ctx.zoom_factor() - g.scale).abs() > 0.001 {
            ctx.set_zoom_factor(g.scale);
        }
        let input = l.egui.take_egui_input(&l.window);
        let out = ctx.run(input, |ctx| ui::draw(ctx, g));
        l.egui.handle_platform_output(&l.window, out.platform_output);
        let ppp = out.pixels_per_point;
        let jobs = ctx.tessellate(out.shapes, ppp);
        // Swapping in a new land may have happened inside the interface.
        prepare(g, &mut l.gpu, 0.0);
        let size = (l.config.width, l.config.height);
        (l.gpu.sharp, l.gpu.light) = (if g.ease { g.sharp_now } else { g.sharp }, g.light);
        let sc = picture(g, l.gpu.inner(size), dt);
        hear(g, &self.mix);
        if self.snap {
            self.snap = false;
            let dir = save_path().with_file_name("pictures");
            let name = dir.join(format!("land-{}.png", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())));
            match std::fs::create_dir_all(&dir) {
                Ok(()) => {
                    l.gpu.save_png(&sc, size, None, &name.to_string_lossy());
                    g.say(format!("Picture saved in {}", dir.display()));
                }
                Err(e) => g.say(format!("Could not save the picture: {e}")),
            }
        }
        let busy = self.last.elapsed().as_secs_f32();
        let ideal = l.window.current_monitor().and_then(|m| m.refresh_rate_millihertz()).map_or(1.0 / 60.0, |r| 1000.0 / r.max(1000) as f32);
        g.sharp_now = self.pace.frame(dt, busy, ideal, g.sharp);
        if !g.ease {
            (self.pace, g.sharp_now) = (Pace::NEW, g.sharp);
        }
        match l.surface.get_current_texture() {
            Ok(t) => {
                l.gpu.draw(&sc, &t.texture.create_view(&Default::default()), size, Some((jobs, out.textures_delta, ppp)));
                t.present();
            }
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => l.surface.configure(&l.gpu.device, &l.config),
            Err(_) => {}
        }
        self.frames.0 += 1;
        if self.show_fps && self.frames.1.elapsed().as_secs_f32() > 2.0 {
            let i = l.gpu.inner(size);
            println!("{}x{}, scenery {}x{}: {:.0} frames per second", size.0, size.1, i.0, i.1, self.frames.0 as f32 / self.frames.1.elapsed().as_secs_f32());
            self.frames = (0, Instant::now());
        }
        if let Some(t) = &mut self.test {
            *t -= dt;
            if *t < 0.0 {
                el.exit();
            }
        }
        if g.quit {
            el.exit();
        }
    }
}

fn zoom(g: &mut Game, mouse: Vec2, y: f32) {
    let was = g.goal.dist;
    g.goal.dist = (was * 0.86f32.powf(y)).clamp(5.0, 900.0);
    // Zoom towards the pointer.
    if y > 0.0 && !g.follow {
        if let Some(p) = g.ground_at(mouse) {
            g.goal.at = g.goal.at.lerp(p, 1.0 - g.goal.dist / was);
        }
    }
}

/// Keep the graphics card's copy of the ground up to date.
pub fn prepare(g: &mut Game, gpu: &mut Gpu, dt: f32) {
    g.splat_age += dt;
    if g.fresh_land {
        g.fresh_land = false;
        gpu.load_land(&g.sim);
        g.sim.buildings_dirty = false;
    } else if g.sim.buildings_dirty {
        g.sim.buildings_dirty = false;
        gpu.load_height(&g.sim);
        gpu.load_splat(&g.sim);
        g.splat_age = 0.0;
    } else if g.splat_age > 4.0 {
        g.splat_age = 0.0;
        gpu.load_splat(&g.sim);
    }
    g.sim.world.dirty_trees.clear();
}

pub fn picture(g: &mut Game, size: (u32, u32), dt: f32) -> gfx::Scene {
    let run = if g.paused || g.mode == Mode::Menu { 0.0 } else { g.speed };
    let x = scene::Extra { borders: if g.borders && g.mode != Mode::Title { sstep(150.0, 380.0, g.cam.dist) } else { 0.0 }, alpha: (g.acc / DT).clamp(0.0, 1.0), reach: if g.light { 1.0 } else { 3.0 } };
    let cam = g.cam.clone();
    scene::build(&g.sim, &mut g.decor, &cam, size, dt * run, &x)
}

/// Decide what the place under the camera sounds like.
fn hear(g: &mut Game, mix: &Mutex<audio::Mix>) {
    let s = &g.sim;
    let h = s.hour();
    let day = sstep(4.5, 6.5, h) * (1.0 - sstep(19.5, 21.5, h));
    let near = 1.0 - sstep(60.0, 420.0, g.cam.dist);
    let winter = s.season() == Season::Winter;
    let warm = matches!(s.season(), Season::Spring | Season::Summer) as u8 as f32;
    let wet = (0..8).filter(|k| s.world.h(g.cam.at + Vec2::from_angle(*k as f32 * 0.785) * (18.0 + g.cam.dist * 0.3)) < 0.0).count() as f32 / 8.0;
    let fire = s.villages.iter().map(|v| (v.c - g.cam.at).length()).fold(999.0, f32::min);
    let lit = (17.5..22.5).contains(&h) && s.wet < 0.75;
    let mut bell = false;
    // Ring for weddings and changes of allegiance that concern the player.
    let n = s.events.len();
    if n != g.seen || n == 400 {
        if let Some(e) = s.events.back() {
            let fresh = s.day - e.day < 0.002;
            bell = fresh && e.realm == PLAYER && matches!(e.what, What::Rule | What::Love);
        }
        g.seen = n;
    }
    let feast = s.villages.iter().any(|v| (v.c - g.cam.at).length() < 40.0 && v.feast.is_some_and(|f| f.0 == s.day as u32 && !matches!(f.1, FeastKind::Yule)));
    let k = if g.sound { 1.0 } else { 0.0 };
    // How near the closest one of a kind is, 0 to 1. Calls carry further in the open.
    let call = |sp: Sp, r: f32| s.wild.animals.iter().filter(|a| a.sp == sp && a.act != Act::Den).map(|a| 1.0 - (a.pos - g.cam.at).length() / r).fold(0.0f32, f32::max) * near * k;
    let calls = [call(Sp::Wolf, 330.0) * (1.0 - day), 0.6 * (1.0 - day) * near * k * (1.0 - s.wet) * (1.0 - wet), call(Sp::Gull, 90.0) * day, call(Sp::Crow, 80.0) * day, call(Sp::Duck, 45.0) * day];
    let mut m = mix.lock().unwrap();
    m.wind = k * (0.35 + 0.5 * s.cloud + 0.3 * (1.0 - near));
    m.rain = k * if s.sky == Sky::Snow { 0.0 } else { s.wet };
    m.birds = k * day * near * (0.25 + 0.75 * warm) * (1.0 - s.wet) * if winter { 0.3 } else { 1.0 };
    m.crickets = k * (1.0 - day) * near * warm * (1.0 - s.wet);
    m.sea = k * wet;
    m.fire = k * if lit { (1.0 - sstep(8.0, 40.0, fire)) * near } else { 0.0 };
    m.effects = k;
    m.music = if g.music { if feast && lit { 0.75 } else { 0.5 } } else { 0.0 };
    m.calls = calls;
    m.winter = winter;
    if bell {
        m.bell = m.bell.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run for a while on an imaginary graphics chip that needs `gpu` seconds for a full picture.
    fn run(p: &mut Pace, seconds: f32, gpu: f32, own: f32) -> (f32, u32) {
        let (mut t, mut sharp, mut changes) = (0.0, (1.0 - p.cut).max(0.4), 0);
        while t < seconds {
            // With vsync a late picture waits for the next turn, now and then.
            let need = (gpu * sharp * sharp).max(own);
            let dt = need.max(1.0 / 60.0);
            let new = p.frame(dt, own, 1.0 / 60.0, 1.0);
            changes += (new != sharp) as u32;
            sharp = new;
            t += dt;
        }
        (sharp, changes)
    }

    #[test]
    fn a_slow_chip_gets_a_softer_picture_and_a_fast_one_does_not() {
        assert_eq!(run(&mut Pace::NEW, 60.0, 0.010, 0.004), (1.0, 0));
        let mut p = Pace::NEW;
        let (s, _) = run(&mut p, 30.0, 0.040, 0.004);
        assert!(s < 0.75 && s > 0.5, "{s}");
        // It does not keep hunting up and down.
        assert!(run(&mut p, 600.0, 0.040, 0.004).1 < 40);
        // When the chip has cooled it gets sharp again.
        assert_eq!(run(&mut p, 6000.0, 0.012, 0.004).0, 1.0);
        // When the processor is what is slow, a softer picture would not help.
        assert_eq!(run(&mut Pace::NEW, 60.0, 0.010, 0.040), (1.0, 0));
        // However slow, there is a floor.
        assert!(run(&mut Pace::NEW, 120.0, 0.140, 0.004).0 >= 0.4);
    }
}
