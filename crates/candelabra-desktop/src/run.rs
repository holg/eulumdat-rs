//! The app's start: the window, the event loop, the Bevy tools' windows
//! (moved here from `main.rs`, so a build with more in it — the local
//! binary with gldf.icu's 3D viewer — starts the same app).

use std::sync::Arc;

use crate::app::DesktopApp;
use crate::paint::{Gpu, OffScreen, Painter};
use eulumdat_app::ui::{Env, LinkPairs};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

struct Options {
    screen: Option<String>,
    link: LinkPairs,
    shot: Option<String>,
    size: (f32, f32),
    dark: Option<bool>,
    /// The language asked for (else the one kept, else English).
    lang: Option<String>,
    wire: bool,
    save_dir: Option<std::path::PathBuf>,
    /// Press these nodes' buttons before the picture (`--press report`).
    press: Vec<String>,
    /// Files for the app (the luminaire to work on, sensors).
    files: Vec<std::path::PathBuf>,
    /// A file for the screen, as its file dialog would give it.
    open: Option<std::path::PathBuf>,
    /// Folders with the app's own files (the text recognition's).
    assets: Vec<std::path::PathBuf>,
    /// Events for the screen as the protocol writes them, in order, after
    /// the file (`--send '{"node":"view","e":"change","value":"polar"}'`).
    send: Vec<String>,
    /// How long a picture waits for what is made beside the UI (s).
    wait: f64,
    /// Close the window after this long (s) and say what was drawn.
    seconds: Option<f64>,
    /// A picture of the whole window (the top panel and the tools too).
    whole: bool,
    /// Keep the projects in this folder (scripted runs; else the app's own).
    projects: Option<std::path::PathBuf>,
}

impl Options {
    fn parse() -> Self {
        let mut o = Self {
            screen: None,
            link: Vec::new(),
            shot: None,
            size: (1100.0, 800.0),
            dark: None,
            lang: None,
            wire: false,
            save_dir: None,
            press: Vec::new(),
            files: Vec::new(),
            open: None,
            assets: Vec::new(),
            send: Vec::new(),
            wait: 0.0,
            seconds: None,
            whole: false,
            projects: None,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--screen" => o.screen = args.next(),
                "--link" => {
                    o.link = args
                        .next()
                        .unwrap_or_default()
                        .trim_start_matches(['#', '?'])
                        .split('&')
                        .filter_map(|kv| kv.split_once('='))
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect();
                }
                "--shot" => o.shot = args.next(),
                "--size" => {
                    if let Some((w, h)) = args.next().as_deref().and_then(|s| s.split_once('x')) {
                        if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                            o.size = (w, h);
                        }
                    }
                }
                "--dark" => o.dark = Some(true),
                "--light" => o.dark = Some(false),
                "--lang" => o.lang = args.next(),
                "--whole" => o.whole = true,
                "--projects" => o.projects = args.next().map(Into::into),
                "--wire" => o.wire = true,
                "--save-dir" => o.save_dir = args.next().map(Into::into),
                "--press" => o.press.extend(args.next()),
                "--open" => o.open = args.next().map(Into::into),
                "--assets" => o.assets.extend(args.next().map(std::path::PathBuf::from)),
                "--send" => o.send.extend(args.next()),
                "--wait" => o.wait = args.next().and_then(|s| s.parse().ok()).unwrap_or(0.0),
                "--seconds" => o.seconds = args.next().and_then(|s| s.parse().ok()),
                // a file for the app: the luminaire to work on, a sensor
                file if !file.starts_with("--") => o.files.push(file.into()),
                other => eprintln!("unknown argument {other}"),
            }
        }
        o
    }

    fn env(&self) -> Env {
        let mut env = Env::new(self.lang.as_deref().unwrap_or("en"));
        env.dark = self.dark.unwrap_or(false);
        // the local date, for "tonight" and the reports
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        env.today = date_of(secs.div_euclid(86_400));
        // the Light scene and the globe are this shell's own (on the app's
        // GPU); the globe picks the places tools ask for
        let env = env.with_caps(&[
            eulumdat_app::screens::interior::CAP_LIGHT_SCENE,
            eulumdat_app::screens::globe::CAP_GLOBE,
            eulumdat_app::screens::light_scene::CAP_PLACE_PICKER,
            eulumdat_app::screens::skyglow::CAP_SKYGLOW,
            eulumdat_app::screens::tm25::CAP_TM25,
            eulumdat_app::screens::scene3d::CAP_SCENE3D,
            // (not CAP_GREENHOUSE yet: the greenhouse demo draws nothing
            // natively, also as its own binary; the web's bundle draws)
        ]);
        // what a build with more in it adds (gldf.icu's 3D viewer)
        if crate::hooks::bevy().is_some() {
            return env.with_caps(&[eulumdat_app::screens::catalog::CAP_GLDF_3D]);
        }
        env
    }
}

