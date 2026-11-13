//! Shared, discoverable view commands for menus, the palette and external clients.
use super::*;
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiCommand {
    ShowHome,
    ShowPreferences,
    ShowScene,
    ShowGame,
    ShowAssets,
    ShowAssetPreview,
    ShowBehavior,
    ShowComponents,
    ShowComponentJson,
    ToggleFocus,
    ShowAgents,
    ShowConsole,
    ShowProfiler,
    ShowPalette,
    LayoutScene,
    LayoutBehavior,
    LayoutAi,
    ResetLayout,
}
pub const COMMANDS: &[(UiCommand, &str)] = &[
    (
        UiCommand::ShowPreferences,
        "Görünüm / Editör ayarları · tema, ölçek ve FPS",
    ),
    (UiCommand::ShowHome, "Proje / Başlangıç ve yeni proje"),
    (
        UiCommand::ShowScene,
        "Görünüm / Sahne · düzenleme ve canlı inceleme",
    ),
    (
        UiCommand::ShowGame,
        "Görünüm / Oyun · kamera önizlemesi ve oyun girdisi",
    ),
    (UiCommand::ShowAssets, "Üretim / Varlıklar"),
    (
        UiCommand::ShowAssetPreview,
        "Üretim / Büyük varlık önizlemesi",
    ),
    (UiCommand::ShowBehavior, "Üretim / Davranış kodu"),
    (
        UiCommand::ShowComponents,
        "Görünüm / Nesne özellikleri ve bileşenler",
    ),
    (
        UiCommand::ShowComponentJson,
        "Araçlar / Gelişmiş bileşen JSON",
    ),
    (UiCommand::ToggleFocus, "Görünüm / Sahne odağı · F11"),
    (UiCommand::ShowAgents, "AI / Bağlantı ve işler"),
    (UiCommand::ShowConsole, "Hatalar / Konsol"),
    (UiCommand::ShowProfiler, "Araçlar / Performans"),
    (UiCommand::ShowPalette, "Araçlar / Komut ara"),
    (UiCommand::LayoutScene, "Yerleşim / Sahne düzenleme"),
    (UiCommand::LayoutBehavior, "Yerleşim / Davranış düzenleme"),
    (UiCommand::LayoutAi, "Yerleşim / AI ile çalışma"),
    (UiCommand::ResetLayout, "Yerleşim / Varsayılanı geri getir"),
];
impl Editor {
    pub fn run_command(&mut self, command: UiCommand) {
        self.game_focus = false;
        self.home_open = false;
        self.preferences_open = false;
        if !matches!(command, UiCommand::ToggleFocus)
            && let Some(mut layout) = self.focus_layout.take()
        {
            layout.recent_projects = self.layout.recent_projects.clone();
            layout.ui_scale = self.layout.ui_scale;
            layout.high_contrast = self.layout.high_contrast;
            layout.reduced_motion = self.layout.reduced_motion;
            layout.vsync = self.layout.vsync;
            layout.max_fps = self.layout.max_fps;
            self.layout = layout;
        }
        if matches!(
            command,
            UiCommand::ShowAssets
                | UiCommand::ShowAssetPreview
                | UiCommand::ShowBehavior
                | UiCommand::ShowComponents
                | UiCommand::ShowComponentJson
                | UiCommand::ShowAgents
                | UiCommand::LayoutScene
                | UiCommand::LayoutBehavior
                | UiCommand::LayoutAi
                | UiCommand::ResetLayout
        ) {
            self.reset_panel_sizes = true;
        }
        if matches!(
            command,
            UiCommand::ShowAssets
                | UiCommand::ShowAssetPreview
                | UiCommand::ShowBehavior
                | UiCommand::ShowComponents
                | UiCommand::ShowComponentJson
                | UiCommand::ShowAgents
                | UiCommand::ShowConsole
                | UiCommand::ShowProfiler
                | UiCommand::LayoutBehavior
                | UiCommand::LayoutAi
        ) {
            self.compact_sidebar = 3;
        }
        if matches!(
            command,
            UiCommand::ToggleFocus
                | UiCommand::ShowScene
                | UiCommand::ShowGame
                | UiCommand::LayoutScene
        ) {
            self.compact_sidebar = 2;
        }
        match command {
            UiCommand::ShowHome => self.home_open = true,
            UiCommand::ShowPreferences => self.preferences_open = true,
            UiCommand::ShowGame => self.set_view_mode(views::Mode::Game),
            UiCommand::ShowScene => {
                self.set_view_mode(views::Mode::Scene);
                self.layout.hierarchy = true;
                self.layout.inspector = true;
            }
            UiCommand::ShowAssetPreview => {
                self.production.open_preview();
                self.layout.bottom = true;
                self.layout.tab = 4;
                self.layout.bottom_height = self.layout.bottom_height.max(340.);
            }
            UiCommand::ShowAssets => {
                self.layout.bottom_height = self.layout.bottom_height.max(340.);
                self.layout.bottom = true;
                self.layout.tab = 4;
            }
            UiCommand::ShowBehavior => {
                self.production.mode = 1;
                self.production.scroll_script = true;
                self.layout.bottom = true;
                self.layout.tab = 5;
                self.layout.bottom_height = self.layout.bottom_height.max(320.);
            }
            UiCommand::ShowComponents => {
                self.layout.inspector = true;
                self.compact_sidebar = 1;
            }
            UiCommand::ShowComponentJson => {
                self.compact_sidebar = 3;
                self.production.mode = 0;
                self.layout.bottom = true;
                self.layout.tab = 5;
                self.layout.bottom_height = self.layout.bottom_height.max(320.);
            }
            UiCommand::ToggleFocus => {
                if let Some(mut layout) = self.focus_layout.take() {
                    layout.recent_projects = self.layout.recent_projects.clone();
                    layout.ui_scale = self.layout.ui_scale;
                    layout.high_contrast = self.layout.high_contrast;
                    layout.reduced_motion = self.layout.reduced_motion;
                    layout.vsync = self.layout.vsync;
                    layout.max_fps = self.layout.max_fps;
                    self.layout = layout;
                } else {
                    self.focus_layout = Some(self.layout.clone());
                    self.layout.hierarchy = false;
                    self.layout.inspector = false;
                    self.layout.bottom = false;
                }
            }
            UiCommand::ShowAgents => {
                self.layout.bottom = true;
                self.layout.tab = 2;
                self.layout.bottom_height = self.layout.bottom_height.max(300.);
            }
            UiCommand::ShowConsole => {
                self.layout.bottom = true;
                self.layout.tab = 1;
            }
            UiCommand::ShowProfiler => {
                self.layout.bottom = true;
                self.layout.tab = 3;
            }
            UiCommand::ShowPalette => self.palette = true,
            UiCommand::LayoutScene | UiCommand::LayoutBehavior | UiCommand::LayoutAi => {
                if matches!(command, UiCommand::LayoutScene) {
                    self.set_view_mode(views::Mode::Scene);
                }
                self.layout.hierarchy = true;
                self.layout.inspector = true;
                self.layout.bottom = true;
                self.layout.left_width = 220.;
                self.layout.right_width = 320.;
                self.layout.tab = match command {
                    UiCommand::LayoutBehavior => 5,
                    UiCommand::LayoutAi => 2,
                    _ => 0,
                };
                self.layout.bottom_height = if matches!(command, UiCommand::LayoutScene) {
                    190.
                } else {
                    340.
                };
            }
            UiCommand::ResetLayout => {
                self.set_view_mode(views::Mode::Scene);
                let recent = std::mem::take(&mut self.layout.recent_projects);
                let prefs = (
                    self.layout.ui_scale,
                    self.layout.high_contrast,
                    self.layout.reduced_motion,
                    self.layout.vsync,
                    self.layout.max_fps,
                );
                self.layout = Layout::default();
                (
                    self.layout.ui_scale,
                    self.layout.high_contrast,
                    self.layout.reduced_motion,
                    self.layout.vsync,
                    self.layout.max_fps,
                ) = prefs;
                self.layout.recent_projects = recent;
            }
        }
    }
    pub fn select_component(&mut self, component: ComponentType) {
        let registry = torutgen_core::component_registry();
        if let Some(index) = registry
            .as_array()
            .unwrap()
            .iter()
            .position(|entry| entry["type"] == serde_json::to_value(component).unwrap())
        {
            self.production.component_type = index;
        }
        self.components_panel.focus = Some(component);
        self.layout.inspector = true;
        self.compact_sidebar = 1;
    }
    pub fn ui_status(&self) -> serde_json::Value {
        let documents = self
            .production
            .documents
            .dirty(&self.production.scope, self.production.project_id);
        serde_json::json!({"compact_page":self.compact_sidebar,"viewport":self.views.status(),"game_input":{"focused":self.game_focus,"accepted":self.accepts_game_input()},"inspector":{"available_components":self.components_panel.available,"selected_component":self.components_panel.selected,"selected_visible":self.components_panel.selected_visible,"validation_error":self.components_panel.validation_error,"advanced_draft_conflicts":self.components_panel.conflicts},"presentation":{"vsync":self.layout.vsync,"max_fps":self.layout.max_fps},"focused_task_id":self.task_panel.focused,"home_open":self.home_open,"preferences_open":self.preferences_open,"focus_mode":self.focus_layout.is_some(),"file_picker_open":self.picker.busy,"pending_transition":self.pending_transition.is_some(),"palette_open":self.palette,"layout":self.layout,"asset_browser":self.production.asset_status(),"script_editor":self.production.script_status(),"hierarchy":{"visible_rows":self.hierarchy.rendered_rows,"total_rows":self.hierarchy.total(),"rebuilds":self.hierarchy.rebuilds},"working_copies":documents.iter().map(|d|serde_json::json!({"kind":d.kind,"id":d.asset_id,"name":d.name,"source":d.source_path,"base_hash":d.source_hash})).collect::<Vec<_>>()})
    }
}
