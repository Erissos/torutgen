#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Standalone player: no Studio or MCP dependency; includes a small game HUD.
mod hud;
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use torutgen_core::Scene;
use torutgen_render::Renderer;
use torutgen_runtime::{InputBuffer, InputKey, InputMap, InputState, Runtime};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
fn read(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "RESOURCE_LIMIT: file exceeds 32 MiB"
    );
    Ok(bytes)
}
struct Options {
    project: PathBuf,
    backend: String,
    headless: bool,
    ticks: u32,
    exit_after: Option<u64>,
    report: Option<PathBuf>,
    capture: Option<PathBuf>,
    input: InputState,
    input_map: Option<PathBuf>,
    replay: Option<PathBuf>,
    benchmark: bool,
}
impl Options {
    fn parse() -> Result<Self> {
        let mut o = Self {
            project: "project.scene.json".into(),
            backend: "auto".into(),
            headless: false,
            ticks: 120,
            exit_after: None,
            report: None,
            capture: None,
            input: InputState::default(),
            input_map: None,
            replay: None,
            benchmark: false,
        };
        let mut a = std::env::args().skip(1);
        while let Some(arg) = a.next() {
            match arg.as_str() {
                "--benchmark" => o.benchmark = true,
                "--version" => {
                    println!("TÖRÜTGEN Player {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "--project" => o.project = a.next().context("Missing project")?.into(),
                "--backend" => o.backend = a.next().context("Missing backend")?,
                "--headless" => o.headless = true,
                "--ticks" => o.ticks = a.next().context("Missing ticks")?.parse()?,
                "--exit-after-frames" => {
                    o.exit_after = Some(a.next().context("Missing frame count")?.parse()?)
                }
                "--report" => o.report = Some(a.next().context("Missing report path")?.into()),
                "--capture" => o.capture = Some(a.next().context("Missing capture path")?.into()),
                "--input-map" => o.input_map = Some(a.next().context("Missing map path")?.into()),
                "--replay" => o.replay = Some(a.next().context("Missing replay path")?.into()),
                "--input" => {
                    o.input = serde_json::from_str(&a.next().context("Missing input JSON")?)?
                }
                "--help" | "-h" => {
                    println!(
                        "TÖRÜTGEN Player\n--project PATH --backend auto|dx12|vulkan\n--headless --ticks N --input JSON --input-map PATH\n--exit-after-frames N --capture PNG --report JSON\nWASD + Q/E: motion components; Escape: close."
                    );
                    std::process::exit(0);
                }
                _ => bail!("Unknown argument: {arg}"),
            }
        }
        ensure!(
            ["auto", "dx12", "vulkan"].contains(&o.backend.as_str()),
            "Invalid backend"
        );
        ensure!((1..=100_000).contains(&o.ticks), "ticks must be 1..100000");
        ensure!(
            !o.headless || o.capture.is_none(),
            "GPU_REQUIRED: headless capture unavailable"
        );
        o.input.validate()?;
        Ok(o)
    }
}
struct Player {
    audio: torutgen_audio::Preview,
    metrics: Vec<serde_json::Value>,
    hud: Option<hud::Hud>,
    assets: Arc<torutgen_assets::AssetLibrary>,
    options: Options,
    runtime: Runtime,
    original: Vec<u8>,
    renderer: Option<Renderer>,
    window: Option<Arc<Window>>,
    pressed: InputBuffer,
    last: Instant,
    next: Instant,
    error: Option<String>,
}
impl Player {
    fn report(&self) -> Result<()> {
        let report = json!({"product":"TÖRÜTGEN Player","version":env!("CARGO_PKG_VERSION"),"runtime":self.runtime.status(),"scene":self.runtime.scene()?,"gpu":self.renderer.as_ref().map(|r|json!({"name":r.adapter_info.name,"backend":format!("{:?}",r.adapter_info.backend),"frames":r.frames,"validation_ok":r.check_errors().is_ok(),"meshes":r.mesh_stats()})),"audio":{"platform_available":torutgen_audio::Preview::available(),"successful_plays":self.audio.successful_plays,"failed_plays":self.audio.failed_plays},"metrics":self.metrics,"source_unchanged":read(&self.options.project)?==self.original});
        if let Some(path) = &self.options.report {
            if let Some(p) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(p)?;
            }
            fs::write(path, serde_json::to_vec_pretty(&report)?)?;
        } else if self.options.headless {
            println!("{report}");
        }
        Ok(())
    }
    fn finish(&mut self) -> Result<()> {
        if let Some(path) = &self.options.capture {
            if let Some(p) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                fs::create_dir_all(p)?;
            }
            self.hud.as_mut().context("GPU_REQUIRED")?.capture(
                self.renderer.as_mut().context("GPU_REQUIRED")?,
                &self.runtime.view()?,
                &self.runtime.status().game,
                path,
            )?;
        }
        self.report()
    }
}
impl ApplicationHandler for Player {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let setup = (|| -> Result<()> {
            let window = Arc::new(
                events.create_window(
                    Window::default_attributes()
                        .with_title("TÖRÜTGEN Player · WASD / Q,E · Esc")
                        .with_inner_size(PhysicalSize::new(1280, 800)),
                )?,
            );
            let mut renderer =
                pollster::block_on(Renderer::new(window.clone(), &self.options.backend, false))?;
            renderer.set_assets(self.assets.clone());
            renderer.show_grid = false;
            self.hud = Some(hud::Hud::new(&renderer));
            self.renderer = Some(renderer);
            self.window = Some(window);
            self.last = Instant::now();
            Ok(())
        })();
        if let Err(e) = setup {
            self.error = Some(format!("{e:#}"));
            events.exit();
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let outcome = (|| -> Result<()> {
            match event {
                WindowEvent::CloseRequested => {
                    self.finish()?;
                    events.exit();
                }
                WindowEvent::Focused(false) => {
                    self.pressed.clear();
                    self.runtime.set_keyboard(InputState::default());
                }
                WindowEvent::Resized(s) => {
                    if let Some(r) = &mut self.renderer {
                        r.resize(s.width, s.height);
                    }
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    if event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                        && event.state == ElementState::Pressed
                    {
                        self.finish()?;
                        events.exit();
                    } else if let PhysicalKey::Code(code) = event.physical_key
                        && let Some(key) = InputKey::from_physical_name(&format!("{code:?}"))
                    {
                        if event.state == ElementState::Pressed {
                            self.pressed.press(key);
                        } else {
                            self.pressed.release(&key);
                        }
                    }
                }
                WindowEvent::RedrawRequested => {
                    let now = Instant::now();
                    let previous_frames = self.renderer.as_ref().map(|r| r.frames);
                    advance_frame(
                        &mut self.runtime,
                        &mut self.pressed,
                        self.options.replay.is_some(),
                        now.duration_since(self.last).as_secs_f64(),
                    )?;
                    self.last = now;
                    let scene = self.runtime.scene()?;
                    let camera = scene.game_camera()?;
                    if let Some(r) = &mut self.renderer {
                        r.camera_override = Some(camera);
                        self.hud
                            .as_mut()
                            .unwrap()
                            .draw(r, scene, &self.runtime.status().game)?;
                        if self.options.benchmark {
                            self.metrics.push(json!({"frame":r.frames,"prepare_cpu_ms":r.prepare_cpu_ms,"tick_cpu_ms":self.runtime.status().tick_cpu_ms,"gpu_ms":r.gpu_times()?,"meshes":r.mesh_stats()}));
                        }
                        if self.options.exit_after.is_some_and(|n| r.frames >= n) {
                            self.finish()?;
                            events.exit();
                        }
                    }
                    for id in self.runtime.take_sounds() {
                        if let Some(bytes) = self.assets.audio.get(&id) {
                            self.audio.play(bytes.clone());
                        }
                    }
                    self.next = Instant::now();
                    if self.renderer.as_ref().map(|r| r.frames) == previous_frames {
                        self.next += Duration::from_millis(16);
                    }
                    if self
                        .window
                        .as_ref()
                        .is_some_and(|w| w.inner_size().width == 0 || w.inner_size().height == 0)
                    {
                        self.next = Instant::now() + Duration::from_millis(100);
                    }
                }
                _ => (),
            }
            Ok(())
        })();
        if let Err(e) = outcome {
            self.error = Some(format!("{e:#}"));
            events.exit();
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if Instant::now() >= self.next
            && let Some(w) = &self.window
        {
            w.request_redraw();
        }
        events.set_control_flow(if Instant::now() >= self.next {
            ControlFlow::Poll
        } else {
            ControlFlow::WaitUntil(self.next)
        });
    }
}
/// A verified replay is a frozen result view, including when its game is still playing.
/// Live movement/restart must not change the state being captured or reported.
fn advance_frame(
    runtime: &mut Runtime,
    pressed: &mut InputBuffer,
    replay: bool,
    elapsed: f64,
) -> Result<u32> {
    if replay {
        pressed.clear();
        return Ok(0);
    }
    runtime.set_keyboard(pressed.sample(runtime.input_map()));
    let ticks = runtime.advance(elapsed)?;
    if ticks > 0 {
        pressed.consume_tick();
    }
    Ok(ticks)
}
fn run() -> Result<()> {
    let options = Options::parse()?;
    let original = read(&options.project)?;
    let (scene, _) = Scene::from_json(&original)?;
    let assets = Arc::new(torutgen_assets::AssetLibrary::load(
        options
            .project
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
        &scene.assets,
        None,
    )?);
    let mut runtime = Runtime::default();
    if let Some(path) = &options.input_map {
        runtime.set_input_map(serde_json::from_slice::<InputMap>(&read(path)?)?)?;
    }
    runtime.set_assets(assets.clone())?;
    let session = if let Some(path) = &options.replay {
        let record: torutgen_runtime::Replay = serde_json::from_slice(&read(path)?)?;
        runtime = Runtime::verify_replay(&scene, assets.clone(), &record)?;
        runtime.status().session_id.unwrap()
    } else {
        runtime.start(&scene)?
    };
    runtime.set_input(session, options.input)?;
    let mut player = Player {
        audio: Default::default(),
        metrics: Vec::new(),
        hud: None,
        assets,
        options,
        runtime,
        original,
        renderer: None,
        window: None,
        pressed: InputBuffer::default(),
        last: Instant::now(),
        next: Instant::now(),
        error: None,
    };
    if player.options.headless {
        if player.runtime.state() == torutgen_runtime::State::Playing {
            player.runtime.pause(session)?;
        }
        player.runtime.set_input(session, player.options.input)?;
        let mut remaining = if player.options.replay.is_some() {
            0
        } else {
            player.options.ticks
        };
        while remaining > 0 {
            let n = remaining.min(600);
            player.runtime.step(session, n)?;
            remaining -= n;
        }
        player.finish()?;
    } else {
        let events = EventLoop::new()?;
        events.run_app(&mut player)?;
        if let Some(e) = player.error {
            bail!(e);
        }
    }
    player.audio.stop();
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("TÖRÜTGEN Player: {error:#}");
        let _ = fs::write("torutgen-player-error.log", format!("{error:#}\n"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_replay_capture_preserves_endpoint_under_live_restart_and_movement() {
        let scene = Scene::default();
        let assets = Arc::new(torutgen_assets::AssetLibrary::default());
        let mut recorded = Runtime::default();
        let session = recorded.start(&scene).unwrap();
        recorded.pause(session).unwrap();
        recorded.step(session, 12).unwrap();
        let replay = recorded.replay_record().unwrap();
        let mut runtime = Runtime::verify_replay(&scene, assets, &replay).unwrap();
        let before = runtime.state_hash().unwrap();
        let session = runtime.status().session_id;
        let mut pressed = InputBuffer::default();
        for _ in 0..10 {
            pressed.press(InputKey::R);
            pressed.press(InputKey::W);
            assert_eq!(
                advance_frame(&mut runtime, &mut pressed, true, 0.1).unwrap(),
                0
            );
            assert_eq!(runtime.state_hash().unwrap(), before);
            assert_eq!(runtime.status().session_id, session);
            assert_eq!(runtime.status().tick, 12);
            assert_eq!(runtime.state(), torutgen_runtime::State::Paused);
        }
    }
    #[test]
    fn normal_player_still_consumes_quick_restart_input() {
        let mut runtime = Runtime::default();
        let session = runtime.start(&Scene::default()).unwrap();
        advance_frame(&mut runtime, &mut InputBuffer::default(), false, 0.05).unwrap();
        assert_eq!(runtime.status().tick, 3);
        let mut pressed = InputBuffer::default();
        pressed.press(InputKey::R);
        pressed.release(&InputKey::R);
        assert_eq!(
            advance_frame(&mut runtime, &mut pressed, false, 1.0 / 60.0).unwrap(),
            1
        );
        assert_ne!(runtime.status().session_id, Some(session));
        assert_eq!(runtime.status().tick, 0);
        assert_eq!(pressed.sample(runtime.input_map()), InputState::default());
    }
}