/// Days since 1970-01-01 as `YYYY-MM-DD` (UTC).
fn date_of(days: i64) -> String {
    // civil-from-days (H. Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The window, its surface and what draws into it.
struct Running {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    painter: Painter,
    ctx: egui::Context,
    input: egui_winit::State,
    /// When egui wants its next frame.
    next_frame: Option<std::time::Instant>,
    started: std::time::Instant,
    frames: u64,
}

struct Shell {
    options: Options,
    app: DesktopApp,
    running: Option<Running>,
    /// A Bevy tool's window (the Skyglow demo): its own surface, driven by
    /// this loop.
    bevy: Option<BevyWindow>,
}

/// A Bevy app of eulumdat-bevy in a window of this loop.
struct BevyWindow {
    window: Arc<Window>,
    hosted: eulumdat_bevy::host::HostedApp,
    /// What it runs (another wish opens another app).
    wanted: crate::skyglow::Wanted,
    /// The pointer's last place (logical points), for the drag's motion.
    pointer: Option<(f64, f64)>,
    /// Frames since the app last looked at the tool's state.
    frames_since_follow: u32,
}

impl BevyWindow {
    fn open(event_loop: &ActiveEventLoop, wanted: crate::skyglow::Wanted) -> Result<Self, String> {
        let attributes = Window::default_attributes()
            .with_title(wanted.title().to_string())
            .with_inner_size(winit::dpi::LogicalSize::new(1280.0, 760.0));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let size = window.inner_size();
        use crate::skyglow::Wanted;
        let options = eulumdat_bevy::host::HostOptions {
            assets: match &wanted {
                Wanted::Skyglow { assets, .. } => assets.clone(),
                Wanted::Tm25 { .. }
                | Wanted::Scene3d { .. }
                | Wanted::Greenhouse { .. }
                | Wanted::Gldf { .. } => None,
            },
            ..Default::default()
        };
        let tool = wanted.clone();
        let hosted = eulumdat_bevy::host::HostedApp::for_window(
            window.clone(),
            (size.width, size.height, window.scale_factor() as f32),
            &options,
            move |app| match tool {
                // a tool this build has more for (gldf.icu's 3D viewer)
                _ if crate::hooks::bevy().is_some_and(|add| add(&tool, app)) => {}
                Wanted::Skyglow { scene, .. } => {
                    app.add_plugins(eulumdat_bevy::skyglow::SkyglowPlugin {
                        scene: Some(scene),
                        ..Default::default()
                    });
                }
                Wanted::Tm25 { path, .. } => {
                    app.add_plugins(eulumdat_bevy::tm25::Tm25ViewerPlugin)
                        .insert_resource(eulumdat_bevy::tm25::Tm25StartFile(Some(path)));
                }
                // (its luminaire and settings follow from the app: Scene3dTool)
                Wanted::Scene3d { .. } => {
                    app.add_plugins(eulumdat_bevy::viewer::EulumdatViewerPlugin::default());
                }
                Wanted::Greenhouse { .. } => {
                    app.add_plugins(eulumdat_bevy::greenhouse::GreenhousePlugin::default());
                }
                Wanted::Gldf { .. } => {}
            },
        )?;
        window.request_redraw();
        Ok(Self {
            window,
            hosted,
            wanted,
            pointer: None,
            frames_since_follow: 0,
        })
    }

    /// One of its window's events.
    fn event(&mut self, event: &WindowEvent) {
        let scale = self.window.scale_factor();
        match event {
            WindowEvent::Resized(size) => {
                self.hosted.resize(size.width, size.height, scale as f32);
            }
            WindowEvent::RedrawRequested => {
                self.hosted.frame();
                self.frames_since_follow += 1;
                // a check: one frame saved (`CANDELABRA_BEVY_SHOT=out.png`)
                if self.hosted.frames == 240 {
                    if let Some(path) = std::env::var_os("CANDELABRA_BEVY_SHOT") {
                        self.hosted.screenshot(path.to_string_lossy().into_owned());
                    }
                }
                self.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let at = (position.x / scale, position.y / scale);
                if let Some((x, y)) = self.pointer {
                    self.hosted.motion((at.0 - x) as f32, (at.1 - y) as f32);
                }
                self.pointer = Some(at);
                self.hosted.pointer(at.0 as f32, at.1 as f32);
            }
            WindowEvent::CursorLeft { .. } => self.pointer = None,
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    winit::event::MouseButton::Right => 1,
                    winit::event::MouseButton::Middle => 2,
                    _ => 0,
                };
                self.hosted
                    .button(button, *state == winit::event::ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => *y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => (p.y / 20.0) as f32,
                };
                self.hosted.wheel(lines);
            }
            WindowEvent::KeyboardInput { event, .. } if !event.repeat => {
                if let winit::keyboard::PhysicalKey::Code(code) = event.physical_key {
                    // (winit's names are the web's: KeyW, Digit1, Space …)
                    self.hosted.key(
                        &format!("{code:?}"),
                        event.state == winit::event::ElementState::Pressed,
                    );
                }
            }
            _ => {}
        }
    }
}

