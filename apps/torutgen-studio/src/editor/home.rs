//! Project entry points and local connection guidance; no embedded provider or account required.
use super::*;
impl Editor {
    pub(crate) fn choose_file(&mut self, purpose: crate::picker::Purpose, path: &Path) {
        if let Err(error) = self.picker.request(purpose, path) {
            self.transition_error = Some(error);
        }
    }
    pub(super) fn poll_picker(&mut self, actions: &mut Vec<Action>) {
        if let Some((purpose, result)) = self.picker.poll() {
            match result {
                Ok(Some(path)) => match purpose {
                    crate::picker::Purpose::Open => actions.push(Action::Open(path)),
                    crate::picker::Purpose::SaveAs => actions.push(Action::SaveAs(path)),
                    crate::picker::Purpose::New(template) => {
                        actions.push(Action::NewProject { path, template })
                    }
                    crate::picker::Purpose::Import => {
                        self.production.set_selected_file(path, &self.project_dir);
                        self.layout.tab = 4;
                        self.layout.bottom = true;
                    }
                },
                Ok(None) => {}
                Err(error) => self.transition_error = Some(error),
            }
        }
    }
    pub(super) fn home_dialog(
        &mut self,
        root: &egui::Ui,
        scene: &Scene,
        info: &Info,
        actions: &mut Vec<Action>,
    ) {
        if !self.home_open {
            return;
        }
        egui::Modal::new(egui::Id::unique("project-home")).show(root.ctx(), |ui| {
            ui.set_width(560f32.min((ui.ctx().content_rect().width() - 64.).max(240.)));
            egui::ScrollArea::vertical()
                .max_height((ui.ctx().content_rect().height() - 90.).max(100.))
                .show(ui, |ui| {
                    ui.heading("TÖRÜTGEN · Projeye başla");
                    ui.label(
                        "Bir örneği kendi projenize kopyalayın veya boş bir 3B proje oluşturun.",
                    );
                    ui.add_space(10.);
                    for template in [
                        crate::templates::Template::Empty,
                        crate::templates::Template::HarvestRun,
                        crate::templates::Template::IslandRelay,
                    ] {
                        if ui
                            .add_enabled(
                                !self.picker.busy,
                                egui::Button::new(template.title())
                                    .min_size(Vec2::new(ui.available_width(), 36.)),
                            )
                            .clicked()
                        {
                            self.choose_file(crate::picker::Purpose::New(template), &info.project);
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                !self.picker.busy,
                                egui::Button::new("Var olan projeyi aç..."),
                            )
                            .clicked()
                        {
                            self.choose_file(crate::picker::Purpose::Open, &info.project);
                        }
                        if ui.button("Dış AI bağlantısını hazırla").clicked() {
                            self.home_open = false;
                            self.layout.bottom = true;
                            self.layout.tab = 2;
                        }
                        if ui.button("Sahneye dön").clicked() {
                            self.home_open = false;
                        }
                    });
                    if self.picker.busy {
                        ui.spinner();
                        ui.label("Dosya seçici açık. İptal etmek çalışma sahnesini değiştirmez.");
                    }
                    if !self.layout.recent_projects.is_empty() {
                        ui.separator();
                        ui.strong("Son projeler");
                        for path in self.layout.recent_projects.clone().into_iter().take(8) {
                            let name = format!(
                                "{} / {}",
                                path.parent()
                                    .and_then(Path::file_name)
                                    .unwrap_or_default()
                                    .to_string_lossy(),
                                path.file_name().unwrap_or_default().to_string_lossy()
                            );
                            if ui
                                .add_enabled(
                                    path.is_file() && !self.picker.busy,
                                    egui::Button::new(name),
                                )
                                .on_hover_text(path.to_string_lossy())
                                .clicked()
                            {
                                actions.push(Action::Open(path));
                            }
                        }
                    }
                    ui.separator();
                    ui.label(format!(
                        "Şu an: {} nesne · {} varlık · {}",
                        scene.entities.len(),
                        scene.assets.len(),
                        if info.dirty {
                            "sahne kaydedilmedi"
                        } else {
                            "sahne diskte"
                        }
                    ));
                    if let Some(error) = &self.transition_error {
                        ui.colored_label(Color32::from_rgb(255, 177, 160), error);
                    }
                });
        });
    }
    pub(super) fn connection_setup(&self, ui: &mut egui::Ui, info: &Info) {
        ui.strong("1 · Kendi MCP istemcinizi bağlayın");
        ui.label("Yapılandırmayı istemcinizin MCP ayarlarına ekleyin. Bu bağlantı açık Studio oturumuna gider; motor model veya API anahtarı istemez.");
        if ui
            .button("Açık Studio için MCP yapılandırmasını kopyala")
            .clicked()
            && let Ok(executable) = std::env::current_exe()
        {
            let config = serde_json::json!({"mcpServers":{"torutgen":{"command":executable,"args":["--mcp","--connect",info.endpoint,"--project",info.project,"--output-dir",self.settings_path.parent().unwrap_or(Path::new("."))]}}});
            ui.ctx()
                .copy_text(serde_json::to_string_pretty(&config).unwrap());
        }
        ui.label(if info.clients.is_empty() {
            "2 · Bağlantı bekleniyor. İstemcide tools/list çağrısını çalıştırın."
        } else {
            "2 · Bağlantı kuruldu. İstemci scene_inspect ile güncel projeyi okuyabilir."
        });
        ui.label("3 · Görev kapsamını istemcinizde belirleyin. Sahne değişikliği, test doğrulaması ve dosya kaydı ayrı sonuçlardır.");
        ui.collapsing("İlk görev için örnek isteği kopyala",|ui|{
            let prompt="TÖRÜTGEN projesini scene_inspect ve component_types ile incele. Mevcut nesneleri koruyarak üç farklı renkli nesne ekle. Önce task_propose ile alan farklarını hazırla ve göster; ardından seçilen alanları task_apply ile uygula. task_validate ile 60 adımlık izole hata denetimi çalıştır; task_inspect içindeki sonucu ve kaynak güncelliğini bildir. Dosyaya kaydettiysen sonucu açıkça belirt.";
            ui.label(prompt);if ui.button("Örnek isteği kopyala").clicked(){ui.ctx().copy_text(prompt.into());}
        });
    }
}
