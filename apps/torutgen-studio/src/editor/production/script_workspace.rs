use super::*;
impl State {
    pub(super) fn track_script(&mut self, id: Option<Uuid>) {
        self.open_scripts.retain(|old| *old != id);
        self.open_scripts.push(id);
        if self.open_scripts.len() > 12 {
            self.open_scripts.remove(0);
        }
    }
    pub(super) fn new_script_buffer(
        &mut self,
        index: usize,
        panel: &PanelContext<'_>,
    ) -> Result<()> {
        self.remember()?;
        let template = crate::script_templates::STARTERS
            .get(index)
            .ok_or_else(|| anyhow::anyhow!("SCRIPT_TEMPLATE_NOT_FOUND"))?;
        let pending = self
            .documents
            .get(&self.scope, self.project_id, None, "")
            .filter(|document| document.dirty())
            .cloned();
        self.script_id = None;
        self.script_source_hash.clear();
        self.script_path.clear();
        self.script_name = "Yeni davranış".into();
        self.script_diagnostic = None;
        self.goto_diagnostic = false;
        self.pending_script_creation = false;
        if let Some(pending) = pending {
            self.script = pending.text;
            self.script_original = pending.original;
            self.new_script_filename = pending.source_path;
            self.message="Mevcut yeni davranış taslağı geri getirildi. Başka başlangıç kodu seçmeden önce bu taslağı oluşturun veya bırakın.".into();
        } else {
            self.script = template.source.into();
            self.script_original.clear();
            self.new_script_filename = template.filename.into();
            if panel
                .scene
                .assets
                .values()
                .any(|asset| asset.source_path == self.new_script_filename)
            {
                let stem = template.filename.trim_end_matches(".rhai");
                for index in 2..=4098 {
                    let candidate = format!("{stem}-{index}.rhai");
                    if !panel
                        .scene
                        .assets
                        .values()
                        .any(|asset| asset.source_path == candidate)
                    {
                        self.new_script_filename = candidate;
                        break;
                    }
                }
            }
            self.message = template.notes.into();
        }
        self.track_script(None);
        self.scroll_script = true;
        self.remember()
    }
    pub(super) fn script_tabs(&mut self, ui: &mut egui::Ui, panel: &PanelContext<'_>) {
        let ids = self.open_scripts.clone();
        ui.horizontal_wrapped(|ui| {
            for id in ids {
                let dirty = self
                    .documents
                    .get(&self.scope, self.project_id, id, "")
                    .is_some_and(|document| document.dirty());
                let title = id
                    .and_then(|id| panel.scene.assets.get(&id))
                    .map(|asset| asset.name.as_str())
                    .unwrap_or("Yeni davranış");
                if ui
                    .selectable_label(
                        self.script_id == id,
                        format!("{title}{}", if dirty { " *" } else { "" }),
                    )
                    .clicked()
                {
                    if let Some(id) = id {
                        self.select_script(panel, id);
                    } else if let Err(error) = self.new_script_buffer(0, panel) {
                        self.message = format!("{error:#}");
                    }
                }
            }
        });
    }
    pub(super) fn attach_script(
        &self,
        panel: &PanelContext<'_>,
        id: Uuid,
        actions: &mut Vec<Action>,
    ) {
        if let Some(script) = self.script_id {
            let parameters = panel.scene.entities[&id]
                .behavior
                .as_ref()
                .map(|behavior| behavior.parameters.clone())
                .unwrap_or_default();
            actions.push(Action::Commands {
                base: panel.scene.revision,
                commands: vec![Command::SetComponent {
                    id,
                    component: Component::Behavior(torutgen_core::Behavior {
                        script,
                        enabled: true,
                        parameters,
                    }),
                }],
            });
        }
    }
    pub(in crate::editor) fn script_status(&self) -> serde_json::Value {
        json!({"asset_id":self.script_id,"source":self.script_path,"dirty":self.script.replace("\r\n","\n")!=self.script_original.replace("\r\n","\n"),"diagnostic":self.script_diagnostic,"open":self.open_scripts})
    }
}
impl Editor {
    pub fn open_script(
        &mut self,
        path: &Path,
        scene: &Scene,
        assets: &torutgen_assets::AssetLibrary,
        id: Uuid,
    ) -> Result<()> {
        self.production.remember()?;
        self.production.change_project(path, scene.project_id);
        let panel = PanelContext {
            jobs: &[],
            scene,
            assets,
            active: false,
            selection: &self.selection,
            primary: self.primary,
        };
        self.production.select_script(&panel, id);
        anyhow::ensure!(
            self.production.script_id == Some(id),
            "SCRIPT_OPEN_FAILED: previous working copy preserved"
        );
        self.run_command(UiCommand::ShowBehavior);
        Ok(())
    }
}