impl Shell {
    fn start(&mut self, event_loop: &ActiveEventLoop) -> Result<Running, String> {
        let attributes = Window::default_attributes()
            .with_title("Candelabra")
            .with_inner_size(winit::dpi::LogicalSize::new(
                f64::from(self.options.size.0),
                f64::from(self.options.size.1),
            ));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|e| e.to_string())?,
        );
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let gpu = Gpu::new(&instance, Some(&surface))?;
        let size = window.inner_size();
        let caps = surface.get_capabilities(&gpu.adapter);
        // egui blends in gamma space: a format that is not sRGB-aware
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        let ctx = egui::Context::default();
        crate::setup(&ctx);
        match self.options.dark {
            Some(dark) => ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            }),
            // the appearance kept
            None => ctx.set_theme(crate::app::theme_preference(self.app.settings().theme)),
        }
        let input = egui_winit::State::new(
            ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(gpu.device.limits().max_texture_dimension_2d as usize),
        );
        let painter = Painter::new(&gpu.device, format);
        Ok(Running {
            window,
            surface,
            config,
            gpu,
            painter,
            ctx,
            input,
            next_frame: None,
            started: std::time::Instant::now(),
            frames: 0,
        })
    }

    fn frame(&mut self) {
        let Some(r) = &mut self.running else {
            return;
        };
        let texture = match r.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                r.surface.configure(&r.gpu.device, &r.config);
                r.window.request_redraw();
                return;
            }
            _ => return,
        };
        let view = texture.texture.create_view(&Default::default());
        let raw = r.input.take_egui_input(&r.window);
        let app = &mut self.app;
        let mut output = r.ctx.run_ui(raw, |ui| app.ui(ui));
        r.input
            .handle_platform_output(&r.window, std::mem::take(&mut output.platform_output));
        // when egui wants to draw again (an animation, a timer)
        let delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .map(|v| v.repaint_delay);
        r.next_frame = delay.and_then(|d| std::time::Instant::now().checked_add(d));
        r.painter.paint(
            &r.gpu,
            &r.ctx,
            output,
            &view,
            [r.config.width, r.config.height],
        );
        r.gpu.queue.present(texture);
        // the Light scene traces a pass (the next frame shows it)
        self.app.trace(&r.gpu, &mut r.painter);
        r.frames += 1;
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.running.is_some() {
            return;
        }
        match self.start(event_loop) {
            Ok(running) => {
                running.window.request_redraw();
                self.running = Some(running);
            }
            Err(error) => {
                eprintln!("Candelabra cannot start: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // the Bevy tool's window
        if let Some(b) = self.bevy.as_mut().filter(|b| b.window.id() == id) {
            if matches!(event, WindowEvent::CloseRequested) {
                self.bevy = None;
                self.app.bevy_window_closed();
                if let Some(r) = &self.running {
                    r.window.request_redraw();
                }
            } else {
                b.event(&event);
            }
            return;
        }
        let Some(r) = &mut self.running else {
            return;
        };
        let response = r.input.on_window_event(&r.window, &event);
        // (a redraw is no reason for the next one: egui says when it wants it)
        if response.repaint && !matches!(event, WindowEvent::RedrawRequested) {
            r.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                r.config.width = size.width.max(1);
                r.config.height = size.height.max(1);
                r.surface.configure(&r.gpu.device, &r.config);
                r.window.request_redraw();
            }
            WindowEvent::RedrawRequested => self.frame(),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // the tool hears of its window's app a few times a second (the
        // TM-25 viewer's state into its panel, the panel's settings into it)
        if let Some(b) = self.bevy.as_mut().filter(|b| b.frames_since_follow >= 10) {
            b.frames_since_follow = 0;
            if self.app.follow_bevy(&mut b.hosted) {
                if let Some(r) = &self.running {
                    r.window.request_redraw();
                }
            }
        }
        // the Bevy tool's window: opened, changed or closed as the app wants
        let wanted = self.app.bevy_wanted();
        if self.bevy.as_ref().map(|b| &b.wanted) != wanted.as_ref() {
            self.bevy = None;
            if let Some(w) = wanted {
                match BevyWindow::open(event_loop, w) {
                    Ok(b) => self.bevy = Some(b),
                    Err(e) => eprintln!("the demo's window: {e}"),
                }
            }
        }
        let Some(r) = &mut self.running else {
            return;
        };
        // a timed run (a check that the window draws)
        let mut until = None;
        if let Some(seconds) = self.options.seconds {
            let end = r.started + std::time::Duration::from_secs_f64(seconds);
            if end <= std::time::Instant::now() {
                let size = r.window.inner_size();
                println!(
                    "{} frames in {:.1} s, {}x{} px, {} nodes",
                    r.frames,
                    r.started.elapsed().as_secs_f64(),
                    size.width,
                    size.height,
                    self.app.screen().map_or(0, |s| s.node_count())
                );
                if let Some(line) = self.app.tool_report() {
                    println!("{line}");
                }
                event_loop.exit();
                return;
            }
            until = Some(end);
        }
        let wake = |at: std::time::Instant| until.map_or(at, |end: std::time::Instant| end.min(at));
        match r.next_frame {
            Some(at) if at <= std::time::Instant::now() => {
                r.next_frame = None;
                r.window.request_redraw();
            }
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(wake(at))),
            None => match until {
                Some(end) => event_loop.set_control_flow(ControlFlow::WaitUntil(end)),
                None => event_loop.set_control_flow(ControlFlow::Wait),
            },
        }
    }
}

