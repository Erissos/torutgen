//! Editable content panels. UI actions use the same typed command/tool kernel as AI clients.
use super::*;
use serde_json::json;
mod components;
mod forms;
pub(in crate::editor) use forms::{Forms, component_label};
mod panels;
mod previews;
mod script_workspace;
mod search;
mod syntax;
pub(super) use components::component_value;
#[derive(Default)]
pub(super) struct State {
    pub(super) documents: super::documents::Documents,
    pub(super) scope: String,
    pub(super) project_id: Uuid,
    script_original: String,
    script_path: String,
    script_name: String,
    open_scripts: Vec<Option<Uuid>>,
    pub(in crate::editor) scroll_script: bool,
    source: String,
    external_source: Option<PathBuf>,
    asset_filter: String,
    reveal_import: bool,
    preview_key: Option<(Uuid, String)>,
    preview_texture: Option<egui::TextureHandle>,
    preview_pending: bool,
    large_preview: bool,
    preview_error: Option<String>,
    name: String,
    kind: usize,
    license: String,
    attribution: String,
    url: String,
    selected: Option<Uuid>,
    pub(super) script: String,
    pub(super) script_id: Option<Uuid>,
    script_source_hash: String,
    script_diagnostic: Option<(usize, usize)>,
    goto_diagnostic: bool,
    pub(super) new_script_filename: String,
    pub(super) pending_script_creation: bool,
    pub(super) pending_script_ids: BTreeSet<Uuid>,
    revert_requested: bool,
    component_json: String,
    pub(super) component_type: usize,
    component_binding: Option<(Uuid, ComponentType)>,
    component_original: String,
    component_source_hash: String,
    component_name: String,
    forms: forms::Forms,
    pub(super) mode: usize,
    component_reload_requested: bool,
    component_message: String,
    pub(super) message: String,
    delta: [f32; 3],
    rotation: [f32; 3],
    scale: f32,
    snap: f32,
    #[cfg(test)]
    controls: std::collections::BTreeMap<String, Rect>,
}
pub(super) struct PanelContext<'a> {
    pub(super) jobs: &'a [crate::jobs::View],
    pub(super) scene: &'a Scene,
    pub(super) assets: &'a torutgen_assets::AssetLibrary,
    pub(super) active: bool,
    pub(super) selection: &'a BTreeSet<Uuid>,
    pub(super) primary: Option<Uuid>,
}
impl State {
    pub(super) fn set_selected_file(&mut self, path: PathBuf, root: &Path) {
        if let Ok(relative) = path.strip_prefix(root) {
            self.set_import_path(relative.to_string_lossy().replace('\\', "/"));
        } else {
            self.set_import_path(
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            );
            self.external_source = Some(path);
        }
    }
    pub(super) fn set_import_path(&mut self, path: String) {
        self.external_source = None;
        self.reveal_import = true;
        self.name = Path::new(&path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.kind = match Path::new(&path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase()
            .as_str()
        {
            "png" | "jpg" | "jpeg" => 1,
            "rhai" => 2,
            "wav" => 3,
            _ => 0,
        };
        self.source = path;
    }
    pub(super) fn with_documents(directory: &Path) -> Self {
        Self {
            documents: super::documents::Documents::open(directory),
            ..Default::default()
        }
    }
    pub(super) fn remember(&mut self) -> Result<()> {
        self.remember_component()?;
        if self.script.is_empty() && self.script_id.is_none() {
            return Ok(());
        }
        self.documents.put(super::documents::Document {
            kind: super::documents::Kind::Script,
            scope: self.scope.clone(),
            project_id: self.project_id,
            asset_id: self.script_id,
            name: if self.script_id.is_some() {
                self.script_name.clone()
            } else {
                "Yeni davranış".into()
            },
            source_path: if self.script_id.is_some() {
                self.script_path.clone()
            } else {
                self.new_script_filename.clone()
            },
            text: self.script.clone(),
            original: self.script_original.clone(),
            source_hash: self.script_source_hash.clone(),
            edited_ms: 0,
        })
    }
    pub(super) fn change_project(&mut self, path: &Path, project_id: Uuid) {
        let scope = super::documents::scope(path);
        if self.scope == scope && self.project_id == project_id {
            return;
        }
        if let Err(error) = self.remember() {
            self.message = format!("{error:#}");
            return;
        }
        self.scope = scope;
        self.project_id = project_id;
        self.component_binding = None;
        self.component_json.clear();
        self.component_original.clear();
        self.component_source_hash.clear();
        self.script_id = None;
        self.open_scripts.clear();
        self.script.clear();
        self.script_original.clear();
        self.script_path.clear();
        self.script_name.clear();
        self.script_source_hash.clear();
        self.new_script_filename.clear();
        self.pending_script_creation = false;
        self.selected = None;
        self.preview_key = None;
        self.preview_texture = None;
        self.preview_pending = false;
        self.large_preview = false;
        self.preview_error = None;
        self.external_source = None;
        if let Some(document) = self
            .documents
            .dirty(&self.scope, project_id)
            .into_iter()
            .filter(|d| d.kind == super::documents::Kind::Script)
            .max_by_key(|d| d.edited_ms)
        {
            self.script_id = document.asset_id;
            self.track_script(document.asset_id);
            self.script = document.text;
            self.script_original = document.original;
            self.script_source_hash = document.source_hash;
            self.script_path = document.source_path.clone();
            self.script_name = document.name;
            if self.script_id.is_none() {
                self.new_script_filename = document.source_path;
            }
            self.message="Önceki çalışma kopyası geri getirildi. Kaynak hash'i korunuyor; kaydetmeden önce inceleyin.".into();
        }
    }
    fn select_script(&mut self, panel: &PanelContext<'_>, id: Uuid) {
        if let Err(error) = self.remember() {
            self.message = format!("{error:#}");
            return;
        }
        let Some(record) = panel.scene.assets.get(&id) else {
            return;
        };
        self.script_id = Some(id);
        self.track_script(Some(id));
        self.scroll_script = true;
        self.script_diagnostic = None;
        self.goto_diagnostic = false;
        self.script_path = record.source_path.clone();
        self.script_name = record.name.clone();
        if let Some(document) = self
            .documents
            .get(&self.scope, self.project_id, Some(id), "")
            .filter(|d| d.dirty())
            .cloned()
        {
            self.script = document.text;
            self.script_original = document.original;
            self.script_source_hash = document.source_hash;
            self.message = "Kaydedilmemiş çalışma kopyası yüklendi.".into();
        } else {
            self.script = panel
                .assets
                .scripts
                .get(&id)
                .map(|s| s.to_string())
                .unwrap_or_default();
            self.script_original = self.script.clone();
            self.script_source_hash = record.source_sha256.clone();
            self.message.clear();
        }
    }
    pub(super) fn sync(&mut self, panel: &PanelContext<'_>) {
        if self.pending_script_creation
            && let Some(record) = panel.scene.assets.values().find(|a| {
                a.kind == torutgen_assets::AssetKind::Script
                    && a.source_path == self.new_script_filename
                    && !self.pending_script_ids.contains(&a.id)
                    && panel
                        .assets
                        .scripts
                        .get(&a.id)
                        .is_some_and(|text| text.as_str() == self.script.replace("\r\n", "\n"))
            })
        {
            // The new-file working copy becomes a clean tombstone before switching its identity.
            if self.script_id.is_none() {
                self.script_original = self.script.clone();
            }
            let _ = self.remember();
            self.script_original = self.script.clone();
            self.script_id = Some(record.id);
            self.open_scripts.retain(Option::is_some);
            self.track_script(Some(record.id));
            self.script_path = record.source_path.clone();
            self.script_name = record.name.clone();
            self.script_source_hash = record.source_sha256.clone();
            self.pending_script_creation = false;
        }
        self.selected = self
            .selected
            .filter(|id| panel.scene.assets.contains_key(id));
        if let Some(id) = self.script_id {
            if let Some(record) = panel.scene.assets.get(&id) {
                self.script_path = record.source_path.clone();
                self.script_name = record.name.clone();
                if panel
                    .assets
                    .scripts
                    .get(&id)
                    .is_some_and(|s| s.as_str() == self.script.replace("\r\n", "\n"))
                {
                    self.script_source_hash = record.source_sha256.clone();
                    self.script_original = self.script.clone();
                    self.documents.accept(
                        &self.scope,
                        self.project_id,
                        id,
                        &self.script.replace("\r\n", "\n"),
                        &record.source_sha256,
                    );
                }
            } else {
                let _ = self.remember();
                self.script_id = None;
                self.script.clear();
                self.script_original.clear();
                self.script_source_hash.clear();
            }
        }
    }
    fn clicked(&mut self, _name: &str, response: egui::Response) -> bool {
        #[cfg(test)]
        self.controls.insert(_name.into(), response.rect);
        response.clicked()
    }
}
impl Editor {
    pub(super) fn production_panel(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Scene,
        info: &Info,
        actions: &mut Vec<Action>,
    ) {
        let panel = PanelContext {
            jobs: &info.jobs,
            scene,
            assets: &info.assets,
            active: info.runtime.state != torutgen_runtime::State::Stopped,
            selection: &self.selection,
            primary: self.primary,
        };
        self.production.sync(&panel);
        self.production.assets_ui(ui, &panel, actions);
    }
    pub(super) fn behavior_panel(
        &mut self,
        ui: &mut egui::Ui,
        scene: &Scene,
        info: &Info,
        actions: &mut Vec<Action>,
    ) {
        let panel = PanelContext {
            jobs: &info.jobs,
            scene,
            assets: &info.assets,
            active: info.runtime.state != torutgen_runtime::State::Stopped,
            selection: &self.selection,
            primary: self.primary,
        };
        self.production.sync(&panel);
        self.production.behavior_ui(ui, &panel, actions);
    }
}
#[cfg(test)]
mod tests;
