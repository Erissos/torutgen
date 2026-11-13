#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod build;
mod checks;
mod editor;
mod frame_pacing;
mod ipc;
mod jobs;
mod picker;
mod project;
mod protocol;
mod script_templates;
mod session;
mod templates;
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use session::App;
use std::{
    fs,
    io::{self, BufRead, Read, Write},
    path::PathBuf,
    sync::{Arc, mpsc::SyncSender},
    time::{Duration, Instant},
};
use torutgen_render::Renderer;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::ElementState,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};
#[derive(Debug)]
enum Event {
    AccessKit(egui_winit::accesskit_winit::Event),
    Rpc {
        request: Value,
        reply: Option<SyncSender<Option<Value>>>,
        client_id: u64,
    },
    ClientConnected(u64),
    ClientDisconnected(u64),
}
impl From<egui_winit::accesskit_winit::Event> for Event {
    fn from(event: egui_winit::accesskit_winit::Event) -> Self {
        Self::AccessKit(event)
    }
}
struct Options {
    mcp: bool,
    headless: bool,
    backend: String,
    software: bool,
    output: PathBuf,
    project: PathBuf,
    endpoint: Option<String>,
    connect: Option<String>,
    exit_after: Option<u64>,
    read_only: bool,
    welcome: bool,
}
impl Options {
    fn parse() -> Result<Self> {
        let mut o = Self {
            mcp: false,
            headless: false,
            backend: "auto".into(),
            software: false,
            output: "captures".into(),
            project: "project.scene.json".into(),
            endpoint: None,
            connect: None,
            exit_after: None,
            read_only: false,
            welcome: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--version" => {
                    println!("TÖRÜTGEN Studio {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "--mcp" => o.mcp = true,
                "--welcome" => o.welcome = true,
                "--read-only" => o.read_only = true,
                "--headless" => o.headless = true,
                "--software" => o.software = true,
                "--backend" => o.backend = args.next().context("Missing backend")?,
                "--project" => o.project = args.next().context("Missing project path")?.into(),
                "--output-dir" => o.output = args.next().context("Missing output path")?.into(),
                "--endpoint" => o.endpoint = Some(args.next().context("Missing endpoint")?),
                "--connect" => o.connect = Some(args.next().context("Missing endpoint")?),
                "--exit-after-frames" => {
                    o.exit_after = Some(args.next().context("Missing frame count")?.parse()?)
                }
                "--help" | "-h" => {
                    println!(
                        "TÖRÜTGEN Studio\n--mcp: attach to/start persistent Studio\n--connect NAME: attach only\n--mcp --headless: independent command session\n--project PATH --output-dir PATH --backend auto|dx12|vulkan --software\n--endpoint NAME --exit-after-frames N\nRight drag: orbit; wheel: zoom; F: focus; Ctrl+P: commands; Ctrl+S: save."
                    );
                    std::process::exit(0);
                }
                _ => bail!("Unknown argument: {a}"),
            }
        }
        ensure!(
            ["auto", "dx12", "vulkan"].contains(&o.backend.as_str()),
            "Unsupported backend"
        );
        ensure!(!o.headless || o.mcp, "--headless requires --mcp");
        ensure!(
            !o.read_only || o.headless,
            "--read-only requires --mcp --headless; server policy cannot be applied to an existing attachment"
        );
        ensure!(
            o.connect.is_none() || (o.mcp && !o.headless),
            "--connect requires windowed --mcp"
        );
        o.project = std::path::absolute(o.project)?;
        o.output = std::path::absolute(o.output)?;
        Ok(o)
    }
}
impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let setup = (|| -> Result<()> {
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("TÖRÜTGEN Studio | Starting GPU")
                        .with_visible(false)
                        .with_inner_size(PhysicalSize::new(1600, 1000))
                        .with_min_inner_size(PhysicalSize::new(1000, 680)),
                )?,
            );
            let mut renderer = pollster::block_on(Renderer::new(
                window.clone(),
                &self.options.backend,
                self.options.software,
            ))?;
            renderer.set_assets(self.assets.clone());
            self.editor = Some(editor::Editor::new(
                &window,
                &renderer,
                self.options.output.join("studio-layout.json"),
            ));
            self.editor.as_mut().unwrap().init_accessibility(
                event_loop,
                &window,
                self.event_proxy
                    .as_ref()
                    .context("Event proxy unavailable")?
                    .clone(),
            );
            window.set_visible(true);
            if self.options.welcome {
                self.editor.as_mut().unwrap().open_home();
            }
            self.window = Some(window);
            self.renderer = Some(renderer);
            self.log(
                "Studio",
                "Sahne çekirdeği, GPU ve yerel AI bağlantısı hazır",
                false,
            );
            Ok(())
        })();
        if let Err(e) = setup {
            self.failure = Some(format!("{e:#}"));
            event_loop.exit();
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        match event {
            Event::AccessKit(event) => {
                if let Some(editor) = &mut self.editor {
                    editor.on_accessibility(event);
                }
            }
            Event::Rpc {
                request,
                reply,
                client_id,
            } => {
                let response = self.rpc(request, client_id);
                if let Some(reply) = reply {
                    let _ = reply.send(response);
                }
            }
            Event::ClientConnected(id) => {
                self.clients.insert(id, format!("MCP #{id}"));
                self.log("Studio", format!("AI bağlandı #{id}"), false);
            }
            Event::ClientDisconnected(id) => {
                self.clients.remove(&id);
                self.log("Studio", format!("AI ayrıldı #{id}; sahne açık"), false);
            }
        }
        if self.shutdown {
            self.close();
            event_loop.exit();
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(e), Some(w)) = (&mut self.editor, &self.window) {
            e.on_event(w, &event);
        }
        match event {
            WindowEvent::Focused(false) => {
                self.input_buffer.clear();
                self.runtime
                    .set_keyboard(torutgen_runtime::InputState::default());
                if let Some(e) = &mut self.editor {
                    e.game_focus = false;
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key
                    && let Some(key) =
                        torutgen_runtime::InputKey::from_physical_name(&format!("{code:?}"))
                {
                    if event.state == ElementState::Released {
                        self.input_buffer.release(&key);
                    } else if self.runtime.state() == torutgen_runtime::State::Playing
                        && self.editor.as_ref().is_some_and(|e| e.accepts_game_input())
                    {
                        self.input_buffer.press(key);
                    }
                }
            }
            WindowEvent::CloseRequested => {
                if self.request_close() {
                    self.close();
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(s) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(s.width, s.height);
                }
            }
            WindowEvent::RedrawRequested => {
                let started = Instant::now();
                let previous_frames = self.renderer.as_ref().map(|r| r.frames);
                self.advance_runtime();
                if let Err(e) = self.draw(None) {
                    self.failure = Some(format!("{e:#}"));
                    self.close();
                    event_loop.exit();
                    return;
                }
                if self.shutdown {
                    self.close();
                    event_loop.exit();
                    return;
                }
                self.frame_ms.push(started.elapsed().as_secs_f64() * 1000.);
                if self.frame_ms.len() > 600 {
                    self.frame_ms.remove(0);
                }
                if let Some(r) = &self.renderer {
                    if self.title_time.elapsed() >= Duration::from_secs(1) {
                        self.fps = (r.frames - self.title_frames) as f64
                            / self.title_time.elapsed().as_secs_f64();
                        self.title_frames = r.frames;
                        self.title_time = Instant::now();
                        if let Some(w) = &self.window {
                            w.set_title(&format!(
                                "TÖRÜTGEN Studio · {}{} · {:.0} FPS",
                                self.project
                                    .path
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                                if self.project.dirty(self.engine.scene()) {
                                    " *"
                                } else {
                                    ""
                                },
                                self.fps
                            ));
                        }
                    }
                    if self.options.exit_after.is_some_and(|n| r.frames >= n) {
                        self.close();
                        event_loop.exit();
                    }
                }
                let max_fps = self
                    .editor
                    .as_ref()
                    .map(|e| e.presentation().1)
                    .unwrap_or(0);
                self.next_frame = frame_pacing::deadline(started, Instant::now(), max_fps);
                if self.renderer.as_ref().map(|r| r.frames) == previous_frames {
                    self.next_frame = Instant::now() + Duration::from_millis(16);
                }
                if self
                    .window
                    .as_ref()
                    .is_some_and(|w| w.inner_size().width == 0 || w.inner_size().height == 0)
                {
                    self.next_frame = Instant::now() + Duration::from_millis(100);
                }
            }
            _ => (),
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.poll_jobs();
        self.poll_checks();
        if self.last_checkpoint.elapsed() >= Duration::from_secs(2) {
            if let Err(e) = self.checkpoint() {
                self.log("Studio", format!("{e:#}"), true);
            }
            self.last_checkpoint = Instant::now();
        }
        if self.last_settings.elapsed() >= Duration::from_secs(1) {
            let checkpoint_error = self
                .editor
                .as_mut()
                .and_then(|editor| editor.settings_save().err())
                .map(|error| format!("{error:#}"));
            if let Some(error) = checkpoint_error {
                if let Some(editor) = &mut self.editor {
                    editor.set_transition_error(error.clone());
                }
                self.log("Çalışma kopyası", error, true);
            }
            self.last_settings = Instant::now();
        }
        if Instant::now() >= self.next_frame
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
        if self
            .editor
            .as_ref()
            .is_some_and(|e| e.presentation().1 == 0)
            && Instant::now() >= self.next_frame
            && self
                .window
                .as_ref()
                .is_some_and(|w| w.inner_size().width > 0 && w.inner_size().height > 0)
        {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
        }
    }
}
fn run() -> Result<()> {
    let options = Options::parse()?;
    if options.mcp && !options.headless {
        return ipc::bridge(&options);
    }
    let mut app = App::new(options)?;
    if app.options.headless {
        let stdin = io::stdin();
        let mut input = stdin.lock();
        let mut output = io::stdout().lock();
        loop {
            let mut line = String::new();
            let n = (&mut input).take(1_048_577).read_line(&mut line)?;
            if n == 0 {
                break;
            }
            ensure!(n <= 1_048_576, "Request exceeds 1 MiB");
            if line.trim().is_empty() {
                continue;
            }
            let response = match serde_json::from_str(&line) {
                Ok(v) => app.rpc(v, 0),
                Err(e) => Some(protocol::error(Value::Null, -32700, &e.to_string())),
            };
            if let Some(v) = response {
                writeln!(output, "{v}")?;
                output.flush()?;
            }
            if app.shutdown {
                break;
            }
        }
        app.close();
    } else {
        let listener = ipc::listener(&app.endpoint)
            .context("Studio already owns this endpoint; attach using --mcp")?;
        let event_loop = EventLoop::<Event>::with_user_event().build()?;
        app.event_proxy = Some(event_loop.create_proxy());
        ipc::serve(listener, event_loop.create_proxy());
        event_loop.run_app(&mut app)?;
        if let Some(e) = app.failure {
            bail!(e);
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("TÖRÜTGEN: {e:#}");
        let _ = fs::write("torutgen-error.log", format!("TÖRÜTGEN: {e:#}\n"));
        std::process::exit(1);
    }
}
