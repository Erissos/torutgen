use anyhow::{Context, Result};
use egui::{Color32, Pos2, Rect, RichText, Sense, Vec2};
use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use torutgen_core::{
    Camera, Command, Component, ComponentType, Entity, EntityKind, Scene, Transform,
};
use torutgen_render::{RenderTarget, Renderer};
use torutgen_runtime::{State, Status};
use uuid::Uuid;
mod commands;
mod documents;
mod drag_drop;
mod entity_drafts;
pub(crate) use entity_drafts::entity_changes;
pub(crate) fn document_scope(path: &Path) -> String {
    documents::scope(path)
}
pub use commands::UiCommand;
mod gizmo;
mod hierarchy;
mod home;
mod inspector_components;
mod navigation;
mod preferences;
mod production;
mod tasks;
mod views;
mod workflow;
pub(crate) use views::Mode as ViewMode;
use winit::{event::WindowEvent, window::Window};

const ACCENT: Color32 = Color32::from_rgb(79, 163, 255);
const MUTED: Color32 = Color32::from_rgb(166, 169, 176);
const PANEL: Color32 = Color32::from_rgb(30, 31, 35);
const BORDER: Color32 = Color32::from_rgb(53, 55, 62);
#[derive(Clone)]
pub enum Action {
    UiCommand(UiCommand),
    ChooseImport,
    InspectorCommit {
        project_id: Uuid,
        scope: String,
        original: Box<Entity>,
        edited: Box<Entity>,
        selection: BTreeSet<Uuid>,
        document_hash: String,
        targets: BTreeMap<Uuid, Entity>,
        roots: BTreeSet<Uuid>,
    },
    Tool {
        name: String,
        args: serde_json::Value,
    },
    ImportSelected {
        path: PathBuf,
        args: serde_json::Value,
    },
    InspectorBatch {
        project_id: Uuid,
        scope: String,
        base: u64,
        changes: Vec<torutgen_core::Change>,
    },
    Commands {
        base: u64,
        commands: Vec<Command>,
    },
    Spawn(EntityKind),
    Delete,
    Duplicate,
    Undo,
    Redo,
    Save,
    SaveAll,
    SavePending,
    KeepPending,
    CancelPending,
    Exit,
    NewProject {
        path: PathBuf,
        template: crate::templates::Template,
    },
    Open(PathBuf),
    SaveAs(PathBuf),
    Clear,
    Focus,
    RestoreRecovery,
    Checkpoint,
    Play,
    Pause,
    Resume,
    Step,
    Stop,
}
#[derive(Clone)]
pub struct LogEntry {
    pub sequence: u64,
    pub actor: String,
    pub message: String,
    pub error: bool,
}
pub struct Info {
    pub jobs: Vec<crate::jobs::View>,
    pub tasks: Vec<crate::session::tasks::TaskView>,
    pub source_revision: u64,
    pub source_camera: Camera,
    pub assets: std::sync::Arc<torutgen_assets::AssetLibrary>,
    pub project: PathBuf,
    pub dirty: bool,
    pub recovery: bool,
    pub recovery_warning: Option<String>,
    pub endpoint: String,
    pub clients: Vec<String>,
    pub logs: Vec<LogEntry>,
    pub fps: f64,
    pub frame_ms: Vec<f64>,
    pub gpu: String,
    pub backend: String,
    pub frames: u64,
    pub triangles: u32,
    pub can_undo: bool,
    pub can_redo: bool,
    pub files: Vec<PathBuf>,
    pub checkpoint: String,
    pub runtime: Status,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    recent_projects: Vec<PathBuf>,
    ui_scale: f32,
    high_contrast: bool,
    reduced_motion: bool,
    vsync: bool,
    max_fps: u32,
    hierarchy: bool,
    inspector: bool,
    bottom: bool,
    left_width: f32,
    right_width: f32,
    bottom_height: f32,
    tab: usize,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            recent_projects: Vec::new(),
            ui_scale: 1.,
            high_contrast: false,
            reduced_motion: false,
            vsync: true,
            max_fps: 0,
            hierarchy: true,
            inspector: true,
            bottom: true,
            left_width: 236.,
            right_width: 292.,
            bottom_height: 190.,
            tab: 0,
        }
    }
}
struct Draft {
    selection: BTreeSet<Uuid>,
    targets: BTreeMap<Uuid, Entity>,
    roots: BTreeSet<Uuid>,
    base: u64,
    original: Entity,
    edited: Entity,
}
struct Orbit {
    base: u64,
    camera: Camera,
}
pub struct Frame {
    pub output: egui::FullOutput,
    pub actions: Vec<Action>,
    pub preview: Option<Scene>,
    pub viewport_size: [u32; 2],
}
pub struct Editor {
    views: views::State,
    task_panel: tasks::Panel,
    picker: crate::picker::Picker,
    home_open: bool,
    preferences_open: bool,
    compact_sidebar: usize,
    first_frame: bool,
    in_runtime: bool,
    production: production::State,
    hierarchy: hierarchy::Hierarchy,
    components_panel: inspector_components::Panel,
    pub context: egui::Context,
    input: egui_winit::State,
    gpu: egui_wgpu::Renderer,
    target: RenderTarget,
    texture_id: egui::TextureId,
    pub viewport: Rect,
    viewport_visible: bool,
    play_sidebar: Option<usize>,
    pub selection: BTreeSet<Uuid>,
    pub primary: Option<Uuid>,
    pub game_focus: bool,
    cursor: Option<Pos2>,
    reset_panel_sizes: bool,
    layout: Layout,
    focus_layout: Option<Layout>,
    settings_path: PathBuf,
    settings_bytes: Vec<u8>,
    draft: Option<Draft>,
    gizmo: Option<gizmo::Drag>,
    transform_mode: gizmo::Mode,
    transform_local: bool,
    transform_snap: bool,
    orbit: Option<Orbit>,
    filter: String,
    console_filter: String,
    palette: bool,
    palette_filter: String,
    file_dialog: Option<bool>,
    file_path: String,
    project_dir: PathBuf,
    pending_transition: Option<Action>,
    transition_error: Option<String>,
}
impl Editor {
    pub fn open_home(&mut self) {
        self.home_open = true;
        self.first_frame = false;
    }
    pub fn viewport_info(&self) -> serde_json::Value {
        let ppp = self.context.pixels_per_point();
        let rect = self.viewport_visible.then_some({
            [
                self.viewport.min.x * ppp,
                self.viewport.min.y * ppp,
                self.viewport.max.x * ppp,
                self.viewport.max.y * ppp,
            ]
        });
        serde_json::json!({"visible":self.viewport_visible,"physical_rect":rect,"render_size":[self.target.width,self.target.height],"pixels_per_point":ppp,"mode":self.views.mode,"camera":self.views.rendered_camera})
    }
    pub fn new(window: &Window, renderer: &Renderer, settings_path: PathBuf) -> Self {
        let context = egui::Context::default();
        preferences::configure(&context, false, false);
        let input = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(renderer.device().limits().max_texture_dimension_2d as usize),
        );
        let mut gpu = egui_wgpu::Renderer::new(
            renderer.device(),
            renderer.format(),
            egui_wgpu::RendererOptions {
                dithering: false,
                ..Default::default()
            },
        );
        let target = renderer.target(640, 480);
        let texture_id =
            gpu.register_native_texture(renderer.device(), &target.display_view, wgpu_filter());
        let settings_bytes = std::fs::read(&settings_path).unwrap_or_default();
        let mut layout: Layout = serde_json::from_slice(&settings_bytes).unwrap_or_default();
        if !layout.ui_scale.is_finite() {
            layout.ui_scale = 1.;
        }
        layout.ui_scale = layout.ui_scale.clamp(1., 2.);
        if layout.max_fps != 0 && !(15..=1000).contains(&layout.max_fps) {
            layout.max_fps = 0;
        }
        context.set_zoom_factor(layout.ui_scale);
        preferences::configure(&context, layout.high_contrast, layout.reduced_motion);
        Self {
            views: Default::default(),
            task_panel: Default::default(),
            picker: crate::picker::Picker::with_owner(window_owner(window)),
            home_open: false,
            preferences_open: false,
            compact_sidebar: 0,
            first_frame: true,
            in_runtime: false,
            hierarchy: Default::default(),
            components_panel: Default::default(),
            production: production::State::with_documents(
                settings_path.parent().unwrap_or(Path::new(".")),
            ),
            context,
            input,
            gpu,
            target,
            texture_id,
            viewport: Rect::NOTHING,
            viewport_visible: false,
            play_sidebar: None,
            selection: BTreeSet::from([torutgen_core::STARTER_CUBE]),
            primary: Some(torutgen_core::STARTER_CUBE),
            game_focus: false,
            cursor: None,
            reset_panel_sizes: false,
            layout,
            focus_layout: None,
            settings_path,
            settings_bytes,
            draft: None,
            gizmo: None,
            transform_mode: gizmo::Mode::Move,
            transform_local: false,
            transform_snap: false,
            orbit: None,
            filter: String::new(),
            console_filter: String::new(),
            palette: false,
            palette_filter: String::new(),
            file_dialog: None,
            file_path: String::new(),
            project_dir: PathBuf::new(),
            pending_transition: None,
            transition_error: None,
        }
    }
    pub fn on_event(&mut self, window: &Window, event: &WindowEvent) {
        let _ = self.input.on_window_event(window, event);
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some(
                    Pos2::new(position.x as f32, position.y as f32)
                        / self.context.pixels_per_point(),
                )
            }
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Pressed,
                ..
            } if self.cursor.is_none_or(|p| !self.viewport.contains(p)) => self.game_focus = false,
            WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.physical_key
                        == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape) =>
            {
                self.game_focus = false
            }
            _ => (),
        }
        if matches!(event, WindowEvent::Focused(false)) {
            self.orbit = None;
            self.gizmo = None;
            egui::DragAndDrop::clear_payload(&self.context);
        }
        if let WindowEvent::DroppedFile(path) = event {
            self.production
                .set_selected_file(path.clone(), &self.project_dir);
            self.run_command(UiCommand::ShowAssets);
        }
    }
    pub fn reset_draft(&mut self) {
        self.draft = None;
        self.gizmo = None;
        self.orbit = None;
    }
    pub fn set_selection(&mut self, ids: BTreeSet<Uuid>) {
        if let Err(error) = self.remember_entity() {
            self.transition_error = Some(format!("{error:#}"));
            return;
        }
        self.primary = ids.iter().next().copied();
        self.selection = ids;
        self.hierarchy.reveal = true;
        self.reset_draft();
    }
    pub fn settings_save(&mut self) -> Result<()> {
        self.remember_entity()?;
        self.production.remember()?;
        self.production.documents.flush()?;
        let mut layout = self.focus_layout.as_ref().unwrap_or(&self.layout).clone();
        layout.recent_projects = self.layout.recent_projects.clone();
        let bytes = serde_json::to_vec_pretty(&layout)?;
        if bytes != self.settings_bytes {
            crate::project::atomic_write(&self.settings_path, &bytes)?;
            self.settings_bytes = bytes;
        }
        Ok(())
    }
    pub fn frame(&mut self, window: &Window, scene: &Scene, info: &Info) -> Frame {
        if self.first_frame {
            self.home_open = !info.project.is_file();
            self.first_frame = false;
        }
        if let Err(error) = self.remember_entity() {
            self.transition_error = Some(format!("{error:#}"));
        }
        let active = info.runtime.state != State::Stopped;
        if self.in_runtime != active
            || active
            || self.production.scope != documents::scope(&info.project)
        {
            self.draft = None;
        }
        self.in_runtime = active;
        self.production
            .change_project(&info.project, scene.project_id);
        self.selection.retain(|id| scene.entities.contains_key(id));
        if self.primary.is_none_or(|id| !self.selection.contains(&id)) {
            self.primary = self.selection.iter().next().copied();
        }
        self.project_dir = info
            .project
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let input = self.input.take_egui_input(window);
        let context = self.context.clone();
        let mut actions = Vec::new();
        self.poll_picker(&mut actions);
        if info.project.is_file() && self.layout.recent_projects.first() != Some(&info.project) {
            self.layout.recent_projects.retain(|p| p != &info.project);
            self.layout.recent_projects.insert(0, info.project.clone());
            self.layout.recent_projects.truncate(12);
        }
        self.viewport_visible = false;
        let output = context.run_ui(input, |ui| self.layout(ui, scene, info, &mut actions));
        if let Err(error) = self.remember_entity() {
            self.transition_error = Some(format!("{error:#}"));
        }
        if let Err(error) = self.production.remember() {
            self.production.message = format!("{error:#}");
        }
        self.input
            .handle_platform_output(window, output.platform_output.clone());
        let ppp = output.pixels_per_point;
        let viewport_size = if self.viewport_visible {
            [
                (self.viewport.width() * ppp).round().clamp(1., 4096.) as u32,
                (self.viewport.height() * ppp).round().clamp(1., 4096.) as u32,
            ]
        } else {
            [1, 1]
        };
        Frame {
            output,
            actions,
            preview: self.preview(scene),
            viewport_size,
        }
    }
    fn layout(
        &mut self,
        root: &mut egui::Ui,
        scene: &Scene,
        info: &Info,
        actions: &mut Vec<Action>,
    ) {
        self.viewport_visible = false;
        let ctx = root.ctx().clone();
        let active = info.runtime.state != State::Stopped;
        let compact = ctx.content_rect().width() < 760.;
        if !self.home_open
            && !self.preferences_open
            && !self.palette
            && !self.picker.busy
            && self.file_dialog.is_none()
            && self.pending_transition.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F5))
        {
            actions.push(if active { Action::Stop } else { Action::Play });
        }
        if !self.home_open
            && !self.preferences_open
            && self.pending_transition.is_none()
            && !self.picker.busy
        {
            if ctx.input_mut(|i| {
                i.consume_key(
                    egui::Modifiers {
                        shift: true,
                        ..egui::Modifiers::COMMAND
                    },
                    egui::Key::S,
                )
            }) {
                self.choose_file(crate::picker::Purpose::SaveAs, &info.project);
            } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) {
                actions.push(Action::SaveAll);
            }
        }
        if !self.home_open
            && self.pending_transition.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11))
        {
            self.run_command(UiCommand::ToggleFocus);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::P)) {
            self.palette = !self.palette;
        }
        if !active
            && self.views.mode == views::Mode::Scene
            && !self.home_open
            && self.pending_transition.is_none()
            && !self.preferences_open
            && !self.production.preview_overlay_open()
            && !ctx.egui_wants_keyboard_input()
        {
            if self.gizmo.is_none() {
                for (key, mode) in [
                    (egui::Key::W, gizmo::Mode::Move),
                    (egui::Key::E, gizmo::Mode::Rotate),
                    (egui::Key::R, gizmo::Mode::Scale),
                ] {
                    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                        self.transform_mode = mode;
                    }
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                actions.push(Action::Undo);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)) {
                actions.push(Action::Redo);
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
                actions.push(Action::Duplicate);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Delete)) {
                actions.push(Action::Delete);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F)) {
                actions.push(Action::Focus);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.selection.clear();
                self.primary = None;
                self.reset_draft();
            }
        }
        if active
            && self.views.mode == views::Mode::Scene
            && !self.home_open
            && !self.preferences_open
            && !self.palette
            && self.pending_transition.is_none()
            && !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F))
        {
            actions.push(Action::Focus);
        }
        egui::Panel::top("studio-header")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(24, 25, 29))
                    .inner_margin(egui::Margin::symmetric(14, 8)),
            )
            .show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if !compact {
                        ui.label(RichText::new("TÖRÜTGEN").size(19.).strong().color(ACCENT));
                    }
                    if !compact {
                        ui.label(RichText::new("STUDIO").size(11.).color(MUTED));
                    }
                    if ui.button("Başlangıç").clicked() {
                        self.home_open = true;
                    }
                    ui.add_space(16.);
                    egui::MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("Dosya", |ui| {
                            if ui.button("Başlangıç / yeni proje...").clicked() {
                                self.home_open = true;
                                ui.close();
                            }
                            if ui.button("Sahneyi temizle").clicked() {
                                actions.push(Action::Clear);
                                ui.close();
                            }
                            if ui.button("Proje aç...").clicked() {
                                self.choose_file(crate::picker::Purpose::Open, &info.project);
                                ui.close();
                            }
                            if ui.button("Yalnız sahneyi kaydet").clicked() {
                                actions.push(Action::Save);
                                ui.close();
                            }
                            if ui.button("Tümünü kaydet   Ctrl+S").clicked() {
                                actions.push(Action::SaveAll);
                                ui.close();
                            }
                            if ui.button("Farklı kaydet...").clicked() {
                                self.choose_file(crate::picker::Purpose::SaveAs, &info.project);
                                ui.close();
                            }
                            if ui.button("Dosya yolunu elle gir...").clicked() {
                                self.file_dialog = Some(false);
                                self.file_path = info.project.to_string_lossy().into_owned();
                                ui.close();
                            }
                        });
                        ui.menu_button("Düzenle", |ui| {
                            if ui
                                .add_enabled(info.can_undo, egui::Button::new("Geri al     Ctrl+Z"))
                                .clicked()
                            {
                                actions.push(Action::Undo);
                                ui.close();
                            }
                            if ui
                                .add_enabled(info.can_redo, egui::Button::new("Yeniden yap Ctrl+Y"))
                                .clicked()
                            {
                                actions.push(Action::Redo);
                                ui.close();
                            }
                            if ui.button("Seçileni çoğalt  Ctrl+D").clicked() {
                                actions.push(Action::Duplicate);
                                ui.close();
                            }
                            if ui.button("Seçileni sil     Delete").clicked() {
                                actions.push(Action::Delete);
                                ui.close();
                            }
                        });
                        ui.menu_button("Görünüm", |ui| {
                            for (command, label) in
                                commands::COMMANDS.iter().filter(|(_, label)| {
                                    label.starts_with("Yerleşim") || label.starts_with("Görünüm")
                                })
                            {
                                if ui.button(*label).clicked() {
                                    actions.push(Action::UiCommand(*command));
                                    ui.close();
                                }
                            }

                            ui.checkbox(&mut self.layout.hierarchy, "Hiyerarşi");
                            ui.checkbox(&mut self.layout.inspector, "Özellikler");
                            ui.checkbox(&mut self.layout.bottom, "Alt paneller");
                            if ui.button("Yerleşimi sıfırla").clicked() {
                                actions.push(Action::UiCommand(UiCommand::ResetLayout));
                                ui.close();
                            }
                            if ui.button("Komut paleti  Ctrl+P").clicked() {
                                self.palette = true;
                                ui.close();
                            }
                        });
                    });
                    if !compact {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let clients = info.clients.len();
                            ui.label(
                                RichText::new(if clients > 0 {
                                    format!("●  {clients} AI bağlantısı")
                                } else {
                                    "●  Yerel çalışma".into()
                                })
                                .color(if clients > 0 {
                                    ACCENT
                                } else {
                                    MUTED
                                }),
                            );
                            ui.separator();
                            ui.label(
                                RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                    .small()
                                    .color(MUTED),
                            );
                        });
                    }
                });
                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    if !(compact && active) {
                        if compact {
                            ui.menu_button("+ Nesne", |ui| {
                                for (label, kind) in [
                                    ("Küp", EntityKind::Cube),
                                    ("Küre", EntityKind::Sphere),
                                    ("Düzlem", EntityKind::Plane),
                                    ("Grup", EntityKind::Empty),
                                ] {
                                    if ui.add_enabled(!active, egui::Button::new(label)).clicked() {
                                        actions.push(Action::Spawn(kind));
                                        ui.close();
                                    }
                                }
                            });
                        } else {
                            for (label, kind) in [
                                ("+ Küp", EntityKind::Cube),
                                ("+ Küre", EntityKind::Sphere),
                                ("+ Düzlem", EntityKind::Plane),
                                ("+ Grup", EntityKind::Empty),
                            ] {
                                if ui.add_enabled(!active, egui::Button::new(label)).clicked() {
                                    actions.push(Action::Spawn(kind));
                                }
                            }
                        }
                        ui.separator();
                        if ui
                            .add_enabled(!active && info.can_undo, egui::Button::new("Geri al"))
                            .clicked()
                        {
                            actions.push(Action::Undo);
                        }
                        if ui
                            .add_enabled(!active && info.can_redo, egui::Button::new("Yinele"))
                            .clicked()
                        {
                            actions.push(Action::Redo);
                        }
                        ui.separator();
                        if ui
                        .button(
                            RichText::new(if compact {
                                "Kaydet"
                            } else {
                                "Kaydet · Ctrl+S"
                            })
                            .color(ACCENT),
                        )
                        .on_hover_text(
                            "Bileşen ve davranış taslaklarını, ardından sahneyi kaydet · Ctrl+S",
                        )
                        .clicked()
                    {
                        actions.push(Action::SaveAll);
                    }
                        ui.separator();
                        if ui
                            .add_enabled(
                                !active,
                                egui::Button::new(if compact { "Oyna" } else { "Play  F5" }),
                            )
                            .clicked()
                        {
                            actions.push(Action::Play);
                        }
                    }
                    if active {
                        if ui
                            .add_enabled(
                                active,
                                egui::Button::new(if info.runtime.state == State::Paused {
                                    "Devam"
                                } else {
                                    "Duraklat"
                                }),
                            )
                            .clicked()
                        {
                            actions.push(if info.runtime.state == State::Paused {
                                Action::Resume
                            } else {
                                Action::Pause
                            });
                        }
                        if ui
                            .add_enabled(
                                info.runtime.state == State::Paused,
                                egui::Button::new("Adım"),
                            )
                            .clicked()
                        {
                            actions.push(Action::Step);
                        }
                        if ui.add_enabled(active, egui::Button::new("Stop")).clicked() {
                            actions.push(Action::Stop);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(if info.dirty {
                            "Sahne: kaydedilmedi"
                        } else {
                            "Sahne: diske kaydedildi"
                        })
                        .color(if info.dirty {
                            Color32::from_rgb(237, 183, 91)
                        } else {
                            MUTED
                        }),
                    );
                    let copies = self
                        .production
                        .documents
                        .dirty_count(&self.production.scope, self.production.project_id);
                    if copies > 0 {
                        ui.colored_label(
                            Color32::from_rgb(248, 201, 110),
                            format!("{copies} çalışma kopyası · kaydedilmedi"),
                        );
                    }
                    let folder = info
                        .project
                        .parent()
                        .and_then(|p| p.file_name())
                        .unwrap_or_default()
                        .to_string_lossy();
                    ui.add(
                        egui::Label::new(format!(
                            "{folder} / {}",
                            info.project
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                        ))
                        .truncate(),
                    )
                    .on_hover_text(info.project.display().to_string());
                });
            });
        if self.pending_transition.is_none() && !self.home_open && self.transition_error.is_some() {
            egui::Panel::top("operation-notice").show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        Color32::from_rgb(255, 177, 160),
                        self.transition_error.as_deref().unwrap_or(""),
                    );
                    if ui.button("Bildirimi kapat").clicked() {
                        self.transition_error = None;
                    }
                    if ui.button("Konsolda göster").clicked() {
                        self.layout.bottom = true;
                        self.layout.tab = 1;
                    }
                });
            });
        }
        if active {
            egui::Panel::top("runtime-status").show(root, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        ACCENT,
                        if compact {
                            format!(
                                "PLAY · {} · {} adım",
                                if info.runtime.state == State::Paused {
                                    "Duraklatıldı"
                                } else {
                                    "Çalışıyor"
                                },
                                info.runtime.tick
                            )
                        } else {
                            format!(
                                "PLAY · {} · {} adım · {:.2}s · {} Hz",
                                if info.runtime.state == State::Paused {
                                    "Duraklatıldı"
                                } else {
                                    "Çalışıyor"
                                },
                                info.runtime.tick,
                                info.runtime.simulated_seconds,
                                info.runtime.fixed_hz
                            )
                        },
                    );
                    ui.label(if info.runtime.state == State::Paused {
                        "Devam / Adım"
                    } else if self.views.mode == views::Mode::Scene {
                        "Sahne incelemesi · oyun girdisi kapalı"
                    } else if self.game_focus {
                        "WASD · Space · R · Esc: girdiyi bırak"
                    } else {
                        "Oyun alanına tıklayın"
                    });
                    ui.label("Kaynak korunur");
                });
            });
        }
        egui::Panel::bottom("studio-status")
            .exact_size(26.)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(24, 25, 29))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} nesne  |  {} seçili  |  r{}",
                            scene.entities.len(),
                            self.selection.len(),
                            scene.revision
                        ))
                        .small()
                        .color(MUTED),
                    );
                    if compact {
                        ui.label(RichText::new("Kurtarma").small().color(MUTED))
                            .on_hover_text(&info.checkpoint);
                    } else {
                        ui.separator();
                        ui.label(RichText::new(&info.checkpoint).small().color(MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}  |  {}",
                                    info.backend,
                                    if info.frames < 30 {
                                        "Çizim hazırlanıyor".into()
                                    } else if info.fps > 0. {
                                        format!("{:.0} FPS", info.fps)
                                    } else {
                                        "Ölçülüyor".into()
                                    }
                                ))
                                .small()
                                .color(ACCENT),
                            );
                            ui.label(RichText::new(&info.gpu).small().color(MUTED));
                        });
                    }
                });
            });
        if info.recovery {
            egui::Panel::top("recovery-banner").show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Kurtarılabilir kaydedilmemiş sahne bulundu.")
                            .color(Color32::from_rgb(237, 183, 91)),
                    );
                    if ui.button("Taslağı geri getir").clicked() {
                        actions.push(Action::RestoreRecovery);
                    }
                });
            });
        }
        if self.reset_panel_sizes {
            ctx.data_mut(|data| {
                for salt in ["studio-bottom", "studio-hierarchy", "studio-inspector"] {
                    data.remove::<egui::containers::panel::PanelState>(
                        root.scope_id().with_salt(egui::IdSalt::new(salt)),
                    );
                }
            });
            self.reset_panel_sizes = false;
        }
        let narrow = compact;
        if self.layout.bottom && !narrow {
            let response = egui::Panel::bottom("studio-bottom")
                .resizable(true)
                .default_size(self.layout.bottom_height)
                .size_range(96.0..=380f32.min((ctx.content_rect().height() * 0.4).max(96.)))
                .show(root, |ui| {
                    self.bottom_content(ui, scene, info, actions);
                });
            self.layout.bottom_height = response.response.rect.height();
        }
        if narrow {
            egui::Panel::top("compact-sidebar").show(root, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.compact_sidebar, 2, "Sahne");
                    ui.selectable_value(&mut self.compact_sidebar, 0, "Nesneler");
                    ui.selectable_value(&mut self.compact_sidebar, 1, "Özellikler");
                    ui.selectable_value(&mut self.compact_sidebar, 3, "Araçlar");
                });
            });
        }
        if self.layout.hierarchy && !narrow {
            let response = egui::Panel::left("studio-hierarchy")
                .resizable(true)
                .default_size(self.layout.left_width)
                .size_range(160.0..=400f32.min((ctx.content_rect().width() * 0.4).max(160.)))
                .show(root, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong("HİYERARŞİ");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(scene.entities.len().to_string()).color(MUTED));
                        });
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("Ad, tag:player, has:collider...")
                            .desired_width(f32::INFINITY),
                    );
                    ui.separator();
                    self.hierarchy_rows(ui, scene, actions);
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(!self.selection.is_empty(), egui::Button::new("Çoğalt"))
                            .clicked()
                        {
                            actions.push(Action::Duplicate);
                        }
                        if ui
                            .add_enabled(!self.selection.is_empty(), egui::Button::new("Sil"))
                            .clicked()
                        {
                            actions.push(Action::Delete);
                        }
                    });
                    ui.label(
                        RichText::new("Ctrl + tık: çoklu seçim")
                            .small()
                            .color(MUTED),
                    );
                });
            self.layout.left_width = response.response.rect.width();
        }
        if self.layout.inspector && !narrow {
            let response = egui::Panel::right("studio-inspector")
                .resizable(true)
                .default_size(self.layout.right_width)
                .size_range(230.0..=440.0)
                .show(root, |ui| {
                    ui.strong("ÖZELLİKLER");
                    if active {
                        ui.label("Çalışan dünya · salt okunur");
                        ui.visuals_mut().disabled_alpha = 0.85;
                        ui.disable();
                    }
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("inspector-scroll")
                        .show(ui, |ui| self.inspector(ui, scene, actions));
                });
            self.layout.right_width = response.response.rect.width();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(24, 25, 29)))
            .show(root, |ui| {
                if narrow && self.compact_sidebar != 2 {
                    self.game_focus = false;
                    match self.compact_sidebar {
                        0 => {
                            ui.heading("Nesneler");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .hint_text("Ad, tag:player, has:collider...")
                                    .desired_width(f32::INFINITY),
                            );
                            self.hierarchy_rows(ui, scene, actions);
                        }
                        1 => {
                            ui.heading("Özellikler");
                            egui::ScrollArea::vertical()
                                .id_salt("compact-inspector")
                                .show(ui, |ui| {
                                    if active {
                                        ui.visuals_mut().disabled_alpha = 0.85;
                                        ui.disable();
                                    }
                                    self.inspector(ui, scene, actions);
                                });
                        }
                        _ => self.bottom_content(ui, scene, info, actions),
                    }
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    let before = self.views.mode;
                    self.views.tabs(ui);
                    if before != self.views.mode {
                        self.game_focus = false;
                        self.orbit = None;
                        self.gizmo = None;
                    }
                    ui.separator();
                    if self.views.mode == views::Mode::Scene {
                        ui.label(
                            RichText::new(if active {
                                "CANLI DÜNYA · SALT OKUNUR"
                            } else {
                                "PERSPEKTİF / LIT"
                            })
                            .small()
                            .color(MUTED),
                        );
                        if ui
                            .add_enabled(
                                !self.selection.is_empty(),
                                egui::Button::new("Seçime odaklan  F"),
                            )
                            .clicked()
                        {
                            actions.push(Action::Focus);
                        }
                        ui.add_enabled_ui(!active, |ui| self.transform_toolbar(ui));
                    } else {
                        let camera = scene.entities.values().find(|e| {
                            e.camera.as_ref().is_some_and(|c| c.primary) && scene.is_visible(e.id)
                        });
                        ui.label(format!(
                            "Kamera: {}",
                            camera.map(|e| e.name.as_str()).unwrap_or("Sahne kamerası")
                        ));
                        if !active {
                            ui.label("Önizleme · Play ile başlat");
                        }
                    }
                });
                let available = ui.available_size().max(Vec2::splat(1.));
                let response = ui.add(
                    egui::Image::new((self.texture_id, available)).sense(Sense::click_and_drag()),
                );
                self.viewport = response.rect;
                self.viewport_visible = true;
                let mut view_scene = self
                    .preview(scene)
                    .map(std::borrow::Cow::Owned)
                    .unwrap_or(std::borrow::Cow::Borrowed(scene));
                let game_view = self.views.mode == views::Mode::Game;
                let camera = if game_view {
                    scene.game_camera().unwrap_or_else(|_| scene.camera.clone())
                } else {
                    self.scene_view_camera()
                        .unwrap_or_else(|| info.source_camera.clone())
                };
                if view_scene.camera != camera {
                    view_scene.to_mut().camera = camera;
                }
                if !game_view
                    && !active
                    && egui::DragAndDrop::payload::<drag_drop::Payload>(ui.ctx()).is_none()
                {
                    self.gizmo_ui(ui, &view_scene, scene, actions);
                }
                let drop_position = ui
                    .input(|i| i.pointer.interact_pos())
                    .and_then(|p| ground_position(&view_scene, response.rect, p));
                match drag_drop::target(
                    &response,
                    ui,
                    scene,
                    &self.production.scope,
                    None,
                    drop_position,
                    active || game_view,
                ) {
                    Ok(Some(action)) => actions.push(action),
                    Ok(None) => (),
                    Err(error) => self.transition_error = Some(format!("{error:#}")),
                }
                views::update_focus(
                    &mut self.game_focus,
                    &response,
                    ui,
                    game_view && info.runtime.state == State::Playing,
                );
                if response.clicked()
                    && !game_view
                    && self.gizmo.is_none()
                    && let Some(pointer) = response.interact_pointer_pos()
                {
                    let hit = pick(&view_scene, response.rect, pointer);
                    if !ui.input(|i| i.modifiers.command || i.modifiers.ctrl) {
                        self.selection.clear();
                    }
                    if let Some(id) = hit {
                        if !self.selection.insert(id) {
                            self.selection.remove(&id);
                        }
                        self.primary = Some(id);
                    } else {
                        self.primary = None;
                    }
                    self.draft = None;
                }
                if !game_view {
                    let input = navigation::Input::from_response(&response, ui);
                    match self.views.navigate(&mut self.orbit, &view_scene, input) {
                        Ok(Some(camera)) => actions.push(Action::Commands {
                            base: scene.revision,
                            commands: vec![Command::SetCamera { camera }],
                        }),
                        Ok(None) => (),
                        Err(error) => self.transition_error = Some(format!("{error:#}")),
                    }
                } else {
                    self.orbit = None;
                }
                if let Some(preview) = self.preview(scene) {
                    view_scene = std::borrow::Cow::Owned(preview);
                }
                if !game_view {
                    self.selection_overlay(ui, &view_scene);
                } else if active {
                    let game = &info.runtime.game;
                    let phase = game
                        .get("phase")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("playing");
                    let text = format!(
                        "{}    Skor: {}    Can: {}    {:.1}s",
                        game.get("title")
                            .and_then(serde_json::Value::as_str)
                            .unwrap_or("Oyun"),
                        game.get("score").unwrap_or(&serde_json::Value::Null),
                        game.get("health").unwrap_or(&serde_json::Value::Null),
                        info.runtime.simulated_seconds
                    );
                    let painter = ui.painter().with_clip_rect(self.viewport);
                    let position = self.viewport.left_top() + Vec2::new(14., 14.);
                    let galley = painter.layout_no_wrap(
                        text,
                        egui::FontId::proportional(17.),
                        Color32::WHITE,
                    );
                    painter.rect_filled(
                        Rect::from_min_size(
                            position - Vec2::splat(8.),
                            galley.size() + Vec2::splat(16.),
                        ),
                        6.,
                        Color32::from_black_alpha(210),
                    );
                    painter.galley(position, galley, Color32::WHITE);
                    if phase == "won" || phase == "lost" {
                        painter.text(
                            self.viewport.center(),
                            egui::Align2::CENTER_CENTER,
                            if phase == "won" {
                                "KAZANDIN · R: yeniden başlat"
                            } else {
                                "OYUN BİTTİ · R: yeniden başlat"
                            },
                            egui::FontId::proportional(28.),
                            ACCENT,
                        );
                    }
                }
                let label = Rect::from_min_size(
                    response.rect.left_bottom() + Vec2::new(12., -33.),
                    Vec2::new(390., 23.),
                );
                ui.painter()
                    .rect_filled(label, 3., Color32::from_black_alpha(125));
                ui.painter().text(
                    label.left_center() + Vec2::new(8., 0.),
                    egui::Align2::LEFT_CENTER,
                    if game_view && info.runtime.state == State::Paused {
                        "Duraklatıldı · Devam sonrasında oyun alanına tıkla"
                    } else if game_view && active {
                        "Oyun alanına tıkla · WASD · Space: zıpla · Esc: girdiyi bırak"
                    } else if game_view {
                        "Oyun kamerası önizlemesi · F5: Play"
                    } else {
                        "Sol tık: seç  ·  Sağ sürükle: yörünge  ·  Tekerlek: zoom"
                    },
                    egui::FontId::proportional(11.),
                    MUTED,
                );
            });
        self.dialogs(root, actions);
        self.home_dialog(root, scene, info, actions);
        self.preferences_dialog(root);
        self.transition_dialog(root, info, actions);
        if self.game_focus
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.game_focus = false;
        }
        if !self.accepts_game_input() {
            self.game_focus = false;
        }
    }
    fn inspector(&mut self, ui: &mut egui::Ui, scene: &Scene, actions: &mut Vec<Action>) {
        let Some(id) = self.primary else {
            ui.label(RichText::new("Bir nesne seçin.").color(MUTED));
            return;
        };
        let Some(entity) = scene.entities.get(&id) else {
            return;
        };
        if self.entity_draft_menu(ui, id) {
            return;
        }
        if self.draft.as_ref().is_none_or(|d| {
            d.edited.id != id || (d.base != scene.revision && d.edited == d.original)
        }) {
            self.draft = Some(self.bind_entity(scene, id));
        }
        let mut draft = self.draft.take().unwrap();
        let mut commit = false;
        ui.label(
            RichText::new(format!(
                "{}  ·  {} seçili",
                if entity
                    .mesh_renderer
                    .as_ref()
                    .is_some_and(|m| m.asset.is_some())
                {
                    "Model"
                } else {
                    match entity.kind() {
                        EntityKind::Cube => "Küp",
                        EntityKind::Sphere => "Küre",
                        EntityKind::Plane => "Düzlem",
                        EntityKind::Empty => "Grup",
                    }
                },
                draft.selection.len()
            ))
            .color(ACCENT),
        );
        if draft.selection.len() > 1 {
            ui.label(
                RichText::new(
                    "Alanlar etkin nesneden gösterilir; değiştirdiğiniz alanlar gruba uygulanır.",
                )
                .small()
                .color(MUTED),
            );
        }
        if let Some(error) = &self.components_panel.validation_error {
            ui.colored_label(Color32::from_rgb(255, 177, 160), error);
        }
        let caption = ui.label("Nesne adı");
        let response = ui
            .add(egui::TextEdit::singleline(&mut draft.edited.name).desired_width(f32::INFINITY))
            .labelled_by(caption.id);
        commit |= response.lost_focus();
        ui.label(
            RichText::new(id.to_string())
                .monospace()
                .size(10.)
                .color(MUTED),
        );
        ui.add_space(7.);
        if ui.checkbox(&mut draft.edited.visible, "Görünür").changed() {
            commit = true;
        }
        ui.separator();
        ui.label(RichText::new("TRANSFORM").strong().size(11.).color(MUTED));
        commit |= vector_edit(ui, "Konum", &mut draft.edited.transform.position, 0.05);
        commit |= vector_edit(
            ui,
            "Dönüş",
            &mut draft.edited.transform.rotation_degrees,
            0.5,
        );
        commit |= vector_edit(ui, "Ölçek", &mut draft.edited.transform.scale, 0.01);
        ui.add_space(5.);
        if ui.button("Transform sıfırla").clicked() {
            draft.edited.transform = Transform::default();
            commit = true;
        }
        ui.separator();
        ui.label(RichText::new("HİYERARŞİ").strong().size(11.).color(MUTED));
        let old_parent = draft.edited.parent;
        let mut new_parent = old_parent;
        ui.label("Ebeveyn · dünya dönüşümü korunur");
        ui.add_enabled_ui(draft.edited == draft.original, |ui| {
            egui::ComboBox::from_id_salt("entity-parent")
                .selected_text(
                    new_parent
                        .and_then(|id| scene.entities.get(&id))
                        .map(|e| e.name.as_str())
                        .unwrap_or("Sahne kökü"),
                )
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut new_parent, None, "Sahne kökü");
                    let descendants = draft
                        .selection
                        .iter()
                        .flat_map(|id| scene.descendants(*id))
                        .collect::<BTreeSet<_>>();
                    for e in scene
                        .entities
                        .values()
                        .filter(|e| !descendants.contains(&e.id))
                    {
                        ui.selectable_value(&mut new_parent, Some(e.id), &e.name);
                    }
                });
        });
        if old_parent != new_parent {
            actions.push(Action::Commands {
                base: scene.revision,
                commands: vec![Command::Reparent {
                    ids: draft.selection.iter().copied().collect(),
                    parent: new_parent,
                    keep_world: true,
                }],
            });
        }
        if (entity.collider.is_some() || entity.rigid_body.is_some())
            && let Ok(owner) = torutgen_core::physics_body_owner(scene, id)
        {
            let text = if owner != id {
                format!("Bileşik çarpıştırıcı · {}", scene.entities[&owner].name)
            } else if entity.rigid_body.is_some() {
                "Bağımsız fizik gövdesi".into()
            } else {
                "Sabit çarpıştırıcı".into()
            };
            ui.label(RichText::new(text).small().color(MUTED)).on_hover_text("Uygulanmış fizik bağlantısı. Ayrı Rigidbody taşıyan nesne bağımsızdır; taşımayan alt collider en yakın üst gövdeye bağlanır.");
        }
        ui.separator();
        let conflicts = self.production.component_draft_conflicts(id);
        let batch_ready = draft.edited == draft.original
            && !self
                .production
                .has_selected_working_copies(&draft.selection);
        commit |= self.components_panel.show(
            ui,
            &inspector_components::EditContext {
                scene,
                scope: &self.production.scope,
                selection: &draft.selection,
                conflicts: &conflicts,
                batch_ready,
            },
            &mut draft.edited,
            actions,
        );
        ui.horizontal(|ui| {
            if ui.button("Odaklan").clicked() {
                actions.push(Action::Focus);
            }
            if ui.button("Çoğalt").clicked() {
                actions.push(Action::Duplicate);
            }
            if ui
                .button(RichText::new("Sil").color(Color32::from_rgb(235, 121, 111)))
                .clicked()
            {
                actions.push(Action::Delete);
            }
        });
        let dirty = draft.edited != draft.original;
        commit |= ui.input(|i| i.pointer.any_released() || i.key_pressed(egui::Key::Enter));
        commit |= actions.iter().any(|a| {
            matches!(
                a,
                Action::Save | Action::SaveAll | Action::SavePending | Action::SaveAs(_)
            )
        });
        if draft.selection != self.selection && dirty {
            ui.colored_label(
                Color32::from_rgb(248, 201, 110),
                format!("Korunan taslak grubu: {} nesne", draft.selection.len()),
            );
        }
        commit |= ui.button("Bu özellikleri uygula").clicked();
        if !dirty {
            self.components_panel.validation_error = None;
        }
        if dirty && commit {
            let result = (|| -> Result<Action> {
                let changes = entity_changes(
                    scene,
                    &draft.original,
                    &draft.edited,
                    &draft.selection,
                    &draft.targets,
                    &draft.roots,
                )?;
                let mut candidate = torutgen_core::Engine::new(scene.clone())?;
                candidate.apply_changes(scene.revision, &changes, false, true)?;
                self.entity_action(&draft)
            })();
            match result {
                Ok(action) => {
                    self.components_panel.validation_error = None;
                    actions.push(action)
                }
                Err(error) => {
                    self.components_panel.validation_error = Some(format!(
                        "{error:#} · Taslak korundu; alanı düzeltebilirsiniz."
                    ))
                }
            }
        }
        self.draft = Some(draft);
    }
    fn project_panel(&mut self, ui: &mut egui::Ui, info: &Info, actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("TEMEL NESNELER").small().color(MUTED));
            for (title, kind) in [
                ("Küp", EntityKind::Cube),
                ("Küre", EntityKind::Sphere),
                ("Düzlem", EntityKind::Plane),
                ("Grup", EntityKind::Empty),
            ] {
                if ui.button(title).clicked() {
                    actions.push(Action::Spawn(kind));
                }
            }
            ui.separator();
            ui.label(
                RichText::new(self.project_dir.to_string_lossy())
                    .small()
                    .color(MUTED),
            );
        });
        egui::ScrollArea::vertical().show(ui, |ui| {
            for file in &info.files {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("SAHNE").monospace().small().color(ACCENT));
                    if ui
                        .selectable_label(
                            file == &info.project,
                            file.file_name().unwrap_or_default().to_string_lossy(),
                        )
                        .double_clicked()
                    {
                        actions.push(Action::Open(file.clone()));
                    }
                    if ui.small_button("Aç").clicked() {
                        actions.push(Action::Open(file.clone()));
                    }
                });
            }
            if info.files.is_empty() {
                ui.label(
                    RichText::new("Kaydedilmiş sahne yok. Ctrl+S ile ilk dosyayı oluşturun.")
                        .color(MUTED),
                );
            }
        });
    }
    fn bottom_content(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Scene,
        info: &Info,
        actions: &mut Vec<Action>,
    ) {
        let previous_tab = self.layout.tab;
        if ui.ctx().content_rect().width() < 760. {
            let titles = [
                "Proje",
                "Konsol",
                "AI Oturumları",
                "Profil",
                "Varlıklar",
                "Davranış / Bileşen",
            ];
            egui::ComboBox::from_id_salt("compact-workspace")
                .selected_text(titles[self.layout.tab.min(5)])
                .show_ui(ui, |ui| {
                    for (index, title) in titles.iter().enumerate() {
                        ui.selectable_value(&mut self.layout.tab, index, *title);
                    }
                });
        } else {
            ui.horizontal_wrapped(|ui| {
                for (index, title) in [
                    "Proje",
                    "Konsol",
                    "AI Oturumları",
                    "Profil",
                    "Varlıklar",
                    "Davranış / Bileşen",
                ]
                .iter()
                .enumerate()
                {
                    ui.selectable_value(&mut self.layout.tab, index, *title);
                }
            });
        }
        if previous_tab != self.layout.tab {
            let command = match self.layout.tab {
                4 => Some(UiCommand::ShowAssets),
                5 => Some(if self.production.mode == 1 {
                    UiCommand::ShowBehavior
                } else {
                    UiCommand::ShowComponents
                }),
                2 => Some(UiCommand::ShowAgents),
                _ => None,
            };
            if let Some(command) = command {
                actions.push(Action::UiCommand(command));
            }
        }
        ui.separator();
        match self.layout.tab {
            0 => self.project_panel(ui, info, actions),
            1 => self.console_panel(ui, info),
            2 => {
                egui::ScrollArea::vertical()
                    .id_salt("agent-workspace-scroll")
                    .show(ui, |ui| self.agents_panel(ui, info, actions));
            }
            4 => self.production_panel(ui, scene, info, actions),
            5 => self.behavior_panel(ui, scene, info, actions),
            _ => self.profiler_panel(ui, scene, info),
        }
    }
    fn console_panel(&mut self, ui: &mut egui::Ui, info: &Info) {
        ui.add(
            egui::TextEdit::singleline(&mut self.console_filter)
                .hint_text("Kayıtları filtrele...")
                .desired_width(260.),
        );
        let filter = self.console_filter.to_lowercase();
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for entry in info.logs.iter().filter(|e| {
                    filter.is_empty()
                        || e.message.to_lowercase().contains(&filter)
                        || e.actor.to_lowercase().contains(&filter)
                }) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{:04}  {}", entry.sequence, entry.actor))
                                .monospace()
                                .small()
                                .color(if entry.error {
                                    Color32::from_rgb(239, 132, 116)
                                } else {
                                    ACCENT
                                }),
                        );
                        ui.label(RichText::new(&entry.message).size(12.));
                    });
                }
            });
    }
    fn agents_panel(&mut self, ui: &mut egui::Ui, info: &Info, actions: &mut Vec<Action>) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("AI bağlantısı · {} istemci", info.clients.len()));
            if ui.button("Bağlantıyı kopyala").clicked() {
                ui.ctx().copy_text(info.endpoint.clone());
            }
            for name in &info.clients {
                ui.label(RichText::new(name).color(ACCENT));
            }
        });
        egui::CollapsingHeader::new("Bağlantı ayarları ve ilk görev rehberi")
            .default_open(info.clients.is_empty())
            .show(ui, |ui| self.connection_setup(ui, info));
        tasks::show_edits(
            ui,
            &info.tasks,
            &mut self.task_panel,
            info.source_revision,
            info.runtime.state != State::Stopped,
            actions,
        );
        tasks::show(ui, &info.jobs, actions);
        if let Some(warning) = &info.recovery_warning {
            ui.colored_label(Color32::from_rgb(235, 182, 91), warning);
        }
    }
    fn profiler_panel(&self, ui: &mut egui::Ui, scene: &Scene, info: &Info) {
        let mut sorted = info.frame_ms.clone();
        sorted.sort_by(f64::total_cmp);
        let p95 = sorted
            .get(sorted.len().saturating_mul(95) / 100)
            .copied()
            .unwrap_or(0.);
        ui.horizontal_wrapped(|ui| {
            for (name, value) in [
                ("FPS", format!("{:.0}", info.fps)),
                ("Kare p95", format!("{p95:.2} ms")),
                ("Frame", info.frames.to_string()),
                ("Nesne", scene.entities.len().to_string()),
                ("Üçgen", info.triangles.to_string()),
                (
                    "Fizik",
                    format!(
                        "{} gövde / {} şekil",
                        info.runtime.physics.rigid_bodies, info.runtime.physics.colliders
                    ),
                ),
            ] {
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).small().color(MUTED));
                    ui.label(RichText::new(value).size(17.).strong());
                });
                ui.add_space(20.);
            }
        });
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 55.), Sense::hover());
        let samples: Vec<_> = info
            .frame_ms
            .iter()
            .rev()
            .take(160)
            .rev()
            .copied()
            .collect();
        ui.painter()
            .rect_filled(rect, 3., Color32::from_rgb(24, 25, 29));
        if samples.len() > 1 {
            let maximum = samples.iter().copied().fold(5_f64, f64::max);
            let points: Vec<_> = samples
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    Pos2::new(
                        rect.left() + i as f32 / (samples.len() - 1) as f32 * rect.width(),
                        rect.bottom() - (*v / maximum) as f32 * (rect.height() - 5.),
                    )
                })
                .collect();
            ui.painter()
                .add(egui::Shape::line(points, egui::Stroke::new(1.5, ACCENT)));
        }
        ui.label(
            RichText::new("CPU render/submit ölçümü; GPU timestamp değildir.")
                .small()
                .color(MUTED),
        );
    }
    fn dialogs(&mut self, ui: &egui::Ui, actions: &mut Vec<Action>) {
        if let Some(save) = self.file_dialog {
            egui::Window::new(if save { "Farklı kaydet" } else { "Proje aç" })
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label("Sahne dosyası (.json)");
                    ui.add(egui::TextEdit::singleline(&mut self.file_path).desired_width(480.));
                    ui.horizontal(|ui| {
                        if ui.button(if save { "Kaydet" } else { "Aç" }).clicked() {
                            actions.push(if save {
                                Action::SaveAs(PathBuf::from(&self.file_path))
                            } else {
                                Action::Open(PathBuf::from(&self.file_path))
                            });
                            self.file_dialog = None;
                        }
                        if ui.button("İptal").clicked() {
                            self.file_dialog = None;
                        }
                    });
                });
        }
        if self.palette {
            let mut open = true;
            egui::Window::new("Komut Paleti  /  Ctrl+P")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_TOP, Vec2::new(0., 110.))
                .show(ui.ctx(), |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.palette_filter)
                            .hint_text("Komut ara...")
                            .desired_width(430.),
                    );
                    let filter = self.palette_filter.to_lowercase();
                    for (command, label) in commands::COMMANDS {
                        if label.to_lowercase().contains(&filter) && ui.button(*label).clicked() {
                            actions.push(Action::UiCommand(*command));
                            self.palette = false;
                        }
                    }

                    for (label, action) in [
                        ("Sahne / Küp oluştur", Action::Spawn(EntityKind::Cube)),
                        ("Sahne / Küre oluştur", Action::Spawn(EntityKind::Sphere)),
                        ("Sahne / Düzlem oluştur", Action::Spawn(EntityKind::Plane)),
                        ("Sahne / Grup oluştur", Action::Spawn(EntityKind::Empty)),
                        ("Dosya / Kaydet", Action::Save),
                        ("Düzenle / Geri al", Action::Undo),
                        ("Düzenle / Yeniden yap", Action::Redo),
                        ("Seçim / Çoğalt", Action::Duplicate),
                        ("Seçim / Sil", Action::Delete),
                        ("Görünüm / Seçime odaklan", Action::Focus),
                        ("Kurtarma / Kontrol noktası yaz", Action::Checkpoint),
                    ] {
                        if label.to_lowercase().contains(&filter) && ui.button(label).clicked() {
                            actions.push(action);
                            self.palette = false;
                        }
                    }
                });
            self.palette &= open;
        }
    }
    fn preview(&self, scene: &Scene) -> Option<Scene> {
        if self.views.mode == views::Mode::Game {
            return None;
        }
        if self.in_runtime {
            let camera = self.scene_view_camera()?;
            if camera == scene.camera {
                return None;
            }
            let mut preview = scene.clone();
            preview.camera = camera;
            return Some(preview);
        }
        let pending_draft = self
            .draft
            .as_ref()
            .is_some_and(|draft| draft.base == scene.revision && draft.edited != draft.original);
        let pending_orbit = self
            .orbit
            .as_ref()
            .is_some_and(|orbit| orbit.base == scene.revision && orbit.camera != scene.camera);
        let pending_gizmo = self
            .gizmo
            .as_ref()
            .is_some_and(|gizmo| gizmo.base == scene.revision && gizmo.amount.abs() > 1e-6);
        if !pending_draft && !pending_orbit && !pending_gizmo {
            return None;
        }
        let mut preview = scene.clone();
        let mut changed = false;
        if let Some(draft) = &self.draft
            && draft.base == scene.revision
            && draft.edited != draft.original
        {
            preview
                .entities
                .insert(draft.edited.id, draft.edited.clone());
            changed = true;
        }
        if let Some(orbit) = &self.orbit
            && orbit.base == scene.revision
        {
            preview.camera = orbit.camera.clone();
            changed = true;
        }
        if let Some(gizmo) = &self.gizmo
            && gizmo.base == scene.revision
        {
            for command in gizmo::commands(scene, &self.selection, gizmo).unwrap_or_default() {
                if let Command::SetTransform { id, transform } = command
                    && let Some(e) = preview.entities.get_mut(&id)
                {
                    e.transform = transform;
                    changed = true;
                }
            }
        }
        if changed && preview.validate().is_ok() {
            Some(preview)
        } else {
            None
        }
    }
    fn selection_overlay(&self, ui: &egui::Ui, scene: &Scene) {
        let edges = [
            (0, 1),
            (1, 3),
            (3, 2),
            (2, 0),
            (4, 5),
            (5, 7),
            (7, 6),
            (6, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        let painter = ui.painter().with_clip_rect(self.viewport);
        for id in &self.selection {
            let Some(entity) = scene.entities.get(id) else {
                continue;
            };
            if entity.kind() == EntityKind::Empty {
                continue;
            }
            let Ok(matrix) = scene.world_matrix(*id) else {
                continue;
            };
            let Ok((min, max)) = scene.local_bounds(*id) else {
                continue;
            };
            let padding = ((max - min) * 0.02).max(Vec3::splat(0.0005));
            let (min, max) = (min - padding, max + padding);
            let corners: Vec<_> = (0..8)
                .map(|i| {
                    let p = Vec3::new(
                        if i & 1 == 0 { min.x } else { max.x },
                        if i & 2 == 0 { min.y } else { max.y },
                        if i & 4 == 0 { min.z } else { max.z },
                    );
                    project(scene, self.viewport, matrix.transform_point3(p))
                })
                .collect();
            for (a, b) in edges {
                if let (Some(a), Some(b)) = (corners[a], corners[b]) {
                    painter.line_segment(
                        [a, b],
                        egui::Stroke::new(1., Color32::from_rgb(237, 184, 89)),
                    );
                }
            }
        }
    }
    pub fn render(
        &mut self,
        renderer: &mut Renderer,
        scene: &Scene,
        frame: Frame,
        capture: Option<&Path>,
    ) -> Result<bool> {
        let Some(surface) = renderer.acquire()? else {
            return Ok(false);
        };
        let [width, height] = frame.viewport_size;
        if [self.target.width, self.target.height] != [width, height] {
            self.target = renderer.target(width, height);
            self.gpu.update_egui_texture_from_wgpu_texture(
                renderer.device(),
                &self.target.display_view,
                wgpu_filter(),
                self.texture_id,
            );
        }
        let preview = frame
            .preview
            .as_ref()
            .filter(|p| p.project_id == scene.project_id && p.revision == scene.revision);
        self.views.rendered_camera = Some(preview.unwrap_or(scene).camera.clone());
        let scene_commands =
            renderer.render_target(preview.unwrap_or(scene), &self.target, preview.is_some())?;
        let jobs = self
            .context
            .tessellate(frame.output.shapes, frame.output.pixels_per_point);
        let descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: renderer.size(),
            pixels_per_point: frame.output.pixels_per_point,
        };
        for (id, deltas) in &frame.output.textures_delta.set {
            for delta in deltas {
                self.gpu
                    .update_texture(renderer.device(), renderer.queue(), *id, delta);
            }
        }
        let mut encoder = renderer
            .device()
            .create_command_encoder(&Default::default());
        let callbacks = self.gpu.update_buffers(
            renderer.device(),
            renderer.queue(),
            &mut encoder,
            &jobs,
            &descriptor,
        );
        let view = surface.texture.create_view(&Default::default());
        let capture_target = capture
            .map(|_| renderer.target(descriptor.size_in_pixels[0], descriptor.size_in_pixels[1]));
        for target in std::iter::once(&view).chain(capture_target.as_ref().map(|t| &t.view)) {
            let pass = encoder.begin_render_pass(&egui_wgpu::wgpu::RenderPassDescriptor {
                label: Some("Studio UI"),
                color_attachments: &[Some(egui_wgpu::wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: egui_wgpu::wgpu::Operations {
                        load: egui_wgpu::wgpu::LoadOp::Clear(egui_wgpu::wgpu::Color::BLACK),
                        store: egui_wgpu::wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.gpu
                .render(&mut pass.forget_lifetime(), &jobs, &descriptor);
        }
        let commands = std::iter::once(scene_commands)
            .chain(callbacks)
            .chain(std::iter::once(encoder.finish()));
        renderer.present(surface, commands);
        if let (Some(path), Some(target)) = (capture, capture_target.as_ref()) {
            renderer.read_target(target, path)?;
        }
        for id in &frame.output.textures_delta.free {
            self.gpu.free_texture(id);
        }
        renderer.check_errors()?;
        Ok(true)
    }
}
fn wgpu_filter() -> egui_wgpu::wgpu::FilterMode {
    egui_wgpu::wgpu::FilterMode::Linear
}
fn vector_edit(ui: &mut egui::Ui, title: &str, values: &mut [f32; 3], speed: f64) -> bool {
    let group = ui.label(RichText::new(title).small().color(MUTED));
    let mut commit = false;
    ui.horizontal(|ui| {
        for (index, color) in [
            Color32::from_rgb(235, 113, 107),
            Color32::from_rgb(115, 207, 135),
            Color32::from_rgb(109, 164, 243),
        ]
        .into_iter()
        .enumerate()
        {
            let axis = ui.label(RichText::new(["X", "Y", "Z"][index]).small().color(color));
            let response = ui.add_sized(
                [58., 30.],
                egui::DragValue::new(&mut values[index])
                    .speed(speed)
                    .max_decimals(3),
            );
            let response = response.labelled_by(group.id).labelled_by(axis.id);
            commit |= response.drag_stopped() || response.lost_focus();
        }
    });
    commit
}
pub fn selection_roots(scene: &Scene, selection: &BTreeSet<Uuid>) -> Vec<Uuid> {
    selection
        .iter()
        .copied()
        .filter(|id| {
            let mut parent = scene.entities.get(id).and_then(|e| e.parent);
            while let Some(id) = parent {
                if selection.contains(&id) {
                    return false;
                }
                parent = scene.entities.get(&id).and_then(|e| e.parent);
            }
            true
        })
        .collect()
}
fn translation_commands(scene: &Scene, selection: &BTreeSet<Uuid>, delta: Vec3) -> Vec<Command> {
    selection_roots(scene, selection)
        .into_iter()
        .filter_map(|id| {
            let entity = scene.entities.get(&id)?;
            let mut transform = entity.transform.clone();
            let local_delta = if let Some(parent) = entity.parent {
                scene
                    .world_matrix(parent)
                    .ok()?
                    .inverse()
                    .transform_vector3(delta)
            } else {
                delta
            };
            transform.position = (Vec3::from_array(transform.position) + local_delta).to_array();
            Some(Command::SetTransform { id, transform })
        })
        .collect()
}
fn view_projection(scene: &Scene, aspect: f32) -> Mat4 {
    let c = &scene.camera;
    let (yaw, pitch) = (c.yaw_degrees.to_radians(), c.pitch_degrees.to_radians());
    let target = Vec3::from_array(c.target);
    let eye = target
        + c.distance
            * Vec3::new(
                yaw.sin() * pitch.cos(),
                pitch.sin(),
                yaw.cos() * pitch.cos(),
            );
    glam::camera::rh::proj::directx::perspective(c.fov_degrees.to_radians(), aspect, 0.01, 200_000.)
        * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y)
}
fn project(scene: &Scene, rect: Rect, world: Vec3) -> Option<Pos2> {
    let clip = view_projection(scene, rect.width() / rect.height().max(1.)) * world.extend(1.);
    if clip.w <= 0.001 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some(Pos2::new(
        rect.left() + (ndc.x + 1.) * 0.5 * rect.width(),
        rect.top() + (1. - ndc.y) * 0.5 * rect.height(),
    ))
}
fn ground_position(scene: &Scene, rect: Rect, pointer: Pos2) -> Option<[f32; 3]> {
    if rect.width() <= 0. || rect.height() <= 0. {
        return None;
    }
    let ndc = Vec2::new(
        (pointer.x - rect.left()) / rect.width() * 2. - 1.,
        1. - (pointer.y - rect.top()) / rect.height() * 2.,
    );
    let inv = view_projection(scene, rect.width() / rect.height()).inverse();
    let a = inv * Vec4::new(ndc.x, ndc.y, 0., 1.);
    let b = inv * Vec4::new(ndc.x, ndc.y, 0.99, 1.);
    let origin = a.truncate() / a.w;
    let direction = (b.truncate() / b.w - origin).normalize();
    if direction.y.abs() < 0.0001 {
        return Some(scene.camera.target);
    }
    let t = -origin.y / direction.y;
    if t < 0. || t > 10000. {
        return Some(scene.camera.target);
    }
    Some((origin + direction * t).to_array())
}
fn pick(scene: &Scene, rect: Rect, pointer: Pos2) -> Option<Uuid> {
    let ndc = Vec2::new(
        (pointer.x - rect.left()) / rect.width() * 2. - 1.,
        1. - (pointer.y - rect.top()) / rect.height() * 2.,
    );
    let inverse = view_projection(scene, rect.width() / rect.height()).inverse();
    let a = inverse * Vec4::new(ndc.x, ndc.y, 0., 1.);
    let b = inverse * Vec4::new(ndc.x, ndc.y, 0.99, 1.);
    let origin = a.truncate() / a.w;
    let direction = (b.truncate() / b.w - origin).normalize();
    scene
        .entities
        .values()
        .filter(|e| e.kind() != EntityKind::Empty && scene.is_visible(e.id))
        .filter_map(|entity| {
            let inv = scene.world_matrix(entity.id).ok()?.inverse();
            let o = inv.transform_point3(origin);
            let d = inv.transform_vector3(direction);
            let t = if entity
                .mesh_renderer
                .as_ref()
                .is_some_and(|m| m.asset.is_some())
            {
                let (min, max) = scene.local_bounds(entity.id).ok()?;
                ray_box(o, d, min, max)?
            } else {
                match entity.kind() {
                    EntityKind::Sphere => {
                        let a = d.dot(d);
                        let b = 2. * o.dot(d);
                        let c = o.dot(o) - 1.;
                        let discriminant = b * b - 4. * a * c;
                        if discriminant < 0. {
                            return None;
                        }
                        let near = (-b - discriminant.sqrt()) / (2. * a);
                        let far = (-b + discriminant.sqrt()) / (2. * a);
                        if near >= 0. { near } else { far }
                    }
                    EntityKind::Plane => {
                        if d.y.abs() < 1e-8 {
                            return None;
                        }
                        let t = -o.y / d.y;
                        let p = o + d * t;
                        if p.x.abs() > 1. || p.z.abs() > 1. {
                            return None;
                        }
                        t
                    }
                    _ => ray_box(o, d, Vec3::splat(-1.), Vec3::ONE)?,
                }
            };
            if t >= 0. && t.is_finite() {
                Some((entity.id, t))
            } else {
                None
            }
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|v| v.0)
}
fn ray_box(origin: Vec3, direction: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        if direction[axis].abs() < 1e-8 {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return None;
            }
        } else {
            let a = (min[axis] - origin[axis]) / direction[axis];
            let b = (max[axis] - origin[axis]) / direction[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (far >= near && far >= 0.).then_some(if near >= 0. { near } else { far })
}

fn window_owner(window: &Window) -> usize {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get() as usize,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torutgen_core::Engine;
    #[test]
    fn pick_and_project_agree_on_starter_cube() {
        let scene = Scene::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
        let point = project(&scene, rect, Vec3::ZERO).unwrap();
        assert_eq!(pick(&scene, rect, point), Some(torutgen_core::STARTER_CUBE));
    }
    #[test]
    fn parent_child_selection_moves_only_roots() {
        let mut e = Engine::default();
        let id = Uuid::from_u128(2);
        e.apply(
            0,
            &[Command::SpawnEntity {
                id,
                name: "child".into(),
                kind: EntityKind::Cube,
                parent: Some(torutgen_core::STARTER_CUBE),
                transform: Transform::default(),
                color: [0.5; 3],
            }],
            false,
        )
        .unwrap();
        let selected = BTreeSet::from([id, torutgen_core::STARTER_CUBE]);
        let commands = translation_commands(e.scene(), &selected, Vec3::X);
        assert_eq!(commands.len(), 1);
    }
    #[test]
    fn imported_small_mesh_uses_asset_bounds_for_picking() {
        use torutgen_assets::*;
        let mut scene = Scene::default();
        let asset = Uuid::from_u128(100);
        scene.assets.insert(
            asset,
            AssetRecord {
                id: asset,
                name: "Small imported model".into(),
                kind: AssetKind::Model,
                source_path: "asset.glb".into(),
                source_sha256: "0".repeat(64),
                artifact_path: format!(".torutgen/assets/{asset}/{}.model.json", "1".repeat(64)),
                artifact_sha256: "1".repeat(64),
                dependencies: vec![],
                license: AssetLicense {
                    identifier: "LicenseRef-Test".into(),
                    attribution: String::new(),
                    source_url: String::new(),
                },
                revision: 1,
                metadata: AssetMetadata {
                    bounds_min: [-0.025; 3],
                    bounds_max: [0.025; 3],
                    ..Default::default()
                },
            },
        );
        let id = Uuid::from_u128(2);
        let mut model = scene.entities[&torutgen_core::STARTER_CUBE].clone();
        model.id = id;
        model.transform.position = [4., 0., 0.];
        model.transform.scale = [20.; 3];
        model.mesh_renderer.as_mut().unwrap().asset = Some(asset);
        scene.entities.insert(id, model);
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 800.));
        assert_eq!(
            pick(&scene, rect, project(&scene, rect, Vec3::ZERO).unwrap()),
            Some(torutgen_core::STARTER_CUBE)
        );
        assert_eq!(
            pick(
                &scene,
                rect,
                project(&scene, rect, Vec3::new(4., 0., 0.)).unwrap()
            ),
            Some(id)
        );
    }
}
