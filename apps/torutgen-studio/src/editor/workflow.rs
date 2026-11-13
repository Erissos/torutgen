//! Document-aware save and project transitions. Core tools remain the only source writers.
use super::*;
impl Editor {
    pub fn request_transition(&mut self, action: Action, scene_dirty: bool) -> bool {
        if let Err(error) = self
            .remember_entity()
            .and_then(|()| self.production.remember())
        {
            self.pending_transition = Some(action);
            self.transition_error = Some(format!("{error:#}"));
            return false;
        }
        let scripts = self
            .production
            .documents
            .dirty(&self.production.scope, self.production.project_id);
        let guards_scene = matches!(
            action,
            Action::Open(_) | Action::NewProject { .. } | Action::Exit
        );
        if (guards_scene && scene_dirty) || !scripts.is_empty() {
            self.pending_transition = Some(action);
            self.transition_error = None;
            false
        } else {
            true
        }
    }
    pub fn pending_action(&self) -> Option<Action> {
        self.pending_transition.clone()
    }
    pub fn take_transition(&mut self) -> Option<Action> {
        self.pending_transition.take()
    }
    pub fn cancel_transition(&mut self) {
        self.home_open = false;
        self.pending_transition = None;
        self.transition_error = None;
    }
    pub fn project_opened(&mut self) {
        self.home_open = false;
        self.transition_error = None;
    }
    pub fn activate_project(&mut self, path: &Path, scene: &Scene) {
        self.production.change_project(path, scene.project_id);
    }
    pub fn set_transition_error(&mut self, message: String) {
        self.transition_error = Some(message);
    }
    pub fn script_actions(&mut self, scene: &Scene) -> Result<Vec<Action>> {
        self.remember_entity()?;
        self.production.collect_actions(scene)
    }
    pub fn source_saved(&mut self, scene: &Scene, assets: &torutgen_assets::AssetLibrary) {
        self.production.accept_components(scene);
        for (id, source) in &assets.scripts {
            if let Some(record) = scene.assets.get(id) {
                if self.production.script_id.is_none()
                    && self.production.new_script_filename == record.source_path
                    && self.production.script.replace("\r\n", "\n") == source.as_str()
                {
                    self.production.pending_script_creation = true;
                    self.production.pending_script_ids.remove(id);
                }
                self.production.documents.accept_new(
                    &self.production.scope,
                    scene.project_id,
                    &record.source_path,
                    source,
                );
                self.production.documents.accept(
                    &self.production.scope,
                    scene.project_id,
                    *id,
                    source,
                    &record.source_sha256,
                );
            }
        }
        let panel = production::PanelContext {
            jobs: &[],
            scene,
            assets,
            active: false,
            selection: &self.selection,
            primary: self.primary,
        };
        self.production.sync(&panel);
    }
    pub fn transition_dialog(&mut self, root: &egui::Ui, info: &Info, actions: &mut Vec<Action>) {
        if self.pending_transition.is_none() {
            return;
        }
        let documents = self
            .production
            .documents
            .dirty(&self.production.scope, self.production.project_id);
        egui::Modal::new(egui::Id::unique("unsaved-transition")).show(root.ctx(), |ui| {
            ui.set_max_width(520.);
            ui.heading("Kaydedilmemiş çalışmalar var");
            if info.dirty {
                ui.label("Sahne değişiklikleri henüz proje dosyasına yazılmadı.");
            }
            egui::ScrollArea::vertical()
                .id_salt("pending-working-copies")
                .max_height(ui.ctx().content_rect().height() * 0.3)
                .show(ui, |ui| {
                    for document in &documents {
                        ui.label(format!("• {} · {}", document.name, document.source_path));
                    }
                });
            ui.label(
                "Kaydetmeden devam ederseniz çalışma kopyaları ve sahne kurtarma kaydı korunur.",
            );
            if info.runtime.state != State::Stopped {
                ui.label("Çalışma kopyalarını uygulamak için önce oyunu durdurun.");
                if ui.button("Oyunu durdur").clicked() {
                    actions.push(Action::Stop);
                }
            }
            if let Some(error) = &self.transition_error {
                ui.colored_label(Color32::from_rgb(255, 177, 160), error);
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        info.runtime.state == State::Stopped || documents.is_empty(),
                        egui::Button::new(
                            if matches!(self.pending_transition, Some(Action::Play)) {
                                "Tümünü kaydet ve oyna"
                            } else {
                                "Tümünü kaydet ve devam et"
                            },
                        ),
                    )
                    .clicked()
                {
                    actions.push(Action::SavePending);
                }
                if ui
                    .button(if matches!(self.pending_transition, Some(Action::Play)) {
                        "Taslakları koru, uygulanmış sahneyi oyna"
                    } else {
                        "Taslakları koruyarak devam et"
                    })
                    .clicked()
                {
                    actions.push(Action::KeepPending);
                }
                if ui.button("İptal · düzenlemeye dön").clicked() {
                    actions.push(Action::CancelPending);
                }
            });
        });
    }
}
