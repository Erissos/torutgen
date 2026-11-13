use super::*;
impl State {
    pub(super) fn assets_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        actions: &mut Vec<Action>,
    ) {
        let scene = panel.scene;
        egui::ScrollArea::vertical().id_salt("asset-production").show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.strong("VARLIKLAR");
                if self.clicked("choose-import",ui.add_enabled(!panel.active,egui::Button::new("Dosya seç / bırak..."))){actions.push(Action::ChooseImport);}
                if self.clicked("build",ui.add_enabled(!panel.active,egui::Button::new("Bağımsız oyun paketi oluştur"))){
                    actions.push(Action::Tool{name:"project_build".into(),args:json!({"project_id":scene.project_id,"base_revision":scene.revision,"name":"my-game"})});
                }
            });
            let reveal=std::mem::take(&mut self.reveal_import);
            let import_form=egui::CollapsingHeader::new("Yeni varlık içe aktar").id_salt("asset-import-form").default_open(!self.source.is_empty()).open(reveal.then_some(true)).show(ui,|ui|{
            ui.horizontal_wrapped(|ui|{
                ui.label("Kaynak");ui.add(egui::TextEdit::singleline(&mut self.source).hint_text("assets/model.glb").desired_width(240.));
                ui.label("Ad");ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(150.));
                egui::ComboBox::from_id_salt("asset-kind").selected_text(["Model","Doku","Davranış","Ses"][self.kind]).show_ui(ui,|ui|{
                    for(i,label)in ["Model","Doku","Davranış","Ses"].into_iter().enumerate(){ui.selectable_value(&mut self.kind,i,label);}
                });
            });
            if let Some(path)=&self.external_source {ui.label(format!("Seçilen dosya: {} · İçe aktar, kaynak ve bağımlılıkların yeni proje kopyasını hazırlar. Kaynak değişmez.",path.display()));}
            ui.horizontal_wrapped(|ui|{
                ui.label("Lisans");ui.add(egui::TextEdit::singleline(&mut self.license).hint_text("CC0-1.0 / LicenseRef-...").desired_width(190.));
                ui.label("Atıf");ui.add(egui::TextEdit::singleline(&mut self.attribution).desired_width(210.));
                ui.label("Kaynak URL");ui.add(egui::TextEdit::singleline(&mut self.url).desired_width(220.));
                if self.clicked("import",ui.add_enabled(!panel.active,egui::Button::new("İçe aktar"))){
                    let args=json!({"project_id":scene.project_id,"base_revision":scene.revision,"source":self.source,"name":self.name,"kind":(["model","texture","script","audio"][self.kind]),"license":{"identifier":self.license,"attribution":self.attribution,"source_url":self.url}});
                    if let Some(path)=&self.external_source {actions.push(Action::ImportSelected{path:path.clone(),args});}else{actions.push(Action::Tool{name:"asset_import_async".into(),args});}
                }
            });
            });
            #[cfg(test)] self.controls.insert("import-settings".into(),import_form.header_response.rect);
            #[cfg(not(test))] let _=import_form;
            crate::editor::tasks::show(ui,panel.jobs,actions);
            ui.separator();

            let mut assets=scene.assets.values().collect::<Vec<_>>();assets.sort_by_key(|asset|asset.name.to_lowercase());
            if ui.available_width()>=700. {
                ui.columns(2,|columns|{let search=columns[0].add(egui::TextEdit::singleline(&mut self.asset_filter).char_limit(256).hint_text("Varlık adı veya türü ara...").desired_width(f32::INFINITY));self.clicked("asset-search",search);let query=search::key(&self.asset_filter);egui::ScrollArea::vertical().id_salt("asset-list-scroll").max_height(360.).show(&mut columns[0],|ui|self.asset_rows(ui,panel,&assets,&query,actions));self.detail_ui(&mut columns[1],panel,actions);});
            }else {
                if self.selected.is_some(){self.detail_ui(ui,panel,actions);ui.separator();}
                let search=ui.add(egui::TextEdit::singleline(&mut self.asset_filter).char_limit(256).hint_text("Varlık adı veya türü ara...").desired_width(f32::INFINITY));self.clicked("asset-search",search);let query=search::key(&self.asset_filter);
                self.asset_rows(ui,panel,&assets,&query,actions);
            }
        });
    }
    fn asset_rows(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        assets: &[&torutgen_assets::AssetRecord],
        query: &str,
        actions: &mut Vec<Action>,
    ) {
        let scene = panel.scene;
        let mut found = false;
        for asset in assets.iter().copied().filter(|a| search::matches(a, query)) {
            found = true;
            ui.push_id(asset.id,|ui|{ui.horizontal_wrapped(|ui|{
                let row=ui.add(egui::Button::selectable(self.selected==Some(asset.id),format!("{}   {}",search::kind_label(asset.kind),asset.name)).sense(egui::Sense::click_and_drag()));
                if !panel.active && matches!(asset.kind,torutgen_assets::AssetKind::Model|torutgen_assets::AssetKind::Script) {
                    row.dnd_set_drag_payload(super::super::drag_drop::Payload::new(scene,&self.scope,super::super::drag_drop::Content::Asset(asset.id)));
                    row.clone().on_hover_text("Modeli sahneye veya nesneye; davranışı hiyerarşideki nesneye sürükleyin.");
                }
                if row.clicked(){self.selected=Some(asset.id);}
                ui.label(RichText::new(if asset.kind==torutgen_assets::AssetKind::Model { format!("r{} · {} üçgen · {} doku · {}",asset.revision,asset.metadata.triangles,asset.metadata.textures,asset.license.identifier) } else { format!("r{} · {}",asset.revision,asset.license.identifier) }).small().color(MUTED));
                if asset.kind==torutgen_assets::AssetKind::Model&&self.clicked(&format!("instantiate:{}",asset.id),ui.add_enabled(!panel.active,egui::Button::new("Sahneye ekle"))){
                    let extent=Vec3::from_array(asset.metadata.bounds_max)-Vec3::from_array(asset.metadata.bounds_min);let scale=2./extent.max_element().max(0.001);
                    actions.push(Action::Tool{name:"asset_instantiate".into(),args:json!({"project_id":scene.project_id,"base_revision":scene.revision,"asset_id":asset.id,"entity_id":Uuid::new_v4(),"transform":{"scale":vec![scale;3]}})});
                }
                if self.clicked(&format!("reimport:{}",asset.id),ui.add_enabled(!panel.active,egui::Button::new("Yenile"))){
                    actions.push(Action::Tool{name:"asset_reimport_async".into(),args:json!({"project_id":scene.project_id,"base_revision":scene.revision,"asset_id":asset.id})});
                }
            });});
        }
        if !found {
            ui.label(if assets.is_empty() {
                "Henüz varlık yok. Dosya seçerek veya bırakarak içe aktarın."
            } else {
                "Eşleşen varlık bulunamadı. Adı, türü veya dosya yolunu deneyin."
            });
        }
    }
    pub(super) fn behavior_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        actions: &mut Vec<Action>,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.mode, 0, "Gelişmiş bileşen / JSON");
            ui.selectable_value(&mut self.mode, 1, "Davranış kodu");
            ui.selectable_value(&mut self.mode, 2, "Çoklu dönüşüm");
        });
        egui::ScrollArea::vertical().id_salt("behavior-production").show(ui,|ui|{
            match self.mode {
                1=>self.script_ui(ui,panel,actions),
                2=>self.transform_ui(ui,panel,actions),
                _=>if let Some(id)=panel.primary.filter(|id|panel.scene.entities.contains_key(id)){self.component_ui(ui,panel,id,actions)}else{ui.label("Bileşenlerini düzenlemek için sahneden veya hiyerarşiden bir nesne seçin.");}
            }
        });
    }
    fn script_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        actions: &mut Vec<Action>,
    ) {
        let scene = panel.scene;
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Yeni davranış", |ui| {
                for (index, template) in crate::script_templates::STARTERS.iter().enumerate() {
                    if ui
                        .button(template.title)
                        .on_hover_text(template.notes)
                        .clicked()
                    {
                        if let Err(error) = self.new_script_buffer(index, panel) {
                            self.message = format!("{error:#}");
                        }
                        ui.close();
                    }
                }
            });
        });
        self.script_tabs(ui, panel);
        if self.script_id.is_none() {
            ui.horizontal_wrapped(|ui|{
            ui.label("Yeni davranış dosyası");ui.add(egui::TextEdit::singleline(&mut self.new_script_filename).char_limit(1024).hint_text("assets/my-behavior.rhai").desired_width(240.));
            if self.clicked("create-script",ui.add_enabled(!panel.active,egui::Button::new("Yeni script oluştur"))){
                actions.push(Action::Tool{name:"script_create".into(),args:json!({"project_id":scene.project_id,"base_revision":scene.revision,"filename":self.new_script_filename,"name":std::path::Path::new(&self.new_script_filename).file_name().and_then(|s|s.to_str()).unwrap_or("Behavior"),"source":self.script,"license":{"identifier":"LicenseRef-Project-Authored","attribution":"Project-authored behavior; no separate public license granted","source_url":"local:project"}})});self.pending_script_creation=true;self.pending_script_ids=scene.assets.keys().copied().collect();
            }
        });
        }
        ui.horizontal_wrapped(|ui|{
            ui.strong("OYUN DAVRANIŞI");
            egui::ComboBox::from_id_salt("script-asset").selected_text(self.script_id.and_then(|id|scene.assets.get(&id)).map(|a|a.name.as_str()).unwrap_or("Script seçin")).show_ui(ui,|ui|{
                for asset in scene.assets.values().filter(|a|a.kind==torutgen_assets::AssetKind::Script){
                    if ui.selectable_label(self.script_id==Some(asset.id),&asset.name).clicked(){
                        self.select_script(panel,asset.id);
                    }
                }
            });
            if self.clicked("attach-script-code",ui.add_enabled(!panel.active&&self.script_id.is_some()&&panel.primary.is_some(),egui::Button::new("Seçiliye bağla")))&& let Some(id)=panel.primary{self.attach_script(panel,id,actions);}
            if self.clicked("compile",ui.button("Derle")){
                self.script_diagnostic=None;
                self.message=match torutgen_runtime::validate_script(&self.script){Ok(())=>"Derleme başarılı".into(),Err(e)=>{self.script_diagnostic=e.downcast_ref::<torutgen_runtime::ScriptDiagnostic>().and_then(|d|d.line.map(|line|(line,d.column.unwrap_or(1))));format!("{e:#}")}};
            }
            if self.clicked("save-script",ui.add_enabled(!panel.active&&self.script_id.is_some(),egui::Button::new("Davranışı kaydet"))){
                actions.push(Action::Tool{name:"script_update".into(),args:json!({"project_id":scene.project_id,"base_revision":scene.revision,"asset_id":self.script_id,"expected_source_sha256":self.script_source_hash,"source":self.script})});
            }
        });
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        if self.script.replace("\r\n", "\n") != self.script_original.replace("\r\n", "\n") {
            ui.colored_label(
                Color32::from_rgb(248, 201, 110),
                "Davranış taslağı · kaydedilmedi",
            );
        }
        for warning in &self.documents.warnings {
            ui.colored_label(Color32::from_rgb(248, 201, 110), warning);
        }
        if let Some((line, column)) = self.script_diagnostic {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    Color32::from_rgb(255, 177, 160),
                    format!("Satır {line}, sütun {column}"),
                );
                if self.clicked("goto-diagnostic", ui.button("Hata satırına git")) {
                    self.goto_diagnostic = true;
                }
            });
        }
        let previous_script = self.script.clone();
        let editor_id = ui.make_persistent_id((&self.scope, self.script_id, "behavior-source"));
        if self.goto_diagnostic
            && let Some((line, column)) = self.script_diagnostic
        {
            let index = diagnostic_character_index(&self.script, line, column);
            let mut state = egui::TextEdit::load_state(ui.ctx(), editor_id).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(
                    egui::text::CCursor::new(index),
                )));
            state.store(ui.ctx(), editor_id);
            ui.memory_mut(|memory| memory.request_focus(editor_id));
            self.goto_diagnostic = false;
        }
        let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, width: f32| {
            let mut job = syntax::highlight(text.as_str(), ui.visuals().text_color());
            job.wrap.max_width = width;
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };
        let output = egui::TextEdit::multiline(&mut self.script)
            .id(editor_id)
            .layouter(&mut layouter)
            .char_limit(128 * 1024)
            .code_editor()
            .desired_rows(8)
            .desired_width(f32::INFINITY)
            .show(ui);
        if std::mem::take(&mut self.scroll_script) {
            output.response.scroll_to_me(Some(egui::Align::Center));
        }
        if output.response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            output.response.surrender_focus();
        }
        (*output.response)
            .clone()
            .labelled_by(ui.label("Davranış kaynak kodu").id);
        if self.script.len() > 128 * 1024 {
            self.script = previous_script;
            self.message = "Script 128 KiB sınırını aşıyor; önceki metin korundu.".into();
        }
        if ui.button("Kaynak sürümüne dön...").clicked() {
            self.revert_requested = true;
        }
        if self.revert_requested {
            ui.horizontal_wrapped(|ui| {
                ui.label("Bu scriptin kaydedilmemiş metni bırakılacak.");
                if ui.button("Taslağı bırak").clicked() {
                    self.documents
                        .discard(&self.scope, self.project_id, self.script_id);
                    self.script = self
                        .script_id
                        .and_then(|id| panel.assets.scripts.get(&id))
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    self.script_original = self.script.clone();
                    if let Some(record) = self.script_id.and_then(|id| scene.assets.get(&id)) {
                        self.script_source_hash = record.source_sha256.clone();
                    }
                    self.revert_requested = false;
                    self.message = "Çalışma kopyası bırakıldı. Kaynak dosya değiştirilmedi.".into();
                }
                if ui.button("Metni koru").clicked() {
                    self.revert_requested = false;
                }
            });
        }
    }
    fn component_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        id: Uuid,
        actions: &mut Vec<Action>,
    ) {
        let scene = panel.scene;
        self.bind_component(panel, id);
        let registry = torutgen_core::component_registry();
        let entries = registry.as_array().unwrap();
        self.component_type = self.component_type.min(entries.len() - 1);
        ui.horizontal_wrapped(|ui| {
            if ui.ctx().content_rect().width() >= 760. {
                ui.strong("SEÇİLİ NESNE / TİPLİ BİLEŞEN");
            }
            egui::ComboBox::from_id_salt("generic-component")
                .selected_text(forms::component_label(
                    entries[self.component_type]["type"].as_str().unwrap(),
                ))
                .show_ui(ui, |ui| {
                    for (i, component) in entries.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.component_type,
                            i,
                            forms::component_label(component["type"].as_str().unwrap()),
                        );
                    }
                });
            self.bind_component(panel, id);
            if self.clicked(
                "apply-component",
                ui.add_enabled(!panel.active, egui::Button::new("Bileşeni uygula")),
            ) {
                self.apply_component(panel, id, actions);
            }
            if ui.ctx().content_rect().width() >= 760. {
                self.component_actions(ui, panel, id, actions);
            }
        });
        let kind: ComponentType =
            serde_json::from_value(entries[self.component_type]["type"].clone()).unwrap();
        if self.entity_draft_changes_component(id, kind) {
            ui.colored_label(Color32::from_rgb(248,201,110),"Bu bileşen Inspector çalışma kopyasında değişmiş. Gelişmiş metin korunuyor; iki taslak birbirini ezmesin diye düzenleme bekliyor.");
            if ui.button("Inspector taslağını aç").clicked() {
                actions.push(Action::Tool{name:"editor_command".into(),args:json!({"project_id":scene.project_id,"command":"show_components","component":kind})});
            }
            return;
        }
        if self.component_reload_requested {
            ui.horizontal_wrapped(|ui| {
                ui.label("Bu bileşenin uygulanmamış taslağı bırakılacak.");
                if ui.button("Bırak ve yenile").clicked() {
                    self.reload_component(panel, id);
                    self.component_reload_requested = false;
                }
                if ui.button("Taslağı koru").clicked() {
                    self.component_reload_requested = false;
                }
            });
        }
        if !self.component_message.is_empty() {
            ui.colored_label(Color32::from_rgb(255, 177, 160), &self.component_message);
        }
        self.forms.set_scope(&self.scope);
        match serde_json::from_str::<serde_json::Value>(&self.component_json) {
            Ok(mut component) => {
                if let Some(data) = component.get_mut("data") {
                    let path = format!("{}:{}:{}", scene.project_id, id, self.component_type);
                    if self.forms.edit(
                        ui,
                        "Ayarlar",
                        data,
                        &entries[self.component_type]["schema"],
                        scene,
                        &path,
                    ) {
                        self.component_json = serde_json::to_string_pretty(&component).unwrap();
                    }
                }
            }
            Err(error) => {
                ui.colored_label(
                    Color32::from_rgb(255, 177, 160),
                    format!("Taslak okunamadı: {error}. Metin gelişmiş görünümde korunuyor."),
                );
            }
        }
        if ui.ctx().content_rect().width() < 760. {
            ui.collapsing("Diğer bileşen işlemleri", |ui| {
                self.component_actions(ui, panel, id, actions);
            });
        }
        ui.collapsing("Gelişmiş · JSON", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.component_json)
                    .code_editor()
                    .char_limit(128 * 1024)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
        });
    }
    fn component_actions(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        id: Uuid,
        actions: &mut Vec<Action>,
    ) {
        let scene = panel.scene;
        let registry = torutgen_core::component_registry();
        let entries = registry.as_array().unwrap();
        if self.clicked("load-component", ui.button("Kaynağı yenile")) {
            if self.component_json != self.component_original {
                self.component_reload_requested = true;
            } else {
                self.reload_component(panel, id);
            }
        }
        if self.clicked(
            "remove-component",
            ui.add_enabled(
                !panel.active && self.component_type > 0,
                egui::Button::new("Bileşeni kaldır"),
            ),
        ) {
            let kind =
                serde_json::from_value(entries[self.component_type]["type"].clone()).unwrap();
            actions.push(Action::Commands {
                base: scene.revision,
                commands: vec![Command::RemoveComponent {
                    id,
                    component_type: kind,
                }],
            });
        }
        if self.clicked(
            "attach-script",
            ui.add_enabled(
                !panel.active && self.script_id.is_some(),
                egui::Button::new("Scripti nesneye bağla"),
            ),
        ) {
            let parameters = scene.entities[&id]
                .behavior
                .as_ref()
                .map(|b| b.parameters.clone())
                .unwrap_or_default();
            actions.push(Action::Commands {
                base: scene.revision,
                commands: vec![Command::SetComponent {
                    id,
                    component: Component::Behavior(torutgen_core::Behavior {
                        script: self.script_id.unwrap(),
                        enabled: true,
                        parameters,
                    }),
                }],
            });
        }
        if self.clicked(
            "character",
            ui.add_enabled(
                !panel.active,
                egui::Button::new("Karakter denetleyicisi ekle"),
            ),
        ) {
            actions.push(Action::Commands {
                base: scene.revision,
                commands: vec![
                    Command::SetComponent {
                        id,
                        component: Component::RigidBody(torutgen_core::RigidBody {
                            mode: torutgen_core::BodyMode::Kinematic,
                            lock_rotation: true,
                            ..Default::default()
                        }),
                    },
                    Command::SetComponent {
                        id,
                        component: Component::Collider(torutgen_core::Collider {
                            shape: torutgen_core::ColliderShape::Capsule,
                            ..Default::default()
                        }),
                    },
                    Command::SetComponent {
                        id,
                        component: Component::Character(torutgen_core::Character::default()),
                    },
                ],
            });
        }
    }
    fn transform_ui(
        &mut self,
        ui: &mut egui::Ui,
        panel: &PanelContext<'_>,
        actions: &mut Vec<Action>,
    ) {
        ui.strong(format!(
            "ÇOKLU DÖNÜŞÜM · {} nesne · yerel eksenler",
            panel.selection.len()
        ));
        ui.horizontal_wrapped(|ui| {
            ui.vertical(|ui| {
                vector_edit(ui, "Konum farkı", &mut self.delta, 0.1);
            });
            ui.vertical(|ui| {
                vector_edit(ui, "Dönüş farkı", &mut self.rotation, 1.);
            });
            ui.add(
                egui::DragValue::new(&mut self.snap)
                    .prefix("Grid ")
                    .range(0.0..=100.),
            );
            ui.add(
                egui::DragValue::new(&mut self.scale)
                    .prefix("Ölçek çarpanı ")
                    .range(0.0..=10.),
            );
            if self.clicked(
                "transform",
                ui.add_enabled(
                    !panel.active && !panel.selection.is_empty(),
                    egui::Button::new("Seçime uygula"),
                ),
            ) {
                let factor = if self.scale > 0. { self.scale } else { 1. };
                let commands = selection_roots(panel.scene, panel.selection)
                    .iter()
                    .filter_map(|id| panel.scene.entities.get(id))
                    .map(|entity| {
                        let mut transform = entity.transform.clone();
                        for i in 0..3 {
                            transform.position[i] += self.delta[i];
                            if self.snap > 0. {
                                transform.position[i] =
                                    (transform.position[i] / self.snap).round() * self.snap;
                            }
                            transform.rotation_degrees[i] += self.rotation[i];
                            transform.scale[i] *= factor;
                        }
                        Command::SetTransform {
                            id: entity.id,
                            transform,
                        }
                    })
                    .collect();
                actions.push(Action::Commands {
                    base: panel.scene.revision,
                    commands,
                });
            }
        });
    }
}

fn diagnostic_character_index(source: &str, line: usize, column: usize) -> usize {
    let mut count = 0;
    for (index, text) in source.split_inclusive('\n').enumerate() {
        if index + 1 == line {
            return count
                + column
                    .saturating_sub(1)
                    .min(text.trim_end_matches(['\r', '\n']).chars().count());
        }
        count += text.chars().count();
    }
    count
}
#[cfg(test)]
mod diagnostic_tests {
    use super::*;
    #[test]
    fn character_positions_preserve_unicode_and_crlf() {
        assert_eq!(diagnostic_character_index("şğ\r\nüç!\n", 2, 2), 5);
        assert_eq!(diagnostic_character_index("a", 100, 1), 1);
    }
}
