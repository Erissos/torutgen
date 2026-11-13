use crate::{
    Options,
    editor::{self, Action, Editor, Info, LogEntry},
    ipc,
    project::Project,
    protocol,
};
use anyhow::{Context, Result, bail, ensure};
use base64::Engine as _;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};
use torutgen_core::{Camera, Command, Engine, Transform};
use torutgen_render::Renderer;
use torutgen_runtime::{InputBuffer, InputMap, InputState, Runtime};
use uuid::Uuid;
use winit::{dpi::PhysicalSize, window::Window};
mod jobs;
mod preview;
pub(crate) mod tasks;
mod validation;
pub(crate) struct App {
    jobs: crate::jobs::Jobs,
    checks: crate::checks::Checks,
    source_epoch: Uuid,
    tasks: tasks::Tasks,
    observed_jobs: BTreeMap<Uuid, crate::jobs::Phase>,
    invocation_actor: String,
    audio: torutgen_audio::Preview,
    audit_path: PathBuf,
    audit_error: Option<String>,
    pub assets: Arc<torutgen_assets::AssetLibrary>,
    asset_revision: u64,
    pub runtime: Runtime,
    pub runtime_clock: Instant,
    pub input_buffer: InputBuffer,
    pub options: Options,
    pub engine: Engine,
    pub project: Project,
    pub endpoint: String,
    pub window: Option<Arc<Window>>,
    pub event_proxy: Option<winit::event_loop::EventLoopProxy<crate::Event>>,
    pub renderer: Option<Renderer>,
    pub editor: Option<Editor>,
    pub selection: BTreeSet<Uuid>,
    pub clients: BTreeMap<u64, String>,
    logs: Vec<LogEntry>,
    log_sequence: u64,
    replay: VecDeque<(Uuid, String, Value, Value)>,
    pub shutdown: bool,
    pub failure: Option<String>,
    pub next_frame: Instant,
    pub last_checkpoint: Instant,
    pub last_settings: Instant,
    checkpoint: String,
    pub title_time: Instant,
    pub title_frames: u64,
    pub fps: f64,
    pub frame_ms: Vec<f64>,
}
impl App {
    pub fn new(options: Options) -> Result<Self> {
        let (project, scene) = Project::open(options.project.clone())?;
        let endpoint = options
            .endpoint
            .clone()
            .unwrap_or(ipc::endpoint_for(&options.project)?);
        fs::create_dir_all(&options.output)?;
        let assets = Arc::new(torutgen_assets::AssetLibrary::load(
            project.path.parent().unwrap(),
            &scene.assets,
            None,
        )?);
        let asset_revision = scene.revision;
        let audit_path = options
            .output
            .join(format!("audit-{}.jsonl", Uuid::new_v4()));
        Ok(Self {
            jobs: Default::default(),
            checks: Default::default(),
            source_epoch: Uuid::new_v4(),
            tasks: Default::default(),
            observed_jobs: Default::default(),
            invocation_actor: "Studio".into(),
            audio: Default::default(),
            audit_path,
            audit_error: None,
            assets,
            asset_revision,
            runtime: Runtime::default(),
            runtime_clock: Instant::now(),
            input_buffer: InputBuffer::default(),
            options,
            engine: Engine::new(scene)?,
            project,
            endpoint,
            window: None,
            event_proxy: None,
            renderer: None,
            editor: None,
            selection: BTreeSet::from([torutgen_core::STARTER_CUBE]),
            clients: BTreeMap::new(),
            logs: Vec::new(),
            log_sequence: 0,
            replay: VecDeque::new(),
            shutdown: false,
            failure: None,
            next_frame: Instant::now(),
            last_checkpoint: Instant::now(),
            last_settings: Instant::now(),
            checkpoint: "Kurtarma: henüz kontrol noktası yok".into(),
            title_time: Instant::now(),
            title_frames: 0,
            fps: 0.,
            frame_ms: Vec::new(),
        })
    }
    pub fn log(&mut self, actor: &str, message: impl Into<String>, error: bool) {
        self.log_sequence += 1;
        self.logs.push(LogEntry {
            sequence: self.log_sequence,
            actor: actor.into(),
            message: message.into(),
            error,
        });
        if self.logs.len() > 500 {
            self.logs.remove(0);
        }
    }
    fn status(&self) -> Value {
        let gpu=self.renderer.as_ref().map(|r|json!({"name":r.adapter_info.name,"backend":format!("{:?}",r.adapter_info.backend),"driver":r.adapter_info.driver,"frames":r.frames,"surface_size":r.size(),"reconfigurations":r.reconfigurations,"presentation":r.presentation(),"validation_ok":r.check_errors().is_ok(),"meshes":r.mesh_stats()}));
        let mut times = self.frame_ms.clone();
        times.sort_by(f64::total_cmp);
        let p95 = times.get((times.len() * 95 / 100).min(times.len().saturating_sub(1)));
        json!({"product":"TÖRÜTGEN","version":env!("CARGO_PKG_VERSION"),"project_id":self.engine.scene().project_id,"revision":self.engine.scene().revision,"gpu":gpu,"cpu_render_submit_p95_ms":p95,"frame_wall_p95_ms":p95,"frame_measurement_scope":"Runtime, UI/render preparation and surface/present waits; wall-clock frame, not separate CPU/GPU duration","fps":self.fps,"project_path":self.project.path,"dirty":self.project.dirty(self.engine.scene()),"endpoint":self.endpoint,"clients":self.clients,"saved_automatically":false,"model_provider":null,"read_only":self.options.read_only,"audit_path":self.audit_path,"audio":{"platform_available":torutgen_audio::Preview::available(),"successful_plays":self.audio.successful_plays,"failed_plays":self.audio.failed_plays},"audit_error":self.audit_error,"runtime":self.runtime.status()})
    }
    fn files(&self) -> Vec<PathBuf> {
        let mut files = fs::read_dir(self.project.path.parent().unwrap_or(Path::new(".")))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .is_some_and(|n| n.to_string_lossy().ends_with(".scene.json"))
            })
            .take(1000)
            .collect::<Vec<_>>();
        files.sort();
        files
    }
    fn check_project(&self, args: &Value) -> Result<()> {
        ensure!(
            args["project_id"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok())
                == Some(self.engine.scene().project_id),
            "PROJECT_CONFLICT: inspect current project before editing"
        );
        Ok(())
    }
    pub fn checkpoint(&mut self) -> Result<()> {
        if self.options.read_only {
            return Ok(());
        }
        if self.project.checkpoint(self.engine.scene())? {
            self.checkpoint = format!(
                "Kurtarma: r{} kontrol noktası yazıldı",
                self.engine.scene().revision
            );
        }
        Ok(())
    }
    fn open(&mut self, path: PathBuf) -> Result<()> {
        if let Some(editor) = &mut self.editor {
            editor.settings_save()?;
        }
        ensure!(path.is_file(), "Project does not exist");
        let (project, mut scene) = Project::open(std::path::absolute(path)?)?;
        let assets = Arc::new(torutgen_assets::AssetLibrary::load(
            project.path.parent().unwrap(),
            &scene.assets,
            None,
        )?);
        scene.revision = scene
            .revision
            .max(self.engine.scene().revision)
            .checked_add(1)
            .context("Revision exhausted")?;
        self.checkpoint()?;
        self.engine = Engine::new(scene)?;
        self.source_epoch = Uuid::new_v4();
        self.project = project;
        self.assets = assets;
        self.asset_revision = self.engine.scene().revision;
        if let Some(r) = &mut self.renderer {
            r.set_assets(self.assets.clone());
        }
        self.selection.clear();
        self.replay.clear();
        if let Some(e) = &mut self.editor {
            e.set_selection(BTreeSet::new());
        }
        Ok(())
    }
    fn save_as(&mut self, path: PathBuf) -> Result<()> {
        if let Some(editor) = &mut self.editor {
            editor.settings_save()?;
        }
        let path = std::path::absolute(path)?;
        ensure!(
            !path.exists(),
            "FILE_EXISTS: choose a new filename; existing scenes must be opened before saving"
        );
        self.checkpoint()?;
        torutgen_assets::copy_project_files(
            self.project.path.parent().unwrap(),
            path.parent().context("Project parent missing")?,
            &self.engine.scene().assets,
            path.file_name()
                .and_then(|s| s.to_str())
                .context("Invalid scene filename")?,
        )?;
        let (mut project, _) = Project::open(path)?;
        project.save(self.engine.scene())?;
        self.project = project;
        Ok(())
    }
    fn scoped_file(&self, args: &Value) -> Result<PathBuf> {
        let name = args["filename"]
            .as_str()
            .context("filename must be a string")?;
        ensure!(
            name.len() <= 128
                && name.ends_with(".scene.json")
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)),
            "Use a plain .scene.json filename"
        );
        Ok(self
            .project
            .path
            .parent()
            .unwrap_or(Path::new("."))
            .join(name))
    }
    fn run_editor_command(&mut self, editor: &mut editor::Editor, args: &Value) -> Result<Value> {
        crate::protocol::validate("editor_command", args)?;
        self.check_project(args)?;
        let asset = args
            .get("asset_id")
            .map(|value| serde_json::from_value::<Uuid>(value.clone()))
            .transpose()?;
        if let Some(id) = asset {
            ensure!(
                matches!(
                    args["command"].as_str(),
                    Some("show_assets" | "show_asset_preview")
                ) && args.get("component").is_none(),
                "INVALID_ARGUMENT: asset_id is only for show_assets without component"
            );
            ensure!(
                self.engine.scene().assets.contains_key(&id),
                "ASSET_NOT_FOUND"
            );
        }
        let script = args
            .get("script_id")
            .map(|value| serde_json::from_value::<Uuid>(value.clone()))
            .transpose()?;
        if let Some(id) = script {
            ensure!(
                args["command"] == "show_behavior"
                    && asset.is_none()
                    && args.get("component").is_none(),
                "INVALID_ARGUMENT: script_id is only for show_behavior"
            );
            ensure!(
                self.engine
                    .scene()
                    .assets
                    .get(&id)
                    .is_some_and(|asset| asset.kind == torutgen_assets::AssetKind::Script),
                "SCRIPT_NOT_FOUND"
            );
        }
        let task = args
            .get("task_id")
            .map(|value| serde_json::from_value::<Uuid>(value.clone()))
            .transpose()?;
        if let Some(id) = task {
            ensure!(
                matches!(args["command"].as_str(), Some("show_agents" | "layout_ai"))
                    && asset.is_none()
                    && script.is_none()
                    && args.get("component").is_none(),
                "INVALID_ARGUMENT: task_id is only for show_agents/layout_ai"
            );
            self.tasks
                .get(id, &self.project.path, self.engine.scene().project_id)?;
        }

        editor.run_command(serde_json::from_value(args["command"].clone())?);
        if let Some(id) = task {
            editor.focus_task(id);
        }
        if let Some(id) = asset {
            editor.select_asset(id);
        }
        if let Some(id) = script {
            editor.open_script(&self.project.path, self.engine.scene(), &self.assets, id)?;
        }
        if let Some(component) = args.get("component") {
            if args["command"] == "show_component_json" {
                editor.select_component(serde_json::from_value(component.clone())?);
                editor.run_command(editor::UiCommand::ShowComponentJson);
            } else {
                editor.select_component(serde_json::from_value(component.clone())?);
            }
        }
        Ok(editor.ui_status())
    }
    fn action(&mut self, action: Action) -> Result<()> {
        if self.runtime.active() {
            ensure!(
                matches!(
                    action,
                    Action::Pause
                        | Action::Resume
                        | Action::Step
                        | Action::Stop
                        | Action::Save
                        | Action::Checkpoint
                        | Action::Exit
                ),
                "PLAY_MODE_ACTIVE: stop simulation before editing the source scene"
            );
        }
        let saved_scene = matches!(&action, Action::Save | Action::SaveAs(_));
        let base = self.engine.scene().revision;
        match action {
            Action::InspectorCommit {
                project_id,
                scope,
                original,
                edited,
                selection,
                targets,
                roots,
                ..
            } => {
                ensure!(
                    project_id == self.engine.scene().project_id
                        && scope == editor::document_scope(&self.project.path),
                    "PROJECT_CONFLICT: inspector working copy belongs to another source"
                );
                let changes = editor::entity_changes(
                    self.engine.scene(),
                    &original,
                    &edited,
                    &selection,
                    &targets,
                    &roots,
                )?;
                self.engine
                    .apply_changes(self.engine.scene().revision, &changes, false, false)?;
            }
            Action::ImportSelected { path, args } => {
                self.start_import_with_grant(&args, false, Some(path))?;
            }
            Action::Tool { name, args } => {
                let result = self.tool(&name, &args)?;
                if name == "asset_instantiate"
                    && let Ok(id) = serde_json::from_value(result["entity_id"].clone())
                {
                    self.selection = BTreeSet::from([id]);
                }
                self.log("Studio", format!("{name}: {result}"), false);
            }
            Action::Play => {
                self.runtime.set_assets(self.assets.clone())?;
                self.runtime.start(self.engine.scene())?;
                self.runtime_clock = Instant::now();
                self.input_buffer.clear();
                if let Some(e) = &mut self.editor {
                    e.reset_draft();
                }
            }
            Action::Pause => {
                self.audio.stop();
                self.runtime.pause(
                    self.runtime
                        .status()
                        .session_id
                        .context("RUNTIME_STOPPED")?,
                )?;
                self.input_buffer.clear();
            }
            Action::Resume => {
                self.runtime.resume(
                    self.runtime
                        .status()
                        .session_id
                        .context("RUNTIME_STOPPED")?,
                )?;
                self.runtime_clock = Instant::now();
                self.input_buffer.clear();
            }
            Action::Step => self.runtime.step(
                self.runtime
                    .status()
                    .session_id
                    .context("RUNTIME_STOPPED")?,
                1,
            )?,
            Action::Stop => {
                self.audio.stop();
                self.runtime.stop(
                    self.runtime
                        .status()
                        .session_id
                        .context("RUNTIME_STOPPED")?,
                )?;
                self.input_buffer.clear();
            }
            Action::InspectorBatch {
                project_id,
                scope,
                base,
                changes,
            } => {
                ensure!(
                    project_id == self.engine.scene().project_id
                        && scope == editor::document_scope(&self.project.path),
                    "PROJECT_CONFLICT: inspector batch belongs to another source"
                );
                self.engine.apply_changes(base, &changes, false, false)?;
            }
            Action::Commands { base, commands } => {
                self.engine.apply(base, &commands, false)?;
            }
            Action::Spawn(kind) => {
                let id = Uuid::new_v4();
                self.engine.apply(
                    base,
                    &[Command::SpawnEntity {
                        id,
                        name: format!("{kind:?}"),
                        kind,
                        parent: None,
                        transform: Transform::default(),
                        color: [0.12, 0.62, 0.72],
                    }],
                    false,
                )?;
                self.selection = BTreeSet::from([id]);
            }
            Action::Delete | Action::Duplicate => {
                let duplicate = matches!(action, Action::Duplicate);
                let roots = editor::selection_roots(self.engine.scene(), &self.selection);
                let mut ids = BTreeSet::new();
                let commands = roots
                    .into_iter()
                    .map(|id| {
                        if duplicate {
                            let new_id = Uuid::new_v4();
                            ids.insert(new_id);
                            Command::Duplicate { id, new_id }
                        } else {
                            Command::Delete { id }
                        }
                    })
                    .collect::<Vec<_>>();
                if !commands.is_empty() {
                    self.engine.apply(base, &commands, false)?;
                    self.selection = ids;
                }
            }
            Action::Undo => {
                self.validate_history_assets(false)?;
                self.engine.undo(base)?;
            }
            Action::Redo => {
                self.validate_history_assets(true)?;
                self.engine.redo(base)?;
            }
            Action::Save => self.project.save(self.engine.scene())?,
            Action::SaveAs(p) => self.save_as(p)?,
            Action::Open(p) => self.open(p)?,
            Action::NewProject { path, template } => self.create_project(path, template)?,
            Action::Clear => {
                let mut commands = self
                    .engine
                    .scene()
                    .entities
                    .values()
                    .filter(|e| e.parent.is_none())
                    .map(|e| Command::Delete { id: e.id })
                    .collect::<Vec<_>>();
                commands.push(Command::SetCamera {
                    camera: Camera::default(),
                });
                self.engine.apply(base, &commands, false)?;
                self.selection.clear();
            }
            Action::Focus => {
                let ids: BTreeSet<_> = self
                    .selection
                    .iter()
                    .flat_map(|id| self.engine.scene().descendants(*id))
                    .collect();
                let mut min = glam::Vec3::splat(f32::INFINITY);
                let mut max = glam::Vec3::splat(f32::NEG_INFINITY);
                for id in ids {
                    if let Ok((low, high)) = self.engine.scene().world_bounds(id) {
                        min = min.min(low);
                        max = max.max(high);
                    }
                }
                ensure!(min.is_finite() && max.is_finite(), "Select an entity first");
                let mut camera = self.engine.scene().camera.clone();
                camera.target = ((min + max) * 0.5).to_array();
                let radius = (max - min).length() * 0.5;
                camera.distance = (radius / (camera.fov_degrees.to_radians() * 0.5).sin() * 1.25)
                    .clamp(0.2, 100000.);
                self.engine
                    .apply(base, &[Command::SetCamera { camera }], false)?;
            }
            Action::RestoreRecovery => {
                let mut scene = self.project.restore()?;
                torutgen_assets::AssetLibrary::load(
                    self.project.path.parent().unwrap(),
                    &scene.assets,
                    None,
                )?;
                scene.revision = scene
                    .revision
                    .max(self.engine.scene().revision)
                    .checked_add(1)
                    .context("Revision exhausted")?;
                self.engine = Engine::new(scene)?;
                self.source_epoch = Uuid::new_v4();
                self.selection.clear();
                self.replay.clear();
            }
            Action::Checkpoint => self.checkpoint()?,
            Action::Exit => self.shutdown = true,
            Action::UiCommand(_)
            | Action::ChooseImport
            | Action::SaveAll
            | Action::SavePending
            | Action::KeepPending
            | Action::CancelPending => {
                bail!("UI_CONTEXT_REQUIRED: document-aware action")
            }
        }
        if let Some(editor) = &mut self.editor
            && editor.sync_runtime(
                self.runtime.state(),
                self.engine.scene(),
                &self.project.path,
            )
        {
            self.selection = editor.selection.clone();
        }
        self.selection
            .retain(|id| self.engine.scene().entities.contains_key(id));
        if saved_scene {
            self.tasks
                .note_saved(&self.project.path, self.engine.scene());
            self.jobs
                .note_saved(&self.project.path, self.engine.scene());
        }
        Ok(())
    }
    fn save_all(&mut self, editor: &mut Editor) -> Result<()> {
        let actions = editor.script_actions(self.engine.scene())?;
        ensure!(
            !self.runtime.active() || actions.is_empty(),
            "PLAY_MODE_ACTIVE: stop the game before saving behavior drafts"
        );
        let SceneDraftBatch {
            changes,
            acknowledgements,
        } = stage_document_actions(self.engine.scene(), &self.project.path, &actions)?;
        self.engine
            .apply_changes(self.engine.scene().revision, &changes, false, false)?;
        if !changes.is_empty() {
            self.checkpoint()?;
        }
        for (id, hash) in acknowledgements {
            editor.entity_committed(id, &hash);
        }
        editor.source_saved(self.engine.scene(), &self.assets);
        let scripts = actions
            .into_iter()
            .filter_map(|action| {
                if let Action::Tool { name, args } = action {
                    Some((name, args))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let total = scripts.len();
        for (saved, (name, mut args)) in scripts.into_iter().enumerate() {
            args["base_revision"] = self.engine.scene().revision.into();
            self.tool(&name,&args).with_context(||format!("SAVE_ALL_INCOMPLETE: {saved}/{total} behavior sources written; remaining working copies retained; scene not saved"))?;
            editor.source_saved(self.engine.scene(), &self.assets);
        }
        self.project.save(self.engine.scene())?;
        self.tasks
            .note_saved(&self.project.path, self.engine.scene());
        self.jobs
            .note_saved(&self.project.path, self.engine.scene());
        editor.settings_save()?;
        Ok(())
    }
    fn editor_action(&mut self, editor: &mut Editor, action: Action) -> Result<()> {
        let previous_actor = std::mem::replace(&mut self.invocation_actor, "Studio".into());
        let result = self.editor_action_inner(editor, action);
        self.invocation_actor = previous_actor;
        if result.is_ok() {
            editor.activate_project(&self.project.path, self.engine.scene());
            editor.source_saved(self.engine.scene(), &self.assets);
            if editor.sync_runtime(
                self.runtime.state(),
                self.engine.scene(),
                &self.project.path,
            ) {
                self.selection = editor.selection.clone();
            }
        }
        result
    }
    fn editor_action_inner(&mut self, editor: &mut Editor, action: Action) -> Result<()> {
        match action {
            action @ Action::InspectorCommit { .. } => {
                let (id, hash) = if let Action::InspectorCommit {
                    edited,
                    document_hash,
                    ..
                } = &action
                {
                    (edited.id, document_hash.clone())
                } else {
                    unreachable!()
                };
                self.action(action)?;
                self.checkpoint()?;
                editor.entity_committed(id, &hash);
                Ok(())
            }
            Action::ChooseImport => {
                editor.choose_file(crate::picker::Purpose::Import, &self.project.path);
                Ok(())
            }
            Action::UiCommand(command) => {
                editor.run_command(command);
                Ok(())
            }
            Action::Focus if self.runtime.active() => {
                editor.focus_runtime_scene(self.runtime.scene()?)?;
                Ok(())
            }
            Action::Play => {
                if editor.request_transition(Action::Play, false) {
                    self.action(Action::Play)?;
                    editor.reset_draft();
                }
                Ok(())
            }
            Action::SaveAll => self.save_all(editor),
            Action::SavePending => {
                self.save_all(editor)?;
                if let Some(action) = editor.pending_action() {
                    self.action(action)?;
                    editor.take_transition();
                    editor.project_opened();
                }
                Ok(())
            }
            Action::KeepPending => {
                editor.settings_save()?;
                self.checkpoint()?;
                if let Some(action) = editor.pending_action() {
                    self.action(action)?;
                    editor.take_transition();
                    editor.project_opened();
                }
                Ok(())
            }
            Action::CancelPending => {
                editor.cancel_transition();
                Ok(())
            }
            action @ (Action::Open(_)
            | Action::NewProject { .. }
            | Action::SaveAs(_)
            | Action::Exit) => {
                if editor
                    .request_transition(action.clone(), self.project.dirty(self.engine.scene()))
                {
                    self.action(action)?;
                    editor.project_opened();
                }
                Ok(())
            }
            Action::Tool { name, args } if name == "editor_command" => {
                self.run_editor_command(editor, &args)?;
                Ok(())
            }
            Action::Tool { name, args } if name == "asset_preview" => {
                match self
                    .tool(&name, &args)
                    .and_then(|result| editor.accept_asset_preview(&result))
                {
                    Ok(()) => Ok(()),
                    Err(error) => {
                        editor.asset_preview_failed(format!("{error:#}"));
                        Err(error)
                    }
                }
            }
            action @ Action::Tool { .. } => {
                self.action(action)?;
                editor.source_saved(self.engine.scene(), &self.assets);
                Ok(())
            }
            action => self.action(action),
        }
    }
    pub fn request_close(&mut self) -> bool {
        let dirty = self.project.dirty(self.engine.scene());
        self.editor
            .as_mut()
            .is_none_or(|editor| editor.request_transition(Action::Exit, dirty))
    }
    fn create_project(
        &mut self,
        path: PathBuf,
        template: crate::templates::Template,
    ) -> Result<()> {
        ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
        let path = std::path::absolute(path)?;
        self.checkpoint()?;
        let path = crate::templates::create_isolated(&path, template)?;
        self.open(path)?;
        self.project.save(self.engine.scene())?;
        Ok(())
    }
    fn tool(&mut self, name: &str, args: &Value) -> Result<Value> {
        if name != "job_cancel" {
            self.poll_jobs();
        }
        if name != "task_cancel_validation" {
            self.poll_checks();
        }
        let outcome = self.tool_inner(name, args);
        if outcome.is_ok() && ["scene_save", "scene_save_as"].contains(&name) {
            self.jobs
                .note_saved(&self.project.path, self.engine.scene());
        }
        if outcome.is_ok() && ["scene_save", "scene_save_as"].contains(&name) {
            self.tasks
                .note_saved(&self.project.path, self.engine.scene());
        }
        self.refresh_assets()?;
        outcome
    }
    fn validate_history_assets(&self, redo: bool) -> Result<()> {
        if let Some(scene) = self.engine.history_scene(redo) {
            torutgen_assets::AssetLibrary::load(
                self.project.path.parent().unwrap(),
                &scene.assets,
                None,
            )?;
        }
        Ok(())
    }
    fn refresh_assets(&mut self) -> Result<()> {
        if self.asset_revision != self.engine.scene().revision {
            let assets = Arc::new(torutgen_assets::AssetLibrary::load(
                self.project.path.parent().unwrap(),
                &self.engine.scene().assets,
                Some(&self.assets),
            )?);
            self.assets = assets;
            self.asset_revision = self.engine.scene().revision;
            if let Some(r) = &mut self.renderer {
                r.set_assets(self.assets.clone());
            }
        }
        Ok(())
    }
    fn tool_inner(&mut self, name: &str, args: &Value) -> Result<Value> {
        protocol::validate(name, args)?;
        ensure!(
            !self.options.read_only || protocol::read_only(name) || name == "engine_shutdown",
            "PERMISSION_DENIED: server is read-only"
        );
        if self.runtime.active()
            && [
                "scene_apply",
                "scene_undo",
                "scene_redo",
                "scene_open",
                "scene_save_as",
                "recovery_restore",
            ]
            .contains(&name)
        {
            bail!("PLAY_MODE_ACTIVE: stop simulation before editing the source scene");
        }
        if name.starts_with("runtime_") && name != "runtime_status" {
            self.check_project(args)?;
        }
        if name.starts_with("runtime_")
            && !matches!(
                name,
                "runtime_status" | "runtime_play" | "runtime_input_map" | "runtime_verify_replay"
            )
        {
            self.runtime
                .check_session(serde_json::from_value(args["session_id"].clone())?)?;
        }
        if [
            "scene_apply",
            "scene_undo",
            "scene_redo",
            "scene_save",
            "scene_save_as",
            "scene_open",
            "editor_select",
            "editor_focus",
            "recovery_restore",
            "scene_checkpoint",
        ]
        .contains(&name)
        {
            self.check_project(args)?;
        }
        match name {
            "script_create" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision required")?;
                ensure!(base == self.engine.scene().revision, "REVISION_CONFLICT");
                let filename = args["filename"].as_str().context("filename required")?;
                let text = args["source"].as_str().context("source required")?;
                torutgen_runtime::validate_script(text)?;
                let root = self.project.path.parent().unwrap();
                fs::create_dir_all(root)?;
                ensure!(
                    !root.join(filename).exists(),
                    "FILE_EXISTS: choose a new script filename"
                );
                let record = torutgen_assets::new_script_record(
                    root,
                    filename,
                    text,
                    args["name"].as_str().context("name required")?.to_string(),
                    serde_json::from_value(args["license"].clone())?,
                )?;
                let command = Command::UpsertAsset {
                    asset: Box::new(record.clone()),
                };
                self.engine
                    .apply(base, std::slice::from_ref(&command), true)?;
                torutgen_assets::write_new_script(root, filename, text)?;
                self.engine.apply(base, &[command], false)?;
                Ok(
                    json!({"asset":record,"revision":self.engine.scene().revision,"source_created":true,"scene_saved":false}),
                )
            }
            "scene_context" => {
                self.check_project(args)?;
                let ids: Vec<Uuid> = serde_json::from_value(args["ids"].clone())?;
                let scene = self.engine.scene();
                let mut entities = Vec::new();
                let mut assets = BTreeMap::new();
                for id in ids {
                    let entity = scene.entities.get(&id).context("ENTITY_NOT_FOUND")?;
                    let mut ancestors = Vec::new();
                    let mut parent = entity.parent;
                    while let Some(id) = parent {
                        ancestors.push(id);
                        parent = scene.entities[&id].parent;
                    }
                    for id in [
                        entity.mesh_renderer.as_ref().and_then(|m| m.asset),
                        entity.behavior.as_ref().map(|b| b.script),
                    ]
                    .into_iter()
                    .flatten()
                    {
                        assets.insert(id, scene.assets[&id].clone());
                    }
                    let children: Vec<_> = scene
                        .entities
                        .values()
                        .filter(|e| e.parent == Some(id))
                        .map(|e| e.id)
                        .collect();
                    let (low, high) = scene.world_bounds(id)?;
                    entities.push(json!({"entity":entity,"ancestors":ancestors,"children":children,"world_matrix":scene.world_matrix(id)?.to_cols_array_2d(),"world_bounds":{"min":low.to_array(),"max":high.to_array()}}));
                }
                Ok(
                    json!({"project_id":scene.project_id,"revision":scene.revision,"entities":entities,"assets":assets,"component_schemas":torutgen_core::component_registry(),"runtime":self.runtime.status()}),
                )
            }
            "runtime_replay" => Ok(serde_json::to_value(self.runtime.replay_record()?)?),
            "runtime_verify_replay" => {
                let record: torutgen_runtime::Replay =
                    serde_json::from_value(args["replay"].clone())?;
                let replay =
                    Runtime::verify_replay(self.engine.scene(), self.assets.clone(), &record)?;
                Ok(
                    json!({"verified":true,"state_sha256":replay.state_hash()?,"runtime":replay.status()}),
                )
            }
            "script_update" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision required")?;
                ensure!(base == self.engine.scene().revision, "REVISION_CONFLICT");
                let id: Uuid = serde_json::from_value(args["asset_id"].clone())?;
                let old = self
                    .engine
                    .scene()
                    .assets
                    .get(&id)
                    .context("ASSET_NOT_FOUND")?
                    .clone();
                let text = args["source"].as_str().context("source required")?;
                torutgen_runtime::validate_script(text)?;
                let path = torutgen_assets::scoped_path(
                    self.project.path.parent().unwrap(),
                    &old.source_path,
                )?;
                let bytes = torutgen_assets::read_bounded(&path, 128 * 1024)?;
                ensure!(
                    args["expected_source_sha256"].as_str()
                        == Some(torutgen_assets::hash(&bytes).as_str()),
                    "SOURCE_CONFLICT: script changed externally; reimport before editing"
                );
                let record =
                    torutgen_assets::stage_script(self.project.path.parent().unwrap(), &old, text)?;
                let command = Command::UpsertAsset {
                    asset: Box::new(record),
                };
                self.engine
                    .apply(base, std::slice::from_ref(&command), true)?;
                torutgen_assets::atomic_write(&path, text.as_bytes())?;
                self.engine.apply(base, &[command], false)?;
                Ok(
                    json!({"revision":self.engine.scene().revision,"script_valid":true,"source_written":true,"scene_saved":false}),
                )
            }
            "project_build" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                ensure!(
                    args["base_revision"].as_u64() == Some(self.engine.scene().revision),
                    "REVISION_CONFLICT"
                );
                crate::build::export(
                    self.engine.scene(),
                    self.project.path.parent().unwrap(),
                    &self.options.output.join("builds"),
                    args["name"].as_str().context("name required")?,
                )
            }
            "scene_diff" => {
                self.check_project(args)?;
                self.engine.diff(
                    args["base_revision"]
                        .as_u64()
                        .context("base_revision required")?,
                )
            }
            "scene_query" => {
                let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(50) as usize;
                let tag = args.get("tag").and_then(Value::as_str);
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_lowercase();
                let matches: Vec<_> = self
                    .engine
                    .scene()
                    .entities
                    .values()
                    .filter(|e| {
                        e.name.to_lowercase().contains(&name)
                            && tag.is_none_or(|tag| {
                                e.user_data
                                    .as_ref()
                                    .is_some_and(|d| d.tags.iter().any(|t| t == tag))
                            })
                    })
                    .collect();
                Ok(
                    json!({"project_id":self.engine.scene().project_id,"revision":self.engine.scene().revision,"total":matches.len(),"offset":offset,"entities":matches.into_iter().skip(offset).take(limit).collect::<Vec<_>>()}),
                )
            }
            "script_templates" => Ok(json!({"templates":crate::script_templates::STARTERS})),
            "script_validate" => {
                torutgen_runtime::validate_script(
                    args["source"].as_str().context("source required")?,
                )?;
                Ok(
                    json!({"valid":true,"api":"fn tick(ctx) -> #{ state?, actions:[] }","max_operations":30000}),
                )
            }
            "project_create" => {
                self.check_project(args)?;
                ensure!(
                    args["base_revision"].as_u64() == Some(self.engine.scene().revision),
                    "REVISION_CONFLICT"
                );
                self.create_project(
                    self.scoped_file(args)?,
                    serde_json::from_value(args["template"].clone())?,
                )?;
                Ok(self.status())
            }
            "asset_preview" => self.asset_preview(args),
            "asset_import_async" => self.start_import(args, false),
            "asset_reimport_async" => self.start_import(args, true),
            "task_validate" => self.start_task_check(args),
            "task_cancel_validation" => self.cancel_task_check(args),
            "task_propose" => self.propose_task(args),
            "task_apply" => self.apply_proposal(args),
            "task_cancel" => self.cancel_proposal(args),
            "task_list" => Ok(json!({"tasks":self.task_views()})),
            "task_inspect" => self.inspect_task(args),
            "task_revert" => self.revert_task(args),
            "job_list" => Ok(
                json!({"jobs":self.jobs.list().into_iter().filter(|j|j.project_path==self.project.path&&j.project_id==self.engine.scene().project_id).collect::<Vec<_>>()}),
            ),
            "job_status" | "job_cancel" => {
                let id = serde_json::from_value(args["job_id"].clone())?;
                let view = self.jobs.get(id).context("JOB_NOT_FOUND")?;
                ensure!(
                    view.project_path == self.project.path
                        && view.project_id == self.engine.scene().project_id,
                    "JOB_PROJECT_CONFLICT: job belongs to another project path"
                );
                Ok(json!({"job":if name=="job_cancel"{self.jobs.cancel(id)?}else{view}}))
            }
            "asset_remove" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision required")?;
                let id = serde_json::from_value(args["asset_id"].clone())?;
                self.engine
                    .apply(base, &[Command::RemoveAsset { id }], false)?;
                Ok(json!({"revision":self.engine.scene().revision,"saved":false}))
            }
            "asset_list" => Ok(
                json!({"assets":self.engine.scene().assets,"revision":self.engine.scene().revision}),
            ),
            "asset_import" | "asset_reimport" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision required")?;
                ensure!(base == self.engine.scene().revision, "REVISION_CONFLICT");
                let (id, source, name, kind, license, revision) = if name == "asset_reimport" {
                    let id: Uuid = serde_json::from_value(args["asset_id"].clone())?;
                    let old = self
                        .engine
                        .scene()
                        .assets
                        .get(&id)
                        .context("ASSET_NOT_FOUND")?;
                    (
                        id,
                        old.source_path.clone(),
                        old.name.clone(),
                        old.kind,
                        old.license.clone(),
                        old.revision + 1,
                    )
                } else {
                    (
                        Uuid::new_v4(),
                        args["source"]
                            .as_str()
                            .context("source required")?
                            .to_string(),
                        args["name"].as_str().context("name required")?.to_string(),
                        args.get("kind")
                            .map(|v| serde_json::from_value(v.clone()))
                            .transpose()?
                            .unwrap_or(torutgen_assets::AssetKind::Model),
                        serde_json::from_value(args["license"].clone())?,
                        1,
                    )
                };
                let record = if kind == torutgen_assets::AssetKind::Model {
                    torutgen_assets::import_model(
                        self.project.path.parent().unwrap(),
                        &source,
                        id,
                        name,
                        license,
                        &torutgen_assets::ImportOptions::default(),
                        revision,
                    )?
                } else {
                    if kind == torutgen_assets::AssetKind::Script {
                        let bytes = torutgen_assets::read_bounded(
                            &torutgen_assets::scoped_path(
                                self.project.path.parent().unwrap(),
                                &source,
                            )?,
                            128 * 1024,
                        )?;
                        torutgen_runtime::validate_script(std::str::from_utf8(&bytes)?)?;
                    }
                    torutgen_assets::import_file(
                        self.project.path.parent().unwrap(),
                        &source,
                        id,
                        name,
                        kind,
                        license,
                        revision,
                    )?
                };
                self.engine.apply(
                    base,
                    &[Command::UpsertAsset {
                        asset: Box::new(record.clone()),
                    }],
                    false,
                )?;
                Ok(json!({"asset":record,"revision":self.engine.scene().revision,"saved":false}))
            }
            "asset_instantiate" => {
                self.check_project(args)?;
                ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision required")?;
                let id: Uuid = serde_json::from_value(args["asset_id"].clone())?;
                let record = self
                    .engine
                    .scene()
                    .assets
                    .get(&id)
                    .context("ASSET_NOT_FOUND")?;
                ensure!(
                    record.kind == torutgen_assets::AssetKind::Model,
                    "ASSET_KIND"
                );
                let entity: Uuid = serde_json::from_value(args["entity_id"].clone())?;
                let transform: Transform = args
                    .get("transform")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?
                    .unwrap_or_default();
                let parent: Option<Uuid> = args
                    .get("parent")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?
                    .flatten();
                let label = args
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or(&record.name)
                    .to_string();
                self.engine.apply(
                    base,
                    &[
                        Command::SpawnEntity {
                            id: entity,
                            name: label,
                            kind: torutgen_core::EntityKind::Cube,
                            parent,
                            transform,
                            color: [1.; 3],
                        },
                        Command::SetComponent {
                            id: entity,
                            component: torutgen_core::Component::MeshRenderer(
                                torutgen_core::MeshRenderer {
                                    asset: Some(id),
                                    ..Default::default()
                                },
                            ),
                        },
                    ],
                    false,
                )?;
                Ok(
                    json!({"entity_id":entity,"revision":self.engine.scene().revision,"saved":false}),
                )
            }
            "component_types" => Ok(
                json!({"schema_version":torutgen_core::SCHEMA_VERSION,"components":torutgen_core::component_registry()}),
            ),
            "runtime_status" => Ok(serde_json::to_value(self.runtime.status())?),
            "runtime_play" => {
                ensure!(
                    args["base_revision"].as_u64() == Some(self.engine.scene().revision),
                    "REVISION_CONFLICT: inspect scene before Play"
                );
                self.action(Action::Play)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_pause" => {
                self.action(Action::Pause)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_resume" => {
                self.action(Action::Resume)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_step" => {
                let count = args.get("ticks").and_then(Value::as_u64).unwrap_or(1) as u32;
                self.runtime
                    .step(self.runtime.status().session_id.unwrap(), count)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_stop" => {
                self.action(Action::Stop)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_restart" => {
                let id = self
                    .runtime
                    .restart(self.runtime.status().session_id.unwrap())?;
                Ok(json!({"session_id":id,"runtime":self.runtime.status()}))
            }
            "runtime_inspect" => Ok(serde_json::to_value(self.runtime.scene()?)?),
            "runtime_set_input" => {
                let input: InputState = serde_json::from_value(args["actions"].clone())?;
                self.runtime
                    .set_input(self.runtime.status().session_id.unwrap(), input)?;
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "runtime_input_map" => {
                if self.runtime.active() {
                    self.runtime.check_session(
                        serde_json::from_value(args["session_id"].clone())
                            .context("Active runtime requires session_id")?,
                    )?;
                }
                let map: InputMap = serde_json::from_value(args["input_map"].clone())?;
                self.runtime.set_input_map(map)?;
                self.input_buffer.clear();
                Ok(serde_json::to_value(self.runtime.status())?)
            }
            "engine_status" => Ok(self.status()),
            "scene_inspect" => Ok(serde_json::to_value(self.engine.scene())?),
            "scene_apply" => {
                let key = args
                    .get("idempotency_key")
                    .map(|v| v.as_str().context("idempotency_key must be a string"))
                    .transpose()?;
                if let Some(key) = key {
                    ensure!(
                        !key.is_empty() && key.len() <= 128,
                        "Invalid idempotency key"
                    );
                    if let Some((_, _, payload, result)) = self
                        .replay
                        .iter()
                        .find(|(p, k, _, _)| *p == self.engine.scene().project_id && k == key)
                    {
                        ensure!(
                            payload == args,
                            "IDEMPOTENCY_CONFLICT: key reused with different arguments"
                        );
                        return Ok(result.clone());
                    }
                }
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision must be unsigned")?;
                let commands: Vec<Command> = serde_json::from_value(args["commands"].clone())?;
                let dry = args
                    .get("dry_run")
                    .map(|v| v.as_bool().context("dry_run must be boolean"))
                    .transpose()?
                    .unwrap_or(false);
                let title = args["task_title"]
                    .as_str()
                    .unwrap_or("Sahne düzenlemesi")
                    .trim()
                    .to_string();
                ensure!(
                    !title.is_empty() && title.len() <= 160,
                    "TASK_TITLE: use 1..160 UTF-8 bytes"
                );
                let before = self.engine.scene().clone();
                let candidate = self.engine.apply(base, &commands, true)?;
                let changes = torutgen_core::scene_changes(&before, &candidate)?;
                // Load/validate referenced artifacts before committing any source changes.
                let library = Arc::new(torutgen_assets::AssetLibrary::load(
                    self.project.path.parent().unwrap(),
                    &candidate.assets,
                    Some(&self.assets),
                )?);
                let scene = self.engine.apply(base, &commands, dry)?;
                let task = if !dry && !changes.is_empty() {
                    Some(self.tasks.record(
                        title,
                        self.invocation_actor.clone(),
                        self.project.path.clone(),
                        &before,
                        &scene,
                        changes,
                    ))
                } else {
                    None
                };
                if !dry {
                    self.assets = library;
                    self.asset_revision = scene.revision;
                    if let Some(renderer) = &mut self.renderer {
                        renderer.set_assets(self.assets.clone());
                    }
                }
                let result = json!({"dry_run":dry,"scene":scene,"task":task,"saved":false});
                if let Some(key) = key
                    && !dry
                {
                    self.replay.push_back((
                        self.engine.scene().project_id,
                        key.into(),
                        args.clone(),
                        result.clone(),
                    ));
                    if self.replay.len() > 256 {
                        self.replay.pop_front();
                    }
                }
                Ok(result)
            }
            "scene_undo" | "scene_redo" => {
                self.validate_history_assets(name == "scene_redo")?;
                let base = args["base_revision"]
                    .as_u64()
                    .context("base_revision must be unsigned")?;
                let scene = if name == "scene_undo" {
                    self.engine.undo(base)?
                } else {
                    self.engine.redo(base)?
                };
                Ok(json!({"scene":scene,"saved":false}))
            }
            "scene_save" => {
                self.project.save(self.engine.scene())?;
                Ok(
                    json!({"saved":true,"path":self.project.path,"revision":self.engine.scene().revision}),
                )
            }
            "scene_open" => {
                self.open(self.scoped_file(args)?)?;
                Ok(self.status())
            }
            "scene_save_as" => {
                self.save_as(self.scoped_file(args)?)?;
                Ok(self.status())
            }
            "project_files" => {
                Ok(json!({"directory":self.project.path.parent(),"files":self.files()}))
            }
            "editor_preferences" => {
                self.check_project(args)?;
                let editor = self.editor.as_mut().context("GPU_REQUIRED")?;
                let max_fps = args
                    .get("max_fps")
                    .map(|value| -> Result<u32> {
                        u32::try_from(
                            value
                                .as_u64()
                                .context("FPS_LIMIT: expected unsigned integer")?,
                        )
                        .context("FPS_LIMIT: out of range")
                    })
                    .transpose()?;
                let scale = args["ui_scale"].as_f64().map(|v| v as f32);
                if let Some(scale) = scale {
                    ensure!(
                        scale.is_finite() && (1.0..=2.0).contains(&scale),
                        "UI_SCALE: use 1.0..2.0"
                    );
                }
                editor.set_presentation(args["vsync"].as_bool(), max_fps)?;
                editor.set_preferences(
                    args["ui_scale"].as_f64().map(|v| v as f32),
                    args["high_contrast"].as_bool(),
                    args["reduced_motion"].as_bool(),
                )?;
                Ok(editor.ui_status())
            }
            "editor_command" => {
                let mut editor = self.editor.take().context("GPU_REQUIRED")?;
                let result = self.run_editor_command(&mut editor, args);
                self.editor = Some(editor);
                result
            }
            "editor_inspect" => Ok(
                json!({"project_id":self.engine.scene().project_id,"revision":self.engine.scene().revision,"selection":self.selection,"primary":self.editor.as_ref().and_then(|e|e.primary),"clients":self.clients,"endpoint":self.endpoint,"can_undo":self.engine.can_undo(),"can_redo":self.engine.can_redo(),"viewport":self.editor.as_ref().map(|e|e.viewport_info()),"ui":self.editor.as_ref().map(|e|e.ui_status())}),
            ),
            "editor_select" => {
                let ids: BTreeSet<Uuid> = serde_json::from_value(args["ids"].clone())?;
                ensure!(
                    ids.iter()
                        .all(|id| self.engine.scene().entities.contains_key(id)),
                    "ENTITY_NOT_FOUND"
                );
                self.selection = ids;
                if let Some(e) = &mut self.editor {
                    e.set_selection(self.selection.clone());
                }
                Ok(json!({"selection":self.selection}))
            }
            "editor_focus" => {
                if self.runtime.active() {
                    let editor = self
                        .editor
                        .as_mut()
                        .context("GPU_REQUIRED: runtime scene focus needs Studio")?;
                    let camera = editor.focus_runtime_scene(self.runtime.scene()?)?;
                    return Ok(
                        json!({"camera":camera,"revision":self.engine.scene().revision,"view_only":true}),
                    );
                }
                self.action(Action::Focus)?;
                Ok(
                    json!({"camera":self.engine.scene().camera,"revision":self.engine.scene().revision}),
                )
            }
            "recovery_status" => Ok(
                json!({"available":self.project.recovery_available(),"warning":self.project.warning,"sidecar":self.project.recovery_path,"dirty":self.project.dirty(self.engine.scene()),"checkpoint":self.checkpoint}),
            ),
            "recovery_restore" => {
                self.action(Action::RestoreRecovery)?;
                Ok(serde_json::to_value(self.engine.scene())?)
            }
            "scene_checkpoint" => {
                self.checkpoint()?;
                Ok(
                    json!({"recovery_path":self.project.recovery_path,"revision":self.engine.scene().revision,"saved":false}),
                )
            }
            "viewport_capture" | "studio_capture" => {
                let filename = args
                    .get("name")
                    .map(|v| v.as_str().context("name must be a string"))
                    .transpose()?
                    .unwrap_or(if name == "studio_capture" {
                        "studio.png"
                    } else {
                        "viewport.png"
                    });
                ensure!(
                    filename.ends_with(".png")
                        && filename.len() <= 128
                        && filename
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)),
                    "Use a plain PNG filename"
                );
                let path = self.options.output.join(filename);
                if name == "studio_capture" {
                    ensure!(
                        self.draw(Some(&path))?,
                        "GPU surface unavailable; retry capture"
                    );
                } else {
                    let w = dimension(args, "width", 1280, 1)?;
                    let h = dimension(args, "height", 800, 1)?;
                    let view = display_scene(&self.engine, &self.runtime, self.editor.as_ref())?;
                    let renderer = self.renderer.as_mut().context("GPU_REQUIRED")?;
                    renderer.show_grid = self
                        .editor
                        .as_ref()
                        .is_none_or(|e| e.view_mode() == editor::ViewMode::Scene);
                    renderer.capture(&view, &path, w, h)?;
                }
                Ok(json!({"path":path,"revision":self.engine.scene().revision}))
            }
            "viewport_resize" => {
                let w = dimension(args, "width", 1600, 1000)?;
                let h = dimension(args, "height", 1000, 680)?;
                let _ = self
                    .window
                    .as_ref()
                    .context("GPU_REQUIRED")?
                    .request_inner_size(PhysicalSize::new(w, h));
                Ok(json!({"requested_size":[w,h],"completed":false}))
            }
            "engine_shutdown" => {
                if let Some(editor) = &mut self.editor {
                    editor.settings_save()?;
                }
                self.checkpoint()?;
                self.shutdown = true;
                Ok(
                    json!({"closing":true,"saved_automatically":false,"recovery_path":self.project.recovery_path}),
                )
            }
            _ => bail!("UNKNOWN_TOOL"),
        }
    }
    pub fn rpc(&mut self, request: Value, client: u64) -> Option<Value> {
        let id = request.get("id").cloned();
        if !request.is_object() || request["jsonrpc"] != "2.0" || !request["method"].is_string() {
            return Some(protocol::error(
                id.unwrap_or(Value::Null),
                -32600,
                "Invalid JSON-RPC request",
            ));
        }
        let id = id?;
        match request["method"].as_str().unwrap() {
            "initialize" => {
                if let Some(name) = request
                    .pointer("/params/clientInfo/name")
                    .and_then(Value::as_str)
                {
                    self.clients.insert(
                        client,
                        format!(
                            "{} #{client}",
                            name.chars()
                                .filter(|c| !c.is_control())
                                .take(80)
                                .collect::<String>()
                        ),
                    );
                }
                let requested = request
                    .pointer("/params/protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let version = if ["2025-11-25", "2025-06-18", "2024-11-05"].contains(&requested) {
                    requested
                } else {
                    "2025-11-25"
                };
                Some(protocol::success(
                    id,
                    json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"torutgen","version":env!("CARGO_PKG_VERSION")},"instructions":"Inspect project_id and revision before editing. scene_apply is atomic; scene_save explicitly persists. Closing the bridge leaves Studio running. scene_checkpoint writes recovery. No embedded model/provider required."}),
                ))
            }
            "ping" => Some(protocol::success(id, json!({}))),
            "tools/list" => Some(protocol::success(id, protocol::tools())),
            "tools/call" => {
                let name = request
                    .pointer("/params/name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let args = request
                    .pointer("/params/arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let actor = self
                    .clients
                    .get(&client)
                    .cloned()
                    .unwrap_or_else(|| format!("MCP #{client}"));
                let before_revision = self.engine.scene().revision;
                self.invocation_actor = actor.clone();
                let outcome = self.tool(name, &args);
                self.invocation_actor = "Studio".into();
                self.selection
                    .retain(|id| self.engine.scene().entities.contains_key(id));
                if let Some(editor) = &mut self.editor
                    && editor.selection != self.selection
                {
                    editor.set_selection(self.selection.clone());
                }
                let result = match outcome {
                    Ok(result) => {
                        if !protocol::read_only(name) {
                            self.log(
                                &actor,
                                format!("{name} · r{}", self.engine.scene().revision),
                                false,
                            );
                        }
                        let mut content = vec![json!({"type":"text","text":result.to_string()})];
                        if ["viewport_capture", "studio_capture", "asset_preview"].contains(&name)
                            && let Some(path) = result["path"].as_str()
                        {
                            match fs::read(path){Ok(bytes)=>content.push(json!({"type":"image","mimeType":"image/png","data":base64::engine::general_purpose::STANDARD.encode(bytes)})),Err(e)=>return Some(protocol::success(id,json!({"content":[{"type":"text","text":e.to_string()}],"isError":true})))}
                        }
                        json!({"content":content,"structuredContent":result,"isError":false})
                    }
                    Err(e) => {
                        self.log(&actor, format!("{name}: {e:#}"), true);
                        let message = format!("{e:#}");
                        let code = e
                            .chain()
                            .filter_map(|e| {
                                let s = e.to_string();
                                let prefix =
                                    s.split(|c: char| c == ':' || c.is_whitespace()).next()?;
                                (!prefix.is_empty()
                                    && prefix.bytes().all(|b| b.is_ascii_uppercase() || b == b'_'))
                                .then(|| prefix.to_string())
                            })
                            .last()
                            .unwrap_or("OPERATION_FAILED".into());
                        json!({"content":[{"type":"text","text":message}],"structuredContent":{"error":{"code":code,"message":message,"details":e.downcast_ref::<torutgen_runtime::ScriptDiagnostic>(),"tool":name,"project_id":self.engine.scene().project_id,"current_revision":self.engine.scene().revision,"retryable":matches!(code.as_str(),"REVISION_CONFLICT"|"PROJECT_CONFLICT"|"RUNTIME_SESSION_CONFLICT"),"source_unchanged_on_error":!matches!(name,"runtime_step"|"runtime_play"|"script_update")}},"isError":true})
                    }
                };
                if !protocol::read_only(name) || result["isError"] == true {
                    let entry = json!({"time_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(),"actor":actor,"tool":name,"project_id":self.engine.scene().project_id,"before_revision":before_revision,"after_revision":self.engine.scene().revision,"request_sha256":torutgen_assets::hash(&serde_json::to_vec(&args).unwrap_or_default()),"response_sha256":torutgen_assets::hash(&serde_json::to_vec(&result).unwrap_or_default()),"error":result.pointer("/structuredContent/error"),"success":result["isError"]==false});
                    self.append_audit(entry);
                }
                Some(protocol::success(id, result))
            }
            _ => Some(protocol::error(id, -32601, "Method not found")),
        }
    }
    fn append_audit(&mut self, entry: Value) {
        use std::io::Write;
        let audit = (|| -> Result<()> {
            let mut file = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.audit_path)?;
            writeln!(file, "{entry}")?;
            file.sync_data()?;
            Ok(())
        })();
        if let Err(error) = audit {
            self.audit_error = Some(format!("{error:#}"));
            self.log("Audit", format!("{error:#}"), true);
        }
    }
    pub fn advance_runtime(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.runtime_clock).as_secs_f64();
        self.runtime_clock = now;
        let focused = self.editor.as_ref().is_some_and(|e| e.accepts_game_input());
        if !focused {
            self.input_buffer.clear();
        }
        let keyboard = if focused {
            self.input_buffer.sample(self.runtime.input_map())
        } else {
            InputState::default()
        };
        self.runtime.set_keyboard(keyboard);
        match self.runtime.advance(elapsed) {
            Ok(ticks) => {
                if ticks > 0 {
                    self.input_buffer.consume_tick();
                }
            }
            Err(error) => self.log("Runtime", format!("{error:#}"), true),
        }
        for id in self.runtime.take_sounds() {
            if let Some(bytes) = self.assets.audio.get(&id) {
                self.audio.play(bytes.clone());
            }
        }
    }
    pub fn draw(&mut self, capture: Option<&Path>) -> Result<bool> {
        self.refresh_assets()?;
        let Some(mut editor) = self.editor.take() else {
            bail!("GPU_REQUIRED")
        };
        let result = (|| -> Result<bool> {
            let r = self.renderer.as_ref().context("GPU_REQUIRED")?;
            let info = Info {
                jobs: self
                    .jobs
                    .list()
                    .into_iter()
                    .filter(|j| {
                        j.project_path == self.project.path
                            && j.project_id == self.engine.scene().project_id
                    })
                    .collect(),
                source_revision: self.engine.scene().revision,
                source_camera: self.engine.scene().camera.clone(),
                tasks: self.task_views(),
                assets: self.assets.clone(),
                project: self.project.path.clone(),
                dirty: self.project.dirty(self.engine.scene()),
                recovery: self.project.recovery_available(),
                recovery_warning: self.project.warning.clone(),
                endpoint: self.endpoint.clone(),
                clients: self.clients.values().cloned().collect(),
                logs: self.logs.clone(),
                fps: self.fps,
                frame_ms: self.frame_ms.clone(),
                gpu: r.adapter_info.name.clone(),
                backend: format!("{:?}", r.adapter_info.backend),
                frames: r.frames,
                triangles: r.triangle_count(),
                can_undo: self.engine.can_undo(),
                can_redo: self.engine.can_redo(),
                files: self.files(),
                checkpoint: self.checkpoint.clone(),
                runtime: self.runtime.status(),
            };
            if editor.sync_runtime(
                self.runtime.state(),
                self.engine.scene(),
                &self.project.path,
            ) {
                self.selection = editor.selection.clone();
            }
            // UI edits/working copies inspect the canonical world, never a camera-baked render copy.
            // The viewport resolves its mode camera locally; final rendering does so after actions.
            let display = if self.runtime.active() {
                self.runtime.scene()?
            } else {
                self.engine.scene()
            };
            if let Some(renderer) = &mut self.renderer {
                renderer.set_vsync(editor.presentation().0);
            }
            let mut frame = editor.frame(self.window.as_ref().unwrap(), display, &info);
            self.selection = editor.selection.clone();
            let mut actions = std::mem::take(&mut frame.actions);
            actions.sort_by_key(|a| {
                !matches!(
                    a,
                    Action::Commands { .. }
                        | Action::InspectorCommit { .. }
                        | Action::InspectorBatch { .. }
                )
            });
            let mut edit_failed = false;
            for a in actions {
                if matches!(a, Action::Play) && edit_failed {
                    continue;
                }
                let before = self.engine.scene().revision;
                match self.editor_action(&mut editor, a) {
                    Ok(()) => {
                        if self.engine.scene().revision != before {
                            self.log(
                                "Studio",
                                format!("Sahne işlemi · r{}", self.engine.scene().revision),
                                false,
                            );
                        }
                    }
                    Err(e) => {
                        edit_failed = true;
                        editor.set_transition_error(format!("{e:#}"));
                        self.log("Studio", format!("{e:#}"), true);
                    }
                }
            }
            if editor.selection != self.selection {
                editor.set_selection(self.selection.clone());
            }
            let display = display_scene(&self.engine, &self.runtime, Some(&editor))?;
            let renderer = self.renderer.as_mut().unwrap();
            renderer.show_grid = editor.view_mode() == editor::ViewMode::Scene;
            if self.runtime.active() {
                frame.preview = None;
            }
            editor.render(renderer, &display, frame, capture)
        })();
        self.editor = Some(editor);
        result
    }
    pub fn close(&mut self) {
        if let Err(e) = self.checkpoint() {
            self.log("Studio", format!("Kurtarma kaydı başarısız: {e:#}"), true);
        }
        if let Some(e) = &mut self.editor {
            let _ = e.settings_save();
        }
    }
}
fn display_scene<'a>(
    engine: &'a Engine,
    runtime: &'a Runtime,
    editor: Option<&Editor>,
) -> Result<std::borrow::Cow<'a, torutgen_core::Scene>> {
    let scene = if runtime.active() {
        runtime.scene()?
    } else {
        engine.scene()
    };
    let mode = editor
        .map(|e| e.view_mode())
        .unwrap_or(if runtime.active() {
            editor::ViewMode::Game
        } else {
            editor::ViewMode::Scene
        });
    let camera = if mode == editor::ViewMode::Game {
        scene.game_camera()?
    } else {
        editor
            .and_then(|e| e.scene_view_camera())
            .unwrap_or_else(|| engine.scene().camera.clone())
    };
    if camera == scene.camera {
        Ok(std::borrow::Cow::Borrowed(scene))
    } else {
        let mut view = scene.clone();
        view.camera = camera;
        Ok(std::borrow::Cow::Owned(view))
    }
}

