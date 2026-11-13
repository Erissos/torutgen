//! Property widgets use the discovered schema. Raw JSON remains an optional advanced view.
use super::*;
use serde_json::Value;
#[derive(Default)]
pub(in crate::editor) struct Forms {
    scope: String,
    commit: bool,
    pub message: Option<String>,
    #[cfg(test)]
    pub(in crate::editor) controls: std::collections::BTreeMap<String, Rect>,
    additions: std::collections::BTreeMap<String, (String, usize)>,
}
pub(super) fn label(key: &str) -> String {
    match key {
        "position" => "Konum",
        "rotation_degrees" => "Dönüş (derece)",
        "scale" => "Ölçek",
        "primitive" => "Geometri",
        "color" => "Renk",
        "asset" => "Model varlığı",
        "metallic" => "Metalik",
        "roughness" => "Pürüzlülük",
        "primary" => "Birincil oyun kamerası",
        "fov_degrees" => "Görüş açısı (derece)",
        "direction" => "Işık yönü",
        "intensity" => "Işık gücü",
        "linear_velocity" => "Doğrusal hız / sn",
        "angular_velocity_degrees" => "Açısal hız (derece/sn)",
        "input_speed" => "Girdi hızı",
        "mode" => "Cisim türü",
        "gravity_scale" => "Yerçekimi çarpanı",
        "lock_rotation" => "Dönüşü kilitle",
        "ccd" => "Sürekli çarpışma",
        "shape" => "Çarpışma şekli",
        "half_extents" => "Yarı boyutlar",
        "radius" => "Yarıçap",
        "half_height" => "Yarı yükseklik",
        "offset" => "Merkez farkı",
        "sensor" => "Tetikleyici (sensor)",
        "friction" => "Sürtünme",
        "restitution" => "Sekme",
        "layer" => "Çarpışma katmanı",
        "mask" => "Etkileşim maskesi",
        "speed" => "Hareket hızı",
        "jump_speed" => "Zıplama hızı",
        "gravity" => "Yerçekimi",
        "max_slope_degrees" => "En büyük eğim (derece)",
        "step_height" => "Basamak yüksekliği",
        "script" => "Davranış scripti",
        "enabled" => "Etkin",
        "parameters" => "Davranış parametreleri",
        "tags" => "Etiketler",
        "values" => "Oyun verisi",
        _ => return key.replace('_', " "),
    }
    .into()
}
pub(in crate::editor) fn component_label(name: &str) -> &str {
    match name {
        "transform" => "Konum / dönüş / ölçek",
        "mesh_renderer" => "Model ve materyal",
        "camera" => "Oyun kamerası",
        "directional_light" => "Yönlü ışık",
        "motion" => "Sürekli hareket",
        "rigid_body" => "Fizik cismi",
        "collider" => "Çarpışma",
        "character" => "Karakter kontrolü",
        "behavior" => "Oyun davranışı",
        "user_data" => "Etiketler ve oyun verisi",
        _ => name,
    }
}
fn option_label<'a>(name: &str, value: &'a str) -> &'a str {
    match (name, value) {
        ("mode", "fixed") => "Sabit",
        ("mode", "dynamic") => "Dinamik",
        ("mode", "kinematic") => "Kinematik",
        ("shape", "box") => "Kutu",
        ("shape", "sphere") => "Küre",
        ("shape", "capsule") => "Kapsül",
        ("shape", "mesh") => "Model ağı",
        ("primitive", "cube") => "Küp",
        ("primitive", "sphere") => "Küre",
        ("primitive", "plane") => "Düzlem",
        _ => value,
    }
}
struct Field<'a> {
    scene: &'a Scene,
    path: &'a str,
    depth: usize,
}
impl Forms {
    pub fn set_scope(&mut self, scope: &str) {
        if self.scope != scope {
            self.additions.clear();
            self.message = None;
        }
        self.scope = scope.into();
    }
    pub fn take_commit(&mut self) -> bool {
        std::mem::take(&mut self.commit)
    }