/// The app: what `candelabra` runs (and a build with more in it, after
/// registering its additions in [`crate::hooks`]).
pub fn main() {
    let options = Options::parse();
    let mut app = DesktopApp::new(options.env());
    app.wire = options.wire;
    app.save_dir = options.save_dir.clone();
    app.assets = options.assets.clone();
    // what screens keep between runs (not for a picture of a screen: that
    // shows it as it opens the first time)
    if options.shot.is_none() {
        if let Some(file) = crate::app::store_file() {
            // the projects beside the kept values
            if let Some(folder) = file.parent() {
                app.use_projects(folder.join("projects"));
            }
            app.keep_in(file);
        }
        // the language kept, unless one is asked for
        if options.lang.is_none() {
            if let Some(code) = app.settings().language {
                app.set_language(&code);
            }
        }
    }
    if let Some(dir) = &options.projects {
        app.use_projects(dir.clone());
    }
    for file in &options.files {
        if !app.open_file(file) {
            eprintln!("{}: {}", file.display(), app.note);
        }
    }
    // (a file alone: its diagrams; else the welcome page, unless the user
    // turned that off)
    let first = options.screen.clone().or_else(|| {
        if !options.files.is_empty() {
            Some("diagrams".to_string())
        } else if options.shot.is_some() {
            None
        } else if app.settings().welcome_at_start {
            Some("welcome".to_string())
        } else {
            Some("overview".to_string())
        }
    });
    if let Some(route) = &first {
        if !app.open(route, &options.link) {
            eprintln!(
                "no screen {route}; there are: {:?}",
                eulumdat_app::screens::ROUTES
            );
            std::process::exit(2);
        }
    }
    // a picture of the screen, without a window
    if let Some(path) = &options.shot {
        for node in &options.press {
            if let Some(screen) = app.screen_mut() {
                screen.send(eulumdat_app::ui::UiEvent::press(node.clone()));
            }
        }
        let size = egui::vec2(options.size.0, options.size.1);
        let dark = options.dark.unwrap_or(false);
        // what is made beside the UI (a report, a picture read) gets this
        // long each time
        let patience = std::time::Duration::from_secs_f64(options.wait.max(5.0));
        // one context for every frame: the screen's textures live in it
        let image = OffScreen::new(size, 2.0, dark).and_then(|mut screen| {
            // the screen alone unless something is made for it meanwhile
            let whole = options.whole || !options.press.is_empty();
            let frame = |screen: &mut OffScreen, app: &mut DesktopApp| {
                screen.frame(|ui| {
                    if whole {
                        app.ui(ui);
                    } else {
                        egui::CentralPanel::default().show(ui, |ui| app.content(ui));
                        app.run_effects(ui.ctx());
                    }
                });
                let (gpu, painter) = screen.gpu_painter();
                app.trace(gpu, painter);
            };
            // frames until the screen and the app have nothing in the making
            let settle = |screen: &mut OffScreen, app: &mut DesktopApp| {
                let deadline = std::time::Instant::now() + patience;
                for _ in 0..4 {
                    frame(screen, app);
                }
                while (app.busy() || app.screen_mut().is_some_and(|s| s.working()))
                    && std::time::Instant::now() < deadline
                {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    frame(screen, app);
                }
                for _ in 0..2 {
                    frame(screen, app);
                }
            };
            settle(&mut screen, &mut app);
            if let Some(path) = &options.open {
                if !app.screen_mut().is_some_and(|s| s.open_file(path)) {
                    eprintln!("the screen takes no file");
                }
                settle(&mut screen, &mut app);
            }
            for event in &options.send {
                match serde_json::from_str::<eulumdat_app::ui::UiEvent>(event) {
                    Ok(event) => {
                        if let Some(s) = app.screen_mut() {
                            s.send(event);
                        }
                    }
                    Err(error) => eprintln!("--send {event}: {error}"),
                }
                settle(&mut screen, &mut app);
            }
            screen.image()
        });
        match image.and_then(|image| image.save(path).map_err(|e| e.to_string())) {
            Ok(()) => println!(
                "{path}{}",
                if app.note.is_empty() {
                    String::new()
                } else {
                    format!("\n{}", app.note)
                }
            ),
            Err(error) => {
                eprintln!("no picture: {error}");
                std::process::exit(1);
            }
        }
        return;
    }
    let event_loop = EventLoop::new().expect("an event loop");
    let mut shell = Shell {
        options,
        app,
        running: None,
        bevy: None,
    };
    if let Err(error) = event_loop.run_app(&mut shell) {
        eprintln!("{error}");
    }
}