fn dimension(args: &Value, key: &str, default: u32, min: u32) -> Result<u32> {
    let n = match args.get(key) {
        Some(v) => v.as_u64().context("Dimensions must be unsigned integers")?,
        None => default as u64,
    };
    ensure!(
        (min as u64..=4096).contains(&n),
        "{key} must be {min}..4096"
    );
    Ok(n as u32)
}

/// Preflight the complete in-memory batch; no canonical scene, history or buffers are changed.
#[derive(Debug)]
struct SceneDraftBatch {
    changes: Vec<torutgen_core::Change>,
    acknowledgements: Vec<(Uuid, String)>,
}
fn stage_document_actions(
    scene: &torutgen_core::Scene,
    path: &Path,
    actions: &[Action],
) -> Result<SceneDraftBatch> {
    let mut staged = Engine::new(scene.clone())?;
    let mut acknowledgements = Vec::new();
    for action in actions {
        let next = match action {
            Action::Commands { commands, .. } => {
                Some(staged.apply(staged.scene().revision, commands, true)?)
            }
            Action::InspectorCommit {
                project_id,
                scope,
                original,
                edited,
                selection,
                targets,
                roots,
                document_hash,
            } => {
                ensure!(
                    *project_id == scene.project_id && *scope == editor::document_scope(path),
                    "PROJECT_CONFLICT"
                );
                let changes = editor::entity_changes(
                    staged.scene(),
                    original,
                    edited,
                    selection,
                    targets,
                    roots,
                )?;
                acknowledgements.push((edited.id, document_hash.clone()));
                Some(staged.apply_changes(staged.scene().revision, &changes, false, true)?)
            }
            _ => None,
        };
        if let Some(next) = next {
            staged = Engine::new(next)?;
        }
    }
    let changes = torutgen_core::scene_changes(scene, staged.scene())?;
    Ok(SceneDraftBatch {
        changes,
        acknowledgements,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_proposal_rechecks_dependencies_and_project_copy_scope() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let parent = Uuid::from_u128(200);
        let child = Uuid::from_u128(201);
        let proposal=t.0.tool("task_propose",&json!({"project_id":project,"base_revision":0,"title":"Parent and child","commands":[{"op":"spawn_entity","id":parent,"name":"Parent","kind":"empty"},{"op":"spawn_entity","id":child,"name":"Child","parent":parent}]})).unwrap()["task"]["id"].clone();
        let inspect =
            t.0.tool("task_inspect", &json!({"task_id":proposal}))
                .unwrap();
        assert_eq!(inspect["task"]["selectable_entity_ids"], json!([]));
        let changes = inspect["proposed_changes"].as_array().unwrap();
        let child_index = changes
            .iter()
            .position(|c| c["path"][1] == child.to_string())
            .unwrap();
        let before = t.0.engine.scene().clone();
        assert!(t.0.tool("task_apply",&json!({"project_id":project,"base_revision":0,"task_id":proposal,"selected_indices":[child_index]})).is_err());
        assert_eq!(t.0.engine.scene(), &before);
        t.0.action(Action::SaveAs(t.1.join("copy.scene.json")))
            .unwrap();
        assert_eq!(t.0.engine.scene().project_id, project);
        assert!(t.0.tool("task_apply",&json!({"project_id":project,"base_revision":0,"task_id":proposal,"selected_indices":[0,1]})).unwrap_err().to_string().contains("TASK_NOT_FOUND"));
    }
    fn wait_validation(app: &mut App, task: &Value) -> Value {
        let deadline = Instant::now() + std::time::Duration::from_secs(15);
        loop {
            let validation =
                app.tool("task_inspect", &json!({"task_id":task})).unwrap()["task"]["validation"]
                    .clone();
            if ["passed", "failed", "cancelled"]
                .contains(&validation["phase"].as_str().unwrap_or(""))
            {
                return validation;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
    #[test]
    fn task_check_executes_real_rhai_without_touching_live_play_source_disk_or_undo() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let id = torutgen_core::STARTER_CUBE;
        let script=t.0.tool("script_create",&json!({"project_id":project,"base_revision":0,"filename":"assets/test.rhai","name":"Test","source":"fn tick(ctx){#{actions:[#{op:\"rotate\",degrees:[0.0,60.0*ctx.dt,0.0]},#{op:\"game\",values:#{score:ctx.tick+1}}]}}","license":{"identifier":"LicenseRef-Test","attribution":"Local test","source_url":"local:test"}})).unwrap()["asset"]["id"].clone();
        let task=t.0.tool("scene_apply",&json!({"project_id":project,"base_revision":t.0.engine.scene().revision,"commands":[{"op":"set_component","id":id,"component":{"type":"behavior","data":{"script":script}}}]})).unwrap()["task"]["id"].clone();
        t.0.tool("scene_save", &json!({"project_id":project}))
            .unwrap();
        let disk = fs::read(&t.0.project.path).unwrap();
        let source = t.0.engine.scene().clone();
        let history = t.0.engine.history_scene(false).cloned();
        let session =
            t.0.tool(
                "runtime_play",
                &json!({"project_id":project,"base_revision":source.revision}),
            )
            .unwrap()["session_id"]
                .clone();
        t.0.tool(
            "runtime_pause",
            &json!({"project_id":project,"session_id":session}),
        )
        .unwrap();
        let live = serde_json::to_value(t.0.runtime.status()).unwrap();
        t.0.tool("task_validate",&json!({"project_id":project,"base_revision":source.revision,"task_id":task,"spec":{"steps":[{"ticks":60}],"assertions":[{"kind":"game_value","key":"score","value":60},{"kind":"transform_near","id":id,"field":"rotation","value":[0,60,0],"tolerance":0.001}]}})).unwrap();
        let report = wait_validation(&mut t.0, &task);
        assert_eq!(report["phase"], "passed");
        assert_eq!(report["verified_current"], true);
        assert_eq!(report["report"]["runtime_tick"], 60);
        assert_eq!(t.0.engine.scene(), &source);
        assert_eq!(t.0.engine.history_scene(false), history.as_ref());
        assert_eq!(fs::read(&t.0.project.path).unwrap(), disk);
        assert_eq!(serde_json::to_value(t.0.runtime.status()).unwrap(), live);
        t.0.tool(
            "runtime_stop",
            &json!({"project_id":project,"session_id":session}),
        )
        .unwrap();
        t.0.action(Action::Commands {
            base: source.revision,
            commands: vec![Command::Rename {
                id,
                name: "Later edit".into(),
            }],
        })
        .unwrap();
        let stale =
            t.0.tool("task_inspect", &json!({"task_id":task})).unwrap()["task"]["validation"]
                .clone();
        assert_eq!(stale["phase"], "passed");
        assert_eq!(stale["verified_current"], false);
        assert_eq!(stale["matches_current_source"], false);
    }
    #[test]
    fn task_checks_report_failed_assertions_and_reject_invalid_or_readonly_requests() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let id = torutgen_core::STARTER_CUBE;
        let task=t.0.tool("scene_apply",&json!({"project_id":project,"base_revision":0,"commands":[{"op":"rename","id":id,"name":"Checked"}]})).unwrap()["task"]["id"].clone();
        let before = t.0.engine.scene().clone();
        let args = json!({"project_id":project,"base_revision":before.revision,"task_id":task,"spec":{"steps":[{"ticks":1}],"assertions":[{"kind":"game_value","key":"score","value":99}]}});
        t.0.options.read_only = true;
        assert!(t.0.tool("task_validate", &args).is_err());
        t.0.options.read_only = false;
        let mut invalid = args.clone();
        invalid["spec"]["steps"] = json!([{"ticks":600},{"ticks":1}]);
        assert!(t.0.tool("task_validate", &invalid).is_err());
        t.0.tool("task_validate", &args).unwrap();
        let failed = wait_validation(&mut t.0, &task);
        assert_eq!(failed["phase"], "failed");
        assert_eq!(failed["verified_current"], false);
        assert_eq!(failed["report"]["assertions"][0]["actual"], 0);
        assert_eq!(t.0.engine.scene(), &before);
    }
    #[test]
    fn reopening_a_source_keeps_historical_proof_but_never_relabels_it_current() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let id = torutgen_core::STARTER_CUBE;
        let task=t.0.tool("scene_apply",&json!({"project_id":project,"base_revision":0,"commands":[{"op":"rename","id":id,"name":"Checked"}]})).unwrap()["task"]["id"].clone();
        t.0.tool("scene_save", &json!({"project_id":project}))
            .unwrap();
        t.0.tool("task_validate",&json!({"project_id":project,"base_revision":t.0.engine.scene().revision,"task_id":task,"spec":{"steps":[{"ticks":1}]}})).unwrap();
        assert_eq!(wait_validation(&mut t.0, &task)["verified_current"], true);
        t.0.open(t.0.project.path.clone()).unwrap();
        let view = t.0.tool("task_inspect", &json!({"task_id":task})).unwrap();
        assert_eq!(view["task"]["validation"]["phase"], "passed");
        assert_eq!(view["task"]["validation"]["verified_current"], false);
    }
    #[test]
    fn ten_field_proposal_selects_five_and_preserves_interleaved_human_transform() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let ids = (10..20).map(Uuid::from_u128).collect::<Vec<_>>();
        let spawn = ids
            .iter()
            .enumerate()
            .map(|(i, id)| json!({"op":"spawn_cube","id":id,"name":format!("Box {i}"),"color":[0.5,0.5,0.5]}))
            .collect::<Vec<_>>();
        t.0.tool(
            "scene_apply",
            &json!({"project_id":project,"base_revision":0,"commands":spawn}),
        )
        .unwrap();
        let before = t.0.engine.scene().clone();
        let rename = ids
            .iter()
            .enumerate()
            .map(|(i, id)| json!({"op":"rename","id":id,"name":format!("Proposed {i}")}))
            .collect::<Vec<_>>();
        let proposal=t.0.tool("task_propose",&json!({"project_id":project,"base_revision":before.revision,"title":"Ten reviewed names","commands":rename})).unwrap()["task"].clone();
        assert_eq!(t.0.engine.scene(), &before);
        assert_eq!(proposal["field_count"], 10);
        assert!(proposal["applied_revision"].is_null());
        let inspect =
            t.0.tool("task_inspect", &json!({"task_id":proposal["id"]}))
                .unwrap();
        let selected = inspect["proposed_changes"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                Uuid::parse_str(c["path"][1].as_str().unwrap())
                    .unwrap()
                    .as_u128()
                    .is_multiple_of(2)
            })
            .map(|(i, _)| i)
            .rev()
            .collect::<Vec<_>>();
        let mut transform = before.entities[&ids[0]].transform.clone();
        transform.position[0] = 7.;
        t.0.action(Action::Commands {
            base: before.revision,
            commands: vec![Command::SetTransform {
                id: ids[0],
                transform,
            }],
        })
        .unwrap();
        let revision = t.0.engine.scene().revision;
        let args = json!({"project_id":project,"task_id":proposal["id"],"base_revision":revision,"selected_indices":selected,"dry_run":true});
        t.0.tool("task_apply", &args).unwrap();
        assert_eq!(t.0.engine.scene().revision, revision);
        assert!(
            t.0.tool("task_inspect", &json!({"task_id":proposal["id"]}))
                .unwrap()["task"]["applied_revision"]
                .is_null()
        );
        let mut args = args;
        args["dry_run"] = false.into();
        let applied = t.0.tool("task_apply", &args).unwrap();
        assert_eq!(applied["task"]["field_count"], 5);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(
                t.0.engine.scene().entities[id].name,
                if i % 2 == 0 {
                    format!("Proposed {i}")
                } else {
                    format!("Box {i}")
                }
            );
        }
        assert_eq!(
            t.0.engine.scene().entities[&ids[0]].transform.position[0],
            7.
        );
        t.0.tool("scene_save", &json!({"project_id":project}))
            .unwrap();
        assert_eq!(
            t.0.tool("task_inspect", &json!({"task_id":proposal["id"]}))
                .unwrap()["task"]["saved"],
            true
        );
        t.0.tool("task_revert",&json!({"project_id":project,"task_id":proposal["id"],"base_revision":t.0.engine.scene().revision})).unwrap();
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(t.0.engine.scene().entities[id].name, format!("Box {i}"));
        }
        assert_eq!(
            t.0.engine.scene().entities[&ids[0]].transform.position[0],
            7.
        );
    }
    #[test]
    fn proposal_conflict_rejects_all_selected_fields_and_cancellation_preserves_source() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let id = torutgen_core::STARTER_CUBE;
        let proposal=t.0.tool("task_propose",&json!({"project_id":project,"base_revision":0,"title":"Review","commands":[{"op":"rename","id":id,"name":"Proposed"},{"op":"set_visible","id":id,"visible":false}]})).unwrap()["task"]["id"].clone();
        t.0.action(Action::Commands {
            base: 0,
            commands: vec![Command::Rename {
                id,
                name: "Human".into(),
            }],
        })
        .unwrap();
        let before = t.0.engine.scene().clone();
        let args = json!({"project_id":project,"base_revision":before.revision,"task_id":proposal,"selected_indices":[0,1]});
        assert!(
            t.0.tool("task_apply", &args)
                .unwrap_err()
                .to_string()
                .contains("TASK_CONFLICT")
        );
        assert_eq!(t.0.engine.scene(), &before);
        let mut invalid = args.clone();
        invalid["selected_indices"] = json!([0, 0]);
        assert!(t.0.tool("task_apply", &invalid).is_err());
        t.0.tool(
            "task_cancel",
            &json!({"project_id":project,"task_id":proposal}),
        )
        .unwrap();
        assert_eq!(t.0.engine.scene(), &before);
        assert!(
            t.0.tool("task_apply", &args)
                .unwrap_err()
                .to_string()
                .contains("PROPOSAL_NOT_PENDING")
        );
    }
    #[test]
    fn proposal_does_not_claim_or_reverse_an_already_matching_human_edit() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let id = torutgen_core::STARTER_CUBE;
        let proposal=t.0.tool("task_propose",&json!({"project_id":project,"base_revision":0,"title":"Review","commands":[{"op":"rename","id":id,"name":"Same result"}]})).unwrap()["task"]["id"].clone();
        t.0.action(Action::Commands {
            base: 0,
            commands: vec![Command::Rename {
                id,
                name: "Same result".into(),
            }],
        })
        .unwrap();
        let before = t.0.engine.scene().clone();
        let result=t.0.tool("task_apply",&json!({"project_id":project,"base_revision":before.revision,"task_id":proposal,"selected_indices":[0]})).unwrap();
        assert_eq!(result["task"]["field_count"], 0);
        assert_eq!(t.0.engine.scene(), &before);
        assert!(
            t.0.tool(
                "task_revert",
                &json!({"project_id":project,"base_revision":before.revision,"task_id":proposal})
            )
            .unwrap_err()
            .to_string()
            .contains("TASK_NOT_APPLIED")
        );
    }
    #[test]
    fn save_all_preflight_rejects_overlapping_drafts_without_partial_application() {
        let t = TestApp::new();
        let scene = t.0.engine.scene();
        let id = torutgen_core::STARTER_CUBE;
        let original = scene.entities[&id].clone();
        let mut edited = original.clone();
        edited.transform.position[0] = 3.;
        let entity = Action::InspectorCommit {
            project_id: scene.project_id,
            scope: editor::document_scope(&t.0.project.path),
            original: Box::new(original.clone()),
            edited: Box::new(edited),
            selection: BTreeSet::from([id]),
            targets: BTreeMap::from([(id, original.clone())]),
            roots: BTreeSet::from([id]),
            document_hash: "test".into(),
        };
        let mut transform = original.transform.clone();
        transform.position[0] = 9.;
        let component = Action::Commands {
            base: scene.revision,
            commands: vec![Command::SetTransform { id, transform }],
        };
        let before = scene.clone();
        let error =
            stage_document_actions(scene, &t.0.project.path, &[component, entity]).unwrap_err();
        assert!(error.to_string().contains("TASK_CONFLICT"));
        assert_eq!(t.0.engine.scene(), &before);
    }
    #[test]
    fn save_all_preflight_merges_unrelated_drafts_as_one_undo_step() {
        let mut t = TestApp::new();
        let scene = t.0.engine.scene();
        let id = torutgen_core::STARTER_CUBE;
        let original = scene.entities[&id].clone();
        let mut edited = original.clone();
        edited.name = "Inspector draft".into();
        let entity = Action::InspectorCommit {
            project_id: scene.project_id,
            scope: editor::document_scope(&t.0.project.path),
            original: Box::new(original.clone()),
            edited: Box::new(edited),
            selection: BTreeSet::from([id]),
            targets: BTreeMap::from([(id, original.clone())]),
            roots: BTreeSet::from([id]),
            document_hash: "test".into(),
        };
        let mut transform = original.transform.clone();
        transform.position[0] = 9.;
        let component = Action::Commands {
            base: scene.revision,
            commands: vec![Command::SetTransform { id, transform }],
        };
        let before = scene.clone();
        let SceneDraftBatch {
            changes,
            acknowledgements,
        } = stage_document_actions(scene, &t.0.project.path, &[component, entity]).unwrap();
        assert_eq!(t.0.engine.scene(), &before);
        assert_eq!(acknowledgements, vec![(id, "test".into())]);
        t.0.engine
            .apply_changes(before.revision, &changes, false, false)
            .unwrap();
        assert_eq!(t.0.engine.scene().entities[&id].name, "Inspector draft");
        assert_eq!(t.0.engine.scene().entities[&id].transform.position[0], 9.);
        t.0.engine.undo(t.0.engine.scene().revision).unwrap();
        assert_eq!(t.0.engine.scene().entities[&id], original);
    }
    struct TestApp(App, PathBuf);
    impl TestApp {
        fn new() -> Self {
            let d = std::env::temp_dir().join(format!("torutgen-app-{}", Uuid::new_v4()));
            Self(
                App::new(Options {
                    mcp: true,
                    headless: true,
                    backend: "auto".into(),
                    software: false,
                    output: d.clone(),
                    project: d.join("test.scene.json"),
                    endpoint: None,
                    connect: None,
                    exit_after: None,
                    read_only: false,
                    welcome: false,
                })
                .unwrap(),
                d,
            )
        }
    }
    impl Drop for TestApp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.1);
        }
    }
    #[test]
    fn named_task_reversal_preserves_human_edits_and_save_status() {
        let mut t = TestApp::new();
        let project = t.0.engine.scene().project_id;
        let task=t.0.tool("scene_apply",&json!({"project_id":project,"base_revision":0,"task_title":"AI taşıma","commands":[{"op":"set_transform","id":torutgen_core::STARTER_CUBE,"transform":{"position":[2,0,0]}}]})).unwrap()["task"]["id"].clone();
        t.0.action(Action::Commands {
            base: 1,
            commands: vec![Command::Rename {
                id: torutgen_core::STARTER_CUBE,
                name: "Human".into(),
            }],
        })
        .unwrap();
        let args = json!({"project_id":project,"base_revision":2,"task_id":task,"dry_run":true});
        t.0.tool("task_revert", &args).unwrap();
        assert_eq!(t.0.engine.scene().revision, 2);
        t.0.tool("scene_save", &json!({"project_id":project}))
            .unwrap();
        assert_eq!(
            t.0.tool("task_list", &json!({})).unwrap()["tasks"][0]["saved"],
            true
        );
        t.0.tool(
            "task_revert",
            &json!({"project_id":project,"base_revision":2,"task_id":task}),
        )
        .unwrap();
        assert_eq!(
            t.0.engine.scene().entities[&torutgen_core::STARTER_CUBE].name,
            "Human"
        );
        assert_eq!(
            t.0.engine.scene().entities[&torutgen_core::STARTER_CUBE]
                .transform
                .position,
            [0.; 3]
        );
        assert!(
            t.0.tool("task_inspect", &json!({"task_id":task})).unwrap()["changes"]
                .as_array()
                .unwrap()
                .len()
                == 1
        );
        assert!(
            t.0.tool(
                "task_revert",
                &json!({"project_id":project,"base_revision":3,"task_id":task})
            )
            .is_err()
        );
    }
    #[test]
    fn native_grant_copies_source_in_worker_and_audits_completion_once() {
        let mut t = TestApp::new();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/playable/harvest-run/assets/hazard.rhai")
            .canonicalize()
            .unwrap();
        let original = fs::read(&source).unwrap();
        let args = json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"source":source.to_string_lossy(),"name":"Selected behavior","kind":"script","license":{"identifier":"LicenseRef-Test","attribution":"Local engine test","source_url":"local:test"}});
        assert!(t.0.tool("asset_import_async", &args).is_err());
        assert!(t.0.engine.scene().assets.is_empty());
        let view =
            t.0.start_import_with_grant(&args, false, Some(source.clone()))
                .unwrap()["job"]
                .clone();
        let id = serde_json::from_value(view["id"].clone()).unwrap();
        for _ in 0..1000 {
            t.0.poll_jobs();
            if t.0.jobs.get(id).unwrap().phase.finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(t.0.jobs.get(id).unwrap().phase, crate::jobs::Phase::Applied);
        t.0.poll_jobs();
        let asset = t.0.engine.scene().assets.values().next().unwrap();
        assert!(asset.source_path.starts_with("assets/imports/"));
        assert_eq!(fs::read(t.1.join(&asset.source_path)).unwrap(), original);
        assert_eq!(fs::read(source).unwrap(), original);
        let audit = fs::read_to_string(&t.0.audit_path).unwrap();
        assert_eq!(
            audit
                .lines()
                .filter(|line| line.contains("background_job_completed"))
                .count(),
            1
        );
    }
    #[test]
    fn project_create_tool_returns_actual_isolated_path_and_preserves_old_scene() {
        let mut t = TestApp::new();
        t.0.action(Action::Save).unwrap();
        let old_path = t.0.project.path.clone();
        let old = fs::read(&old_path).unwrap();
        let project = t.0.engine.scene().project_id;
        let status=t.0.tool("project_create",&json!({"project_id":project,"base_revision":0,"filename":"Fresh.scene.json","template":"empty"})).unwrap();
        assert_eq!(t.0.project.path, t.1.join("Fresh/game.scene.json"));
        assert_eq!(
            status["project_path"],
            serde_json::to_value(&t.0.project.path).unwrap()
        );
        assert_ne!(t.0.engine.scene().project_id, project);
        assert_eq!(fs::read(old_path).unwrap(), old);
    }
    #[test]
    fn texture_preview_is_bounded_hash_checked_and_preserves_source_and_history() {
        let mut t = TestApp::new();
        image::RgbaImage::from_fn(32, 16, |x, y| {
            image::Rgba([(x * 7) as u8, (y * 13) as u8, 90, 255])
        })
        .save(t.1.join("tile.png"))
        .unwrap();
        let imported=t.0.tool("asset_import",&json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"source":"tile.png","name":"Tile","kind":"texture","license":{"identifier":"LicenseRef-Test","attribution":"Test image","source_url":"local:test"}})).unwrap();
        let id = imported["asset"]["id"].clone();
        let before = t.0.engine.scene().clone();
        let history = t.0.engine.history_scene(false).cloned();
        t.0.options.read_only = true;
        let args = json!({"project_id":before.project_id,"asset_id":id});
        let result = t.0.tool("asset_preview", &args).unwrap();
        let image = image::open(Path::new(result["path"].as_str().unwrap())).unwrap();
        assert!(image.width() <= 512 && image.height() <= 512);
        assert_eq!(t.0.engine.scene(), &before);
        assert_eq!(t.0.engine.history_scene(false), history.as_ref());
        let record = t.0.engine.scene().assets.values().next().unwrap();
        fs::write(t.1.join(&record.artifact_path), b"tampered").unwrap();
        assert!(t.0.tool("asset_preview", &args).is_err());
        assert_eq!(t.0.engine.scene(), &before);
    }
    #[test]
    fn handshake_and_discovery() {
        let mut t = TestApp::new();
        let r =
            t.0.rpc(json!({"jsonrpc":"2.0","id":1,"method":"initialize"}), 0)
                .unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "torutgen");
        assert_eq!(protocol::tools()["tools"].as_array().unwrap().len(), 62);
    }
    #[test]
    fn notifications_and_unknown_fields() {
        let mut t = TestApp::new();
        assert!(
            t.0.rpc(
                json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"engine_shutdown"}}),
                0
            )
            .is_none()
        );
        assert!(!t.0.shutdown);
        assert!(t.0.tool("scene_inspect", &json!({"typo":true})).is_err());
    }
    #[test]
    fn guard_revision_and_idempotent_retry() {
        let mut t = TestApp::new();
        let args = json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"idempotency_key":"txn-1","commands":[{"op":"rename","id":torutgen_core::STARTER_CUBE,"name":"AI Cube"}]});
        let r = t.0.tool("scene_apply", &args).unwrap();
        assert_eq!(r, t.0.tool("scene_apply", &args).unwrap());
        assert_eq!(t.0.engine.scene().revision, 1);
        let mut other = args.clone();
        other["idempotency_key"] = "txn-2".into();
        assert!(t.0.tool("scene_apply", &other).is_err());
        other["project_id"] = Uuid::new_v4().to_string().into();
        assert!(t.0.tool("scene_apply", &other).is_err());
        assert_eq!(t.0.engine.scene().revision, 1);
    }
    #[test]
    fn invalid_open_preserves_scene() {
        let mut t = TestApp::new();
        let before = t.0.engine.scene().clone();
        let p = t.1.join("bad.scene.json");
        fs::write(&p, b"bad").unwrap();
        assert!(t.0.open(p).is_err());
        assert_eq!(&before, t.0.engine.scene());
    }
    #[test]
    fn reopen_advances_revision_and_shared_history_accepts_ui_and_ai() {
        let mut t = TestApp::new();
        t.0.action(Action::Save).unwrap();
        let original = t.0.engine.scene().clone();
        t.0.action(Action::Commands {
            base: 0,
            commands: vec![Command::Rename {
                id: torutgen_core::STARTER_CUBE,
                name: "Human edit".into(),
            }],
        })
        .unwrap();
        t.0.tool(
            "scene_undo",
            &json!({"project_id":original.project_id,"base_revision":1}),
        )
        .unwrap();
        assert_eq!(t.0.engine.scene().entities, original.entities);
        let path = t.0.project.path.clone();
        t.0.open(path).unwrap();
        assert_eq!(t.0.engine.scene().revision, 3);
        assert!(t.0.tool("scene_apply",&json!({"project_id":original.project_id,"base_revision":0,"commands":[{"op":"delete","id":torutgen_core::STARTER_CUBE}]})).is_err());
    }
    #[test]
    fn save_roundtrip_scoped_paths() {
        let mut t = TestApp::new();
        t.0.action(Action::Save).unwrap();
        let (_, s) = Project::open(t.0.project.path.clone()).unwrap();
        assert_eq!(&s, t.0.engine.scene());
        assert!(
            t.0.scoped_file(&json!({"filename":"../escape.scene.json"}))
                .is_err()
        );
        assert!(t.0.save_as(t.0.project.path.clone()).is_err());
    }
    #[test]
    fn runtime_tools_isolate_source_and_reject_old_sessions() {
        let mut t = TestApp::new();
        let source = t.0.engine.scene().clone();
        let guard = json!({"project_id":source.project_id,"base_revision":source.revision});
        let started = t.0.tool("runtime_play", &guard).unwrap();
        let session = started["session_id"].clone();
        let args = json!({"project_id":source.project_id,"session_id":session});
        t.0.tool("runtime_pause", &args).unwrap();
        let mut step = args.clone();
        step["ticks"] = 60.into();
        t.0.tool("runtime_step", &step).unwrap();
        assert_eq!(t.0.runtime.status().tick, 60);
        assert_eq!(t.0.engine.scene(), &source);
        assert!(t.0.tool("scene_apply",&json!({"project_id":source.project_id,"base_revision":source.revision,"commands":[{"op":"delete","id":torutgen_core::STARTER_CUBE}]})).is_err());
        t.0.tool("runtime_stop", &args).unwrap();
        t.0.tool("runtime_play", &guard).unwrap();
        assert!(t.0.tool("runtime_stop", &args).is_err());
        assert_eq!(t.0.engine.scene(), &source);
    }
    #[test]
    fn script_error_has_machine_readable_source_position() {
        let mut t = TestApp::new();
        let response=t.0.rpc(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"script_validate","arguments":{"source":"fn tick(ctx) {"}}}),0).unwrap();
        let error = &response["result"]["structuredContent"]["error"];
        assert_eq!(error["code"], "SCRIPT_COMPILE");
        assert!(error["details"]["line"].as_u64().is_some_and(|n| n >= 1));
        assert!(error["details"]["column"].is_number());
        assert_eq!(error["current_revision"], 0);
    }
    #[test]
    fn ai_creates_a_behavior_from_text_and_never_replaces_an_existing_file() {
        let mut t = TestApp::new();
        let args = json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"filename":"assets/created.rhai","name":"Created","source":"fn tick(ctx){#{actions:[]}}","license":{"identifier":"LicenseRef-Test","attribution":"Test fixture","source_url":""}});
        let result = t.0.tool("script_create", &args).unwrap();
        assert_eq!(result["revision"], 1);
        let path = t.1.join("assets/created.rhai");
        let original = fs::read(&path).unwrap();
        assert_eq!(original, args["source"].as_str().unwrap().as_bytes());
        let mut retry = args.clone();
        retry["base_revision"] = 1.into();
        retry["source"] = "fn tick(ctx){#{actions:[#{op:\"visible\",value:false}]}}".into();
        assert!(t.0.tool("script_create", &retry).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(t.0.engine.scene().revision, 1);
        retry["filename"] = "../escaped.rhai".into();
        assert!(t.0.tool("script_create", &retry).is_err());
    }
    #[test]
    fn missing_history_asset_rejects_undo_without_consuming_it() {
        let mut t = TestApp::new();
        fs::write(t.1.join("rules.rhai"), "fn tick(ctx){#{actions:[]}}").unwrap();
        let guard = json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"source":"rules.rhai","name":"Rules","kind":"script","license":{"identifier":"LicenseRef-Test","attribution":"Test fixture","source_url":""}});
        let result = t.0.tool("asset_import", &guard).unwrap();
        let id = result["asset"]["id"].clone();
        let artifact = t.1.join(result["asset"]["artifact_path"].as_str().unwrap());
        t.0.tool(
            "asset_remove",
            &json!({"project_id":guard["project_id"],"base_revision":1,"asset_id":id}),
        )
        .unwrap();
        let before = t.0.engine.scene().clone();
        assert!(
            artifact
                .canonicalize()
                .unwrap()
                .starts_with(t.1.canonicalize().unwrap())
        );
        fs::remove_file(artifact).unwrap();
        assert!(
            t.0.tool(
                "scene_undo",
                &json!({"project_id":guard["project_id"],"base_revision":2})
            )
            .is_err()
        );
        assert_eq!(t.0.engine.scene(), &before);
        assert!(t.0.engine.can_undo());
    }
    fn queue_script(t: &mut TestApp) -> Uuid {
        fs::write(t.1.join("rules.rhai"), "fn tick(ctx){#{actions:[]}}").unwrap();
        let response=t.0.tool("asset_import_async",&json!({"project_id":t.0.engine.scene().project_id,"base_revision":t.0.engine.scene().revision,"source":"rules.rhai","name":"Rules","kind":"script","license":{"identifier":"LicenseRef-Test","attribution":"Local test","source_url":"local:test"}})).unwrap();
        serde_json::from_value(response["job"]["id"].clone()).unwrap()
    }
    fn finish_jobs(t: &mut TestApp) {
        for _ in 0..1000 {
            t.0.poll_jobs();
            if t.0.jobs.list().iter().all(|job| job.phase.finished()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("worker timeout")
    }
    #[test]
    fn background_import_commits_once_and_save_is_separate() {
        let mut t = TestApp::new();
        let id = queue_script(&mut t);
        assert_eq!(t.0.engine.scene().revision, 0);
        finish_jobs(&mut t);
        assert_eq!(t.0.jobs.get(id).unwrap().phase, crate::jobs::Phase::Applied);
        assert_eq!(t.0.engine.scene().assets.len(), 1);
        assert!(!t.0.jobs.get(id).unwrap().scene_saved);
        t.0.action(Action::Save).unwrap();
        assert!(t.0.jobs.get(id).unwrap().scene_saved);
        t.0.poll_jobs();
        assert_eq!(t.0.engine.scene().revision, 1);
    }
    #[test]
    fn background_import_does_not_overwrite_a_human_edit() {
        let mut t = TestApp::new();
        let id = queue_script(&mut t);
        t.0.engine
            .apply(
                0,
                &[Command::Rename {
                    id: torutgen_core::STARTER_CUBE,
                    name: "Human edit".into(),
                }],
                false,
            )
            .unwrap();
        finish_jobs(&mut t);
        assert_eq!(
            t.0.jobs.get(id).unwrap().phase,
            crate::jobs::Phase::Conflict
        );
        assert!(t.0.engine.scene().assets.is_empty());
        assert_eq!(
            t.0.engine.scene().entities[&torutgen_core::STARTER_CUBE].name,
            "Human edit"
        );
    }
    #[test]
    fn save_as_with_same_project_id_cannot_receive_an_old_import() {
        let mut t = TestApp::new();
        let id = queue_script(&mut t);
        t.0.save_as(t.1.join("copy.scene.json")).unwrap();
        finish_jobs(&mut t);
        assert_eq!(
            t.0.jobs.get(id).unwrap().phase,
            crate::jobs::Phase::Conflict
        );
        assert!(t.0.engine.scene().assets.is_empty());
    }
    #[test]
    fn imports_queued_at_same_revision_merge_their_resources() {
        let mut t = TestApp::new();
        fs::write(t.1.join("rules.rhai"), "fn tick(ctx){#{actions:[]}}").unwrap();
        let args = json!({"project_id":t.0.engine.scene().project_id,"base_revision":0,"source":"rules.rhai","name":"Rules","kind":"script","license":{"identifier":"LicenseRef-Test","attribution":"Local test","source_url":"local:test"}});
        // start_import is the same validated queue entry point, without polling a previous completion.
        t.0.start_import(&args, false).unwrap();
        t.0.start_import(&args, false).unwrap();
        finish_jobs(&mut t);
        assert!(
            t.0.jobs
                .list()
                .iter()
                .all(|job| job.phase == crate::jobs::Phase::Applied)
        );
        assert_eq!(t.0.engine.scene().assets.len(), 2);
        assert_eq!(t.0.assets.scripts.len(), 2);
        assert_eq!(t.0.assets.artifact_bytes.len(), 2);
    }
}
