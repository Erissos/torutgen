use super::*;
impl State {
    pub(in crate::editor) fn open_preview(&mut self) {
        self.large_preview = true;
    }
    pub(in crate::editor) fn preview_overlay_open(&self) -> bool {
        self.large_preview
    }
    pub(in crate::editor) fn asset_status(&self) -> serde_json::Value {
        let ready = self
            .preview_key
            .as_ref()
            .is_some_and(|(id, _)| Some(*id) == self.selected)
            && self.preview_texture.is_some()
            && !self.preview_pending;
        json!({"selected":self.selected,"preview_pending":self.preview_pending,"preview_ready":ready,"preview_window":self.large_preview,"preview_error":self.preview_error})
    }

    pub(super) fn complete_preview(
        &mut self,
        result: &serde_json::Value,
        context: &egui::Context,
    ) -> Result<()> {
        if result["project_id"] != serde_json::to_value(self.project_id)? {
            return Ok(());
        }
        let id: Uuid = serde_json::from_value(result["asset_id"].clone())?;
        let hash = result["artifact_sha256"].as_str().unwrap_or("");
        if self.selected != Some(id) || self.preview_key.as_ref() != Some(&(id, hash.into())) {
            return Ok(());
        }
        let bytes = torutgen_assets::read_bounded(
            Path::new(
                result["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("PREVIEW_PATH"))?,
            ),
            2 * 1024 * 1024,
        )?;
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(512);
        limits.max_image_height = Some(512);
        limits.max_alloc = Some(4 * 1024 * 1024);
        reader.limits(limits);
        let image = reader.decode()?.to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        self.preview_texture = Some(context.load_texture(
            format!("asset-preview-{id}-{hash}"),
            egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
            egui::TextureOptions::LINEAR,
        ));
        self.preview_pending = false;
        self.preview_error = None;
        Ok(())
    }
    pub(super) fn preview_failed(&mut self, message: String) {
        self.preview_pending = false;
        self.preview_error = Some(message);
    }
    pub(super) fn detail_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        actions: &mut Vec<Action>,
    ) {
        let Some(asset) = self.selected.and_then(|id| panel.scene.assets.get(&id)) else {
            ui.label("Önizleme ve ayrıntılar için bir varlık seçin.");
            return;
        };
        let caption = ui.strong(&asset.name);
        ui.label(format!(
            "İçe aktarılan sürüm r{} · {}",
            asset.revision, asset.license.identifier
        ));
        if asset.kind == torutgen_assets::AssetKind::Script
            && ui.button("Davranış kodunu aç").clicked()
        {
            self.select_script(panel, asset.id);
            actions.push(Action::UiCommand(UiCommand::ShowBehavior));
        }
        if matches!(
            asset.kind,
            torutgen_assets::AssetKind::Model | torutgen_assets::AssetKind::Texture
        ) {
            let key = (asset.id, asset.artifact_sha256.clone());
            if self.preview_key.as_ref() != Some(&key) {
                self.preview_key = Some(key);
                self.preview_texture = None;
                self.preview_error = None;
                self.preview_pending = true;
                actions.push(Action::Tool {
                    name: "asset_preview".into(),
                    args: json!({"project_id":panel.scene.project_id,"asset_id":asset.id}),
                });
            }
            if self.preview_texture.is_some() && ui.button("Büyük önizleme").clicked() {
                self.large_preview = true;
            }
            if let Some(texture) = &self.preview_texture {
                let original = texture.size_vec2();
                let scale = (ui.available_width().min(240.) / original.x)
                    .min(
                        (ui.clip_rect().bottom() - ui.cursor().top() - 72.).clamp(96., 240.)
                            / original.y,
                    )
                    .min(1.);
                ui.add(egui::Image::new((texture.id(), original * scale)))
                    .on_hover_text("İçe aktarılmış varlığın önizlemesi. Sahneye nesne eklemez.")
                    .labelled_by(caption.id);
            }

            if self.large_preview {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                    self.large_preview = false;
                }
                egui::Window::new(format!("Varlık önizlemesi · {}", asset.name))
                    .id(egui::Id::unique("asset-preview-window"))
                    .open(&mut self.large_preview)
                    .default_size(Vec2::new(400., 400.))
                    .max_width((ui.ctx().content_rect().width() - 40.).max(160.))
                    .max_height((ui.ctx().content_rect().height() - 70.).max(120.))
                    .show(ui.ctx(), |ui| {
                        if let Some(texture) = &self.preview_texture {
                            let original = texture.size_vec2();
                            let scale = (ui.available_width() / original.x)
                                .min(
                                    (ui.ctx().content_rect().height() - 90.).clamp(120., 400.)
                                        / original.y,
                                )
                                .max(0.1);
                            ui.add(egui::Image::new((texture.id(), original * scale)))
                                .on_hover_text("İçe aktarılmış sürüm · Esc ile kapat");
                        } else {
                            ui.label("Önizleme hazırlanıyor...");
                        }
                    });
            }
            if self.preview_pending {
                ui.spinner();
                ui.label("Önizleme hazırlanıyor...");
            }
            if let Some(error) = &self.preview_error {
                ui.colored_label(Color32::from_rgb(255, 177, 160), error);
            }
            if ui.button("Önizlemeyi yenile").clicked() {
                self.preview_key = None;
            }
        } else if asset.kind == torutgen_assets::AssetKind::Script {
            if ui.button("Davranış kodunu aç").clicked() {
                self.select_script(panel, asset.id);
                actions.push(Action::UiCommand(UiCommand::ShowBehavior));
            }
            if let Some(source) = panel.assets.scripts.get(&asset.id) {
                ui.label(
                    RichText::new(source.lines().take(8).collect::<Vec<_>>().join("\n"))
                        .monospace()
                        .small(),
                );
            }
        } else {
            ui.label(format!(
                "Ses · {:.2} saniye",
                asset.metadata.duration_seconds
            ));
        }
        ui.collapsing("Kaynak, lisans ve bağımlılıklar", |ui| {
            ui.label(&asset.source_path);
            ui.label(&asset.license.attribution);
            ui.label(&asset.license.source_url);
            ui.label(format!(
                "{} üçgen · {} doku",
                asset.metadata.triangles, asset.metadata.textures
            ));
            ui.label(format!(
                "Yerel sınırlar: {:?} → {:?}",
                asset.metadata.bounds_min, asset.metadata.bounds_max
            ));
            for dependency in &asset.dependencies {
                ui.label(&dependency.path);
            }
            ui.collapsing("Kimlik ve bütünlük", |ui| {
                ui.label(asset.id.to_string());
                ui.label(&asset.artifact_sha256);
            });
        });
    }
}
impl Editor {
    pub fn select_asset(&mut self, id: Uuid) {
        self.production.selected = Some(id);
        self.run_command(UiCommand::ShowAssets);
    }
    pub fn accept_asset_preview(&mut self, result: &serde_json::Value) -> Result<()> {
        self.production.complete_preview(result, &self.context)
    }
    pub fn asset_preview_failed(&mut self, error: String) {
        self.production.preview_failed(error);
    }
}