    fn asset_drop(
        &self,
        scene: &Scene,
        name: &str,
        payload: &crate::editor::drag_drop::Payload,
    ) -> Result<Uuid> {
        anyhow::ensure!(
            payload.project == scene.project_id && payload.scope == self.scope,
            "PROJECT_CONFLICT: asset drag belongs to another document"
        );
        anyhow::ensure!(
            payload.revision == scene.revision,
            "REVISION_CONFLICT: asset drag is stale"
        );
        let crate::editor::drag_drop::Content::Asset(id) = payload.content else {
            anyhow::bail!("DROP_KIND: choose an asset")
        };
        let asset = scene
            .assets
            .get(&id)
            .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_FOUND"))?;
        anyhow::ensure!(
            match name {
                "script" => asset.kind == torutgen_assets::AssetKind::Script,
                "asset" => asset.kind == torutgen_assets::AssetKind::Model,
                _ => true,
            },
            "ASSET_KIND: incompatible reference"
        );
        Ok(id)
    }
    pub fn edit(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        value: &mut Value,
        schema: &Value,
        scene: &Scene,
        path: &str,
    ) -> bool {
        self.field(
            ui,
            name,
            value,
            schema,
            Field {
                scene,
                path,
                depth: 0,
            },
        )
    }
    fn field(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        value: &mut Value,
        schema: &Value,
        field: Field<'_>,
    ) -> bool {
        let Field { scene, path, depth } = field;
        if depth > 8 {
            ui.label("Derin veri için gelişmiş JSON görünümünü kullanın.");
            return false;
        }
        let title = label(name);
        let mut changed = false;
        ui.push_id(path, |ui| {
            if schema["format"] == "uuid" {
                let optional = schema["type"]
                    .as_array()
                    .is_some_and(|types| types.iter().any(|t| t == "null"));
                let selected = value
                    .as_str()
                    .and_then(|s| Uuid::parse_str(s).ok())
                    .and_then(|id| scene.assets.get(&id))
                    .map(|a| a.name.as_str())
                    .unwrap_or(if optional {
                        "Varlık atanmadı"
                    } else {
                        "Varlık seçin"
                    });
                let caption = ui.label(&title);
                let response = egui::ComboBox::from_id_salt("asset-reference")
                    .width(ui.available_width())
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        if optional {
                            changed |= ui
                                .selectable_value(value, Value::Null, "Varlık atanmadı / primitif")
                                .changed();
                        }
                        let mut assets = scene
                            .assets
                            .values()
                            .filter(|a| match name {
                                "script" => a.kind == torutgen_assets::AssetKind::Script,
                                "asset" => a.kind == torutgen_assets::AssetKind::Model,
                                _ => true,
                            })
                            .collect::<Vec<_>>();
                        assets.sort_by_key(|a| a.name.to_lowercase());
                        for asset in assets {
                            let row = ui.selectable_value(value, json!(asset.id), &asset.name);
                            #[cfg(test)]
                            self.controls
                                .insert(format!("{path}/option/{}", asset.id), row.rect);
                            changed |= row.changed();
                        }
                    })
                    .response
                    .labelled_by(caption.id);
                #[cfg(test)]
                self.controls.insert(path.into(), response.rect);
                if let Some(payload) =
                    response.dnd_hover_payload::<crate::editor::drag_drop::Payload>()
                {
                    let valid = self.asset_drop(scene, name, &payload).is_ok() && ui.is_enabled();
                    ui.painter().rect_stroke(
                        response.rect,
                        2.,
                        egui::Stroke::new(
                            2.,
                            if valid {
                                ACCENT
                            } else {
                                Color32::from_rgb(232, 110, 110)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
                if ui.is_enabled()
                    && let Some(payload) =
                        response.dnd_release_payload::<crate::editor::drag_drop::Payload>()
                {
                    match self.asset_drop(scene, name, &payload) {
                        Ok(id) => {
                            *value = json!(id);
                            changed = true;
                            self.message = None;
                        }
                        Err(e) => self.message = Some(format!("{e:#}")),
                    }
                }
                self.commit |= changed;
                return;
            }
            if let Some(options) = schema["enum"].as_array() {
                ui.horizontal_wrapped(|ui| {
                    let caption = ui.label(&title);
                    let response = egui::ComboBox::from_id_salt("choice")
                        .selected_text(option_label(name, value.as_str().unwrap_or("Seçin")))
                        .show_ui(ui, |ui| {
                            for option in options {
                                let row = ui.selectable_value(
                                    value,
                                    option.clone(),
                                    option_label(name, option.as_str().unwrap_or("?")),
                                );
                                #[cfg(test)]
                                self.controls.insert(
                                    format!("{path}/option/{}", option.as_str().unwrap_or("?")),
                                    row.rect,
                                );
                                changed |= row.changed();
                            }
                        })
                        .response
                        .labelled_by(caption.id);
                    #[cfg(test)]
                    self.controls.insert(path.into(), response.rect);
                    #[cfg(not(test))]
                    let _ = response;
                });
                self.commit |= changed;
                return;
            }
            if schema["type"]
                .as_array()
                .is_some_and(|types| types.iter().any(|kind| kind == "null"))
            {
                let mut enabled = !value.is_null();
                if ui
                    .checkbox(&mut enabled, format!("{title} · değeri özelleştir"))
                    .changed()
                {
                    *value = if enabled {
                        default_for(schema)
                    } else {
                        Value::Null
                    };
                    changed = true;
                    self.commit = true;
                }
                if !enabled {
                    return;
                }
            }
            if value.is_null() {
                let mut enabled = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.checkbox(&mut enabled, &title).changed() {
                        *value = default_for(schema);
                        changed = true;
                        self.commit = true;
                    }
                    ui.label(
                        RichText::new("Varlıktan gelen varsayılan")
                            .small()
                            .color(MUTED),
                    );
                });
                return;
            }
            match value {
                Value::Bool(value) => {
                    let response = ui.checkbox(value, &title);
                    #[cfg(test)]
                    self.controls.insert(path.into(), response.rect);
                    changed |= response.changed();
                    self.commit |= response.changed();
                }
                Value::Number(number) => {
                    ui.horizontal_wrapped(|ui| {
                        let caption = ui.label(&title);
                        if schema["type"] == "integer" {
                            let mut value = number.as_u64().unwrap_or(0);
                            let minimum = schema["minimum"].as_u64().unwrap_or(0);
                            let maximum = schema["maximum"].as_u64().unwrap_or(u32::MAX as u64);
                            let response = ui
                                .add(
                                    egui::DragValue::new(&mut value)
                                        .range(minimum..=maximum)
                                        .speed(1),
                                )
                                .labelled_by(caption.id);
                            #[cfg(test)]
                            self.controls.insert(path.into(), response.rect);
                            self.commit |= response.drag_stopped() || response.lost_focus();
                            if response.changed() {
                                *number = value.into();
                                changed = true;
                            }
                        } else {
                            let mut value = number.as_f64().unwrap_or(0.);
                            let minimum = schema["minimum"].as_f64().unwrap_or(-1e6);
                            let maximum = schema["maximum"].as_f64().unwrap_or(1e6);
                            let response = ui
                                .add(
                                    egui::DragValue::new(&mut value)
                                        .range(minimum..=maximum)
                                        .speed(0.05),
                                )
                                .labelled_by(caption.id);
                            #[cfg(test)]
                            self.controls.insert(path.into(), response.rect);
                            self.commit |= response.drag_stopped() || response.lost_focus();
                            if response.changed()
                                && let Some(next) = serde_json::Number::from_f64(value)
                            {
                                *number = next;
                                changed = true;
                            }
                        }
                    });
                }
                Value::String(text) => {
                    let caption = ui.label(&title);
                    let response = ui
                        .add(
                            egui::TextEdit::singleline(text)
                                .char_limit(
                                    schema["maxLength"].as_u64().unwrap_or(4096).min(4096) as usize
                                )
                                .desired_width(f32::INFINITY),
                        )
                        .labelled_by(caption.id);
                    #[cfg(test)]
                    self.controls.insert(path.into(), response.rect);
                    changed |= response.changed();
                    self.commit |= response.lost_focus();
                }
                Value::Array(array) => {
                    if array.len() == 3 && schema["minItems"] == 3 && schema["maxItems"] == 3 {
                        if name == "color" {
                            let mut color = [
                                array[0].as_f64().unwrap_or(1.) as f32,
                                array[1].as_f64().unwrap_or(1.) as f32,
                                array[2].as_f64().unwrap_or(1.) as f32,
                            ];
                            ui.horizontal_wrapped(|ui| {
                                ui.label(&title);
                                if ui.color_edit_button_rgb(&mut color).changed() {
                                    for (i, value) in color.into_iter().enumerate() {
                                        array[i] = json!(value);
                                    }
                                    changed = true;
                                }
                            });
                        } else {
                            ui.label(&title);
                            ui.horizontal_wrapped(|ui| {
                                for (index, axis) in ["X", "Y", "Z"].into_iter().enumerate() {
                                    ui.push_id(index, |ui| {
                                        ui.label(axis);
                                        let mut value = array[index].as_f64().unwrap_or(0.);
                                        let response = ui.add(
                                            egui::DragValue::new(&mut value)
                                                .range(
                                                    schema["items"]["minimum"]
                                                        .as_f64()
                                                        .unwrap_or(-1e6)
                                                        ..=schema["items"]["maximum"]
                                                            .as_f64()
                                                            .unwrap_or(1e6),
                                                )
                                                .speed(0.05),
                                        );
                                        response.widget_info(|| {
                                            let mut info = egui::WidgetInfo::drag_value(
                                                ui.is_enabled(),
                                                value,
                                            );
                                            info.label = Some(format!("{title} {axis}"));
                                            info
                                        });
                                        #[cfg(test)]
                                        self.controls
                                            .insert(format!("{path}/{index}"), response.rect);
                                        self.commit |=
                                            response.drag_stopped() || response.lost_focus();
                                        if response.changed() {
                                            array[index] = json!(value);
                                            changed = true;
                                        }
                                    });
                                }
                            });
                        }
                    } else {
                        ui.collapsing(format!("{title} · {} öğe", array.len()), |ui| {
                            let mut remove = None;
                            for (index, item) in array.iter_mut().enumerate().take(256) {
                                ui.horizontal_wrapped(|ui| {
                                    changed |= self.field(
                                        ui,
                                        &format!("Öğe {}", index + 1),
                                        item,
                                        &schema["items"],
                                        Field {
                                            scene,
                                            path: &format!("{path}/{index}"),
                                            depth: depth + 1,
                                        },
                                    );
                                    if ui.small_button("Kaldır").clicked() {
                                        remove = Some(index);
                                    }
                                });
                            }
                            if let Some(index) = remove {
                                array.remove(index);
                                changed = true;
                                self.commit = true;
                            }
                            if array.len()
                                < schema["maxItems"].as_u64().unwrap_or(256).min(256) as usize
                                && ui.button("Öğe ekle").clicked()
                            {
                                array.push(default_for(&schema["items"]));
                                changed = true;
                                self.commit = true;
                            }
                        });
                    }
                }
                Value::Object(object) => {
                    if let Some(properties) = schema["properties"].as_object() {
                        let order = [
                            "position",
                            "rotation_degrees",
                            "scale",
                            "enabled",
                            "script",
                            "parameters",
                            "mode",
                            "shape",
                            "sensor",
                            "asset",
                            "primitive",
                            "color",
                            "speed",
                            "jump_speed",
                            "gravity",
                            "gravity_scale",
                            "max_slope_degrees",
                            "step_height",
                            "half_extents",
                            "radius",
                            "half_height",
                            "offset",
                            "primary",
                            "fov_degrees",
                            "direction",
                            "intensity",
                            "linear_velocity",
                            "angular_velocity_degrees",
                            "input_speed",
                            "lock_rotation",
                            "ccd",
                            "layer",
                            "mask",
                            "friction",
                            "restitution",
                            "metallic",
                            "roughness",
                            "tags",
                            "values",
                        ];
                        let shape = object
                            .get("shape")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        let mut fields = properties.iter().collect::<Vec<_>>();
                        fields.sort_by_key(|(key, _)| {
                            order
                                .iter()
                                .position(|name| name == key)
                                .unwrap_or(order.len())
                        });
                        for (key, property) in fields {
                            if !shape.is_empty()
                                && ((key == "half_extents" && shape != "box")
                                    || (key == "radius"
                                        && !matches!(shape.as_str(), "sphere" | "capsule"))
                                    || (key == "half_height" && shape != "capsule"))
                            {
                                continue;
                            }

                            let item = object
                                .entry(key.clone())
                                .or_insert_with(|| initial_for(property));
                            changed |= self.field(
                                ui,
                                key,
                                item,
                                property,
                                Field {
                                    scene,
                                    path: &format!("{path}/{key}"),
                                    depth: depth + 1,
                                },
                            );
                        }
                    } else {
                        ui.collapsing(format!("{title} · {} alan", object.len()), |ui| {
                            let mut remove = None;
                            for (key, item) in object.iter_mut().take(128) {
                                ui.horizontal_wrapped(|ui| {
                                    changed |= self.field(
                                        ui,
                                        key,
                                        item,
                                        &Value::Null,
                                        Field {
                                            scene,
                                            path: &format!("{path}/{key}"),
                                            depth: depth + 1,
                                        },
                                    );
                                    if ui.small_button("Alanı kaldır").clicked() {
                                        remove = Some(key.clone());
                                    }
                                });
                            }
                            if let Some(key) = remove {
                                object.remove(&key);
                                changed = true;
                                self.commit = true;
                            }
                            if self.additions.len() < 256 || self.additions.contains_key(path) {
                                let draft = self.additions.entry(path.into()).or_default();
                                ui.horizontal_wrapped(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut draft.0)
                                            .hint_text("Yeni alan adı")
                                            .char_limit(128)
                                            .desired_width(160.),
                                    );
                                    egui::ComboBox::from_id_salt("new-field-kind")
                                        .selected_text(
                                            ["Sayı", "Metin", "Aç/Kapat", "Liste", "Nesne"]
                                                [draft.1],
                                        )
                                        .show_ui(ui, |ui| {
                                            for (index, name) in
                                                ["Sayı", "Metin", "Aç/Kapat", "Liste", "Nesne"]
                                                    .into_iter()
                                                    .enumerate()
                                            {
                                                ui.selectable_value(&mut draft.1, index, name);
                                            }
                                        });
                                    if ui
                                        .add_enabled(
                                            object.len() < 128
                                                && !draft.0.trim().is_empty()
                                                && !object.contains_key(draft.0.trim()),
                                            egui::Button::new("Alan ekle"),
                                        )
                                        .clicked()
                                    {
                                        object.insert(
                                            draft.0.trim().into(),
                                            match draft.1 {
                                                0 => json!(0.),
                                                1 => json!(""),
                                                2 => json!(false),
                                                3 => json!([]),
                                                _ => json!({}),
                                            },
                                        );
                                        draft.0.clear();
                                        changed = true;
                                        self.commit = true;
                                    }
                                });
                            }
                        });
                    }
                }
                Value::Null => {}
            }
        });
        changed
    }
}
fn initial_for(schema: &Value) -> Value {
    if let Some(value) = schema.get("default") {
        return value.clone();
    }
    if schema["type"]
        .as_array()
        .is_some_and(|types| types.iter().any(|t| t == "null"))
    {
        Value::Null
    } else {
        default_for(schema)
    }
}
fn default_for(schema: &Value) -> Value {
    if let Some(value) = schema.get("default") {
        return value.clone();
    }
    if let Some(value) = schema["enum"].as_array().and_then(|values| values.first()) {
        return value.clone();
    }
    let kind = schema["type"]
        .as_str()
        .or_else(|| {
            schema["type"].as_array().and_then(|types| {
                types
                    .iter()
                    .filter_map(Value::as_str)
                    .find(|kind| *kind != "null")
            })
        })
        .unwrap_or("string");
    match kind {
        "boolean" => json!(false),
        "number" => json!(schema["minimum"].as_f64().unwrap_or(0.)),
        "integer" => json!(schema["minimum"].as_u64().unwrap_or(0)),
        "array" => json!([]),
        "object" => json!({}),
        _ => json!(""),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovered_boolean_field_changes_from_an_actual_widget_click() {
        let context = egui::Context::default();
        let mut forms = Forms::default();
        let scene = Scene::default();
        let mut value = json!({"sensor":false});
        let schema = json!({"type":"object","properties":{"sensor":{"type":"boolean"}}});
        let mut draw = |events: Vec<egui::Event>| {
            let _ = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480., 360.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    forms.edit(ui, "Collider", &mut value, &schema, &scene, "collider");
                },
            );
        };
        draw(vec![]);
        drop(draw);
        let point = forms.controls["collider/sensor"].center();
        for pressed in [true, false] {
            let _ = context.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(480., 360.))),
                    events: vec![
                        egui::Event::PointerMoved(point),
                        egui::Event::PointerButton {
                            pos: point,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: Default::default(),
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    forms.edit(ui, "Collider", &mut value, &schema, &scene, "collider");
                },
            );
        }
        assert_eq!(value["sensor"], true);
        assert_eq!(value.as_object().unwrap().len(), 1);
    }
    #[test]
    fn integer_defaults_remain_compatible_with_the_tool_schema() {
        let schema = json!({"type":"integer","minimum":1,"maximum":4294967295u64});
        let value = default_for(&schema);
        assert_eq!(value.as_u64(), Some(1));
    }
}
