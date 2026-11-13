//! One typed property surface for all registered components. Edits stay in the Entity draft.
use super::*;
use anyhow::{Context, ensure};
use serde_json::{Value, json};
#[derive(Clone)]
struct Entry {
    kind: ComponentType,
    name: String,
    schema: Value,
    default: Component,
}
pub(super) struct Panel {
    entries: Vec<Entry>,
    forms: production::Forms,
    pub focus: Option<ComponentType>,
    pub error: Option<String>,
    pub validation_error: Option<String>,
    pub selected: Option<ComponentType>,
    pub selected_visible: bool,
    pending_focus: Option<(ComponentType, u8)>,
    last_focus_frame: u64,
    pub available: Vec<ComponentType>,
    pub conflicts: Vec<ComponentType>,
    binding: Option<(String, Uuid)>,
    #[cfg(test)]
    pub controls: BTreeMap<String, Rect>,
}
impl Default for Panel {
    fn default() -> Self {
        let entries = torutgen_core::component_registry()
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| Entry {
                kind: serde_json::from_value(entry["type"].clone()).unwrap(),
                name: entry["type"].as_str().unwrap().into(),
                schema: entry["schema"].clone(),
                default: serde_json::from_value(
                    json!({"type":entry["type"],"data":entry["default"]}),
                )
                .unwrap(),
            })
            .collect();
        Self {
            entries,
            forms: Default::default(),
            focus: None,
            error: None,
            validation_error: None,
            selected: None,
            selected_visible: false,
            pending_focus: None,
            last_focus_frame: 0,
            available: Vec::new(),
            conflicts: Vec::new(),
            binding: None,
            #[cfg(test)]
            controls: Default::default(),
        }
    }
}
pub(super) use torutgen_core::PhysicsPreset as Preset;
pub(super) struct EditContext<'a> {
    pub scene: &'a Scene,
    pub scope: &'a str,
    pub selection: &'a BTreeSet<Uuid>,
    pub conflicts: &'a BTreeSet<ComponentType>,
    pub batch_ready: bool,
}
#[derive(Clone, Copy)]
enum Operation {
    Add(ComponentType),
    Reset(ComponentType),
    Remove(ComponentType),
    Preset(Preset),
    Behavior(Uuid),
}
impl Panel {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        context: &EditContext<'_>,
        entity: &mut Entity,
        actions: &mut Vec<Action>,
    ) -> bool {
        let EditContext {
            scene,
            scope,
            selection,
            conflicts,
            batch_ready,
        } = *context;
        let multiple = selection.len() > 1;
        if self.binding.as_ref() != Some(&(scope.into(), entity.id)) {
            self.binding = Some((scope.into(), entity.id));
            self.error = None;
            self.validation_error = None;
            self.pending_focus = None;
        }
        self.forms.set_scope(scope);
        self.forms.take_commit();
        self.available.clear();
        self.conflicts = conflicts.iter().copied().collect();
        let mut commit = false;
        ui.horizontal_wrapped(|ui|{
            ui.strong("BİLEŞENLER");
            let _menu=ui.menu_button("+ Bileşen",|ui|{
                for entry in self.entries.clone().into_iter().filter(|e|e.kind!=ComponentType::Transform){
                    let label=production::component_label(&entry.name);let missing=selection.iter().any(|id|scene.entities.get(id).is_some_and(|e|!e.components.has(entry.kind)));
                    if entry.kind==ComponentType::Behavior {
                        ui.add_enabled_ui(if multiple{batch_ready&&missing}else{entity.behavior.is_none()},|ui|{let _menu=ui.menu_button(label,|ui|{
                            let mut scripts=scene.assets.values().filter(|a|a.kind==torutgen_assets::AssetKind::Script).collect::<Vec<_>>();scripts.sort_by_key(|a|a.name.to_lowercase());
                            for script in scripts{let response=ui.button(&script.name);#[cfg(test)] self.controls.insert(format!("behavior:{}",script.id),response.rect);if response.clicked(){
                                if multiple{match self.batch(context,Operation::Behavior(script.id)){Ok(action)=>actions.extend(action),Err(e)=>self.error=Some(format!("{e:#}"))}}else{entity.behavior=Some(torutgen_core::Behavior{script:script.id,enabled:true,parameters:Default::default()});commit=true;self.focus=Some(ComponentType::Behavior);}ui.close();
                            }}
                            ui.separator();if ui.button("Yeni davranış oluştur...").clicked(){actions.push(json_action(scene,"show_behavior",None,None));ui.close();}
                        });#[cfg(test)] self.controls.insert("add:behavior".into(),_menu.response.rect);});continue;
                    }
                    let response=ui.add_enabled(if multiple{batch_ready&&missing}else{!entity.components.has(entry.kind)},egui::Button::new(label));
                    #[cfg(test)] self.controls.insert(format!("add:{}",entry.name),response.rect);
                    if response.clicked(){
                        if multiple{match self.batch(context,Operation::Add(entry.kind)){Ok(action)=>{actions.extend(action);self.error=None;},Err(error)=>self.error=Some(format!("{error:#}"))}}
                        else{match self.add(scene,entity,entry.kind){Ok(())=>{commit=true;self.focus=Some(entry.kind);self.error=None;},Err(error)=>self.error=Some(format!("{error:#}"))}};ui.close();
                    }
                }
            });
            #[cfg(test)] self.controls.insert("add-menu".into(),_menu.response.rect);
            let _menu=ui.menu_button("Hazır kurulum",|ui|{
                for(name,preset,help)in [("Statik çarpışma",Preset::Static,"Model sınırlarına uyan kutu collider ve sabit gövde kurar."),("Dinamik gövde",Preset::Dynamic,"Model sınırlarına uyan kutu collider ve dinamik gövde kurar; Character kaldırılır."),("Karakter kapsülü",Preset::Character,"Kinematik gövde, kapsül ve Character birlikte kurulur; WASD denetimi Character'a geçer.")] {
                    let response=ui.add_enabled(!multiple||batch_ready,egui::Button::new(name)).on_hover_text(help);
                    #[cfg(test)] self.controls.insert(format!("preset:{name}"),response.rect);
                    if response.clicked(){
                        if multiple{match self.batch(context,Operation::Preset(preset)){Ok(action)=>{actions.extend(action);self.error=None;},Err(error)=>self.error=Some(format!("{error:#}"))}}
                        else{match apply_preset(scene,entity,preset){Ok(())=>{commit=true;self.focus=Some(if matches!(preset,Preset::Character){ComponentType::Character}else{ComponentType::RigidBody});self.error=None;},Err(error)=>self.error=Some(format!("{error:#}"))}};ui.close();}
                }
            });
            #[cfg(test)] self.controls.insert("preset-menu".into(),_menu.response.rect);
        });
        if multiple && !batch_ready {
            ui.label(RichText::new("Toplu ekleme/kurulumdan önce seçili nesnelerin açık taslaklarını uygulayın veya bırakın.").small().color(MUTED));
        }
        if let Some(error) = &self.error {
            ui.colored_label(Color32::from_rgb(255, 177, 160), error);
        }
        if let Some(kind) = self.focus.take() {
            self.selected = Some(kind);
            self.pending_focus = Some((kind, 12));
        }
        let focused = self.pending_focus.map(|(kind, _)| kind);
        self.selected_visible = false;
        let visible = self
            .entries
            .iter()
            .filter(|e| e.kind != ComponentType::Transform && entity.components.has(e.kind))
            .cloned()
            .collect::<Vec<_>>();
        for entry in visible {
            self.available.push(entry.kind);
            let blocked = conflicts.contains(&entry.kind);
            let mut remove = false;
            let mut reset = false;
            let header=egui::CollapsingHeader::new(production::component_label(&entry.name)).id_salt((scope,entity.id,entry.kind)).default_open(false).open((focused==Some(entry.kind)).then_some(true)).show(ui,|ui|{
                if blocked {
                    ui.colored_label(Color32::from_rgb(248,201,110),"Bu bileşenin gelişmiş çalışma kopyası var. İki taslak birbirini ezmesin diye bu alan korunuyor.");
                    if ui.button("Gelişmiş taslağı aç").clicked(){actions.push(json_action(scene,"show_component_json",Some(entry.kind),None));}
                }
                ui.add_enabled_ui(!blocked,|ui|{
                    let path=format!("{scope}:{}:{}",entity.id,entry.name);
                    let mut data=component_data(entity,entry.kind).unwrap();
                    if self.forms.edit(ui,&entry.name,&mut data,&entry.schema,scene,&path){
                        match serde_json::from_value::<Component>(json!({"type":entry.name,"data":data})) {
                            Ok(component)=>{entity.components.set(component);self.error=None;},Err(error)=>self.error=Some(format!("Alan okunamadı: {error}; önceki değer korundu.")),
                        }
                    }
                    commit|=self.forms.take_commit();
                    if entry.kind==ComponentType::Behavior&&let Some(behavior)=&entity.behavior&&ui.button("Davranış kodunu aç").clicked(){actions.push(json_action(scene,"show_behavior",None,Some(behavior.script)));}
                    ui.horizontal_wrapped(|ui|{
                        if ui.add_enabled(!multiple||batch_ready,egui::Button::new("Sıfırla").small()).on_hover_text("Bu bileşenin değerlerini varsayılana döndürür. Kaynak tek işlemle geri alınabilir.").clicked(){reset=true;}
                        let dependent=entity.character.is_some()&&matches!(entry.kind,ComponentType::RigidBody|ComponentType::Collider);
                        if ui.add_enabled(!multiple||batch_ready,egui::Button::new(if dependent{"Karakterle birlikte kaldır"}else{"Kaldır"}).small()).clicked(){remove=true;}
                        if ui.small_button("Gelişmiş").on_hover_text("Bileşenin JSON çalışma alanını aç").clicked(){actions.push(json_action(scene,"show_component_json",Some(entry.kind),None));}
                    });
                });
            });
            #[cfg(test)]
            self.controls.insert(
                format!("header:{}", entry.name),
                header.header_response.rect,
            );
            if self.selected == Some(entry.kind) {
                self.selected_visible = ui
                    .clip_rect()
                    .contains(header.header_response.rect.center());
            }
            if focused == Some(entry.kind) {
                header.header_response.scroll_to_me(Some(egui::Align::Min));
            }
            if header.header_response.clicked() {
                self.selected = Some(entry.kind);
                self.pending_focus = None;
            }

            if multiple && (remove || reset) {
                match self.batch(
                    context,
                    if remove {
                        Operation::Remove(entry.kind)
                    } else {
                        Operation::Reset(entry.kind)
                    },
                ) {
                    Ok(action) => {
                        actions.extend(action);
                        self.error = None;
                    }
                    Err(error) => self.error = Some(format!("{error:#}")),
                }
            } else if remove {
                if matches!(
                    entry.kind,
                    ComponentType::Collider | ComponentType::RigidBody
                ) {
                    entity.character = None;
                }
                entity.components.remove(entry.kind).unwrap();
                commit = true;
            } else if reset {
                match self.reset(scene, entity, &entry) {
                    Ok(()) => commit = true,
                    Err(error) => self.error = Some(format!("{error:#}")),
                };
            }
        }
        let frame = ui.ctx().cumulative_frame_nr();
        if self.last_focus_frame != frame {
            self.last_focus_frame = frame;
            if let Some((kind, left)) = self.pending_focus {
                self.pending_focus = left
                    .checked_sub(1)
                    .filter(|left| *left > 0)
                    .map(|left| (kind, left));
            }
        }
        if self.pending_focus.is_some() {
            ui.ctx().request_repaint();
        }
        if let Some(message) = &self.forms.message {
            ui.colored_label(Color32::from_rgb(255, 177, 160), message);
        }
        commit
    }
    fn batch(&self, context: &EditContext<'_>, operation: Operation) -> Result<Option<Action>> {
        ensure!(
            context.batch_ready,
            "INSPECTOR_DRAFT: önce açık çalışma kopyalarını uygulayın veya bırakın"
        );
        ensure!(
            !context.selection.is_empty() && context.selection.len() <= 1024,
            "INSPECTOR_LIMIT: 1..1024 nesne"
        );
        let mut candidate = context.scene.clone();
        for id in context.selection {
            let mut entity = candidate
                .entities
                .get(id)
                .context("ENTITY_NOT_FOUND")?
                .clone();
            match operation {
                Operation::Behavior(script) if entity.behavior.is_none() => {
                    entity.behavior = Some(torutgen_core::Behavior {
                        script,
                        enabled: true,
                        parameters: Default::default(),
                    });
                }
                Operation::Preset(preset) => {
                    apply_preset_unchecked(context.scene, &mut entity, preset)?
                }
                Operation::Add(kind) if !entity.components.has(kind) => {
                    if kind == ComponentType::Character {
                        apply_preset_unchecked(context.scene, &mut entity, Preset::Character)?;
                    } else {
                        let entry = self
                            .entries
                            .iter()
                            .find(|e| e.kind == kind)
                            .context("COMPONENT_TYPE")?;
                        self.reset(context.scene, &mut entity, entry)?;
                    }
                }
                Operation::Reset(kind) if entity.components.has(kind) => {
                    let entry = self
                        .entries
                        .iter()
                        .find(|e| e.kind == kind)
                        .context("COMPONENT_TYPE")?;
                    self.reset(context.scene, &mut entity, entry)?;
                }
                Operation::Remove(kind) => {
                    if matches!(kind, ComponentType::Collider | ComponentType::RigidBody) {
                        entity.character = None;
                    }
                    entity.components.remove(kind)?;
                }
                _ => (),
            }
            candidate.entities.insert(*id, entity);
        }
        candidate.validate()?;
        let changes = torutgen_core::scene_changes(context.scene, &candidate)?;
        ensure!(
            changes.len() <= 8192 && serde_json::to_vec(&changes)?.len() <= 2 * 1024 * 1024,
            "INSPECTOR_LIMIT: toplu değişiklik bütçesi"
        );
        Ok((!changes.is_empty()).then(|| Action::InspectorBatch {
            project_id: context.scene.project_id,
            scope: context.scope.into(),
            base: context.scene.revision,
            changes,
        }))
    }
    fn add(&self, scene: &Scene, entity: &mut Entity, kind: ComponentType) -> Result<()> {
        if kind == ComponentType::Character {
            return apply_preset(scene, entity, Preset::Character);
        }
        let entry = self
            .entries
            .iter()
            .find(|e| e.kind == kind)
            .context("COMPONENT_TYPE")?;
        self.reset(scene, entity, entry)
    }
    fn reset(&self, scene: &Scene, entity: &mut Entity, entry: &Entry) -> Result<()> {
        let mut component = entry.default.clone();
        match &mut component {
            Component::Collider(c) => *c = fitted_collider(scene, entity, false)?,
            Component::RigidBody(b) if entity.character.is_some() => {
                b.mode = torutgen_core::BodyMode::Kinematic
            }
            Component::Behavior(b) => {
                b.script = entity
                    .behavior
                    .as_ref()
                    .map(|b| b.script)
                    .or_else(|| {
                        scene
                            .assets
                            .values()
                            .filter(|a| a.kind == torutgen_assets::AssetKind::Script)
                            .min_by_key(|a| a.name.to_lowercase())
                            .map(|a| a.id)
                    })
                    .context(
                        "Davranış varlığı yok. Davranış kodu sekmesinden bir script oluşturun.",
                    )?
            }
            _ => (),
        }
        entity.components.set(component);
        Ok(())
    }
}
fn json_action(
    scene: &Scene,
    command: &str,
    component: Option<ComponentType>,
    script: Option<Uuid>,
) -> Action {
    let mut args = json!({"project_id":scene.project_id,"command":command});
    if let Some(kind) = component {
        args["component"] = json!(kind);
    }
    if let Some(id) = script {
        args["script_id"] = json!(id);
    }
    Action::Tool {
        name: "editor_command".into(),
        args,
    }
}
fn component_data(entity: &Entity, kind: ComponentType) -> Result<Value> {
    let value = serde_json::to_value(&entity.components)?;
    let name = serde_json::to_value(kind)?;
    Ok(value[name.as_str().unwrap()].clone())
}
fn apply_preset_unchecked(scene: &Scene, entity: &mut Entity, preset: Preset) -> Result<()> {
    *entity = torutgen_core::physics_preset_entity(scene, entity, preset)?;
    Ok(())
}
fn apply_preset(scene: &Scene, entity: &mut Entity, preset: Preset) -> Result<()> {
    let next = torutgen_core::physics_preset_entity(scene, entity, preset)?;
    let mut candidate = scene.clone();
    candidate.entities.insert(next.id, next.clone());
    candidate.validate()?;
    *entity = next;
    Ok(())
}
fn fitted_collider(
    scene: &Scene,
    entity: &Entity,
    capsule: bool,
) -> Result<torutgen_core::Collider> {
    torutgen_core::fitted_collider(scene, entity, capsule)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Scene {
        let mut scene = Scene::default();
        let sample: Scene = serde_json::from_str(include_str!(
            "../../../../examples/playable/harvest-run/game.scene.json"
        ))
        .unwrap();
        scene.assets = sample.assets;
        scene
    }
    fn frame(
        ctx: &egui::Context,
        panel: &mut Panel,
        scene: &Scene,
        entity: &mut Entity,
        selection: &BTreeSet<Uuid>,
        conflicts: &BTreeSet<ComponentType>,
        events: Vec<egui::Event>,
    ) -> (bool, Vec<Action>) {
        panel.controls.clear();
        panel.forms.controls.clear();
        let mut commit = false;
        let mut actions = Vec::new();
        let _ = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(660., 1800.))),
                events,
                ..Default::default()
            },
            |ui| {
                ui.set_max_width(360.);
                commit = panel.show(
                    ui,
                    &EditContext {
                        scene,
                        scope: "document",
                        selection,
                        conflicts,
                        batch_ready: true,
                    },
                    entity,
                    &mut actions,
                );
            },
        );
        (commit, actions)
    }
    fn click(
        ctx: &egui::Context,
        panel: &mut Panel,
        scene: &Scene,
        entity: &mut Entity,
        name: &str,
    ) -> (bool, Vec<Action>) {
        let ids = BTreeSet::from([entity.id]);
        let conflicts = BTreeSet::new();
        frame(ctx, panel, scene, entity, &ids, &conflicts, vec![]);
        frame(ctx, panel, scene, entity, &ids, &conflicts, vec![]);
        let rect = panel
            .controls
            .get(name)
            .or_else(|| panel.forms.controls.get(name))
            .copied()
            .unwrap_or_else(|| panic!("missing {name}"));
        let pos = rect.center();
        assert!(
            Rect::from_min_size(Pos2::ZERO, Vec2::new(660., 1800.)).contains(pos),
            "unreachable {name}: {rect:?}"
        );
        frame(
            ctx,
            panel,
            scene,
            entity,
            &ids,
            &conflicts,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        frame(
            ctx,
            panel,
            scene,
            entity,
            &ids,
            &conflicts,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        )
    }
    #[test]
    fn every_registered_optional_component_has_a_real_inspector_header() {
        let mut scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        let script = scene
            .assets
            .values()
            .find(|a| a.kind == torutgen_assets::AssetKind::Script)
            .unwrap()
            .id;
        let mut panel = Panel::default();
        let entity = scene.entities.get_mut(&id).unwrap();
        for entry in &panel.entries {
            let mut component = entry.default.clone();
            match &mut component {
                Component::Behavior(b) => b.script = script,
                Component::RigidBody(b) => b.mode = torutgen_core::BodyMode::Kinematic,
                _ => (),
            };
            entity.components.set(component);
        }
        scene.validate().unwrap();
        let mut edited = scene.entities[&id].clone();
        frame(
            &egui::Context::default(),
            &mut panel,
            &scene,
            &mut edited,
            &BTreeSet::from([id]),
            &BTreeSet::new(),
            vec![],
        );
        assert_eq!(panel.available.len(), 9);
        for entry in panel
            .entries
            .iter()
            .filter(|e| e.kind != ComponentType::Transform)
        {
            assert!(
                panel
                    .controls
                    .contains_key(&format!("header:{}", entry.name)),
                "{} is hidden",
                entry.name
            );
        }
    }
    #[test]
    fn clicking_sensor_changes_the_draft_then_commits_and_undoes_as_one_change() {
        let mut scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        scene.entities.get_mut(&id).unwrap().collider = Some(Default::default());
        let original = scene.entities[&id].clone();
        let mut edited = original.clone();
        let mut panel = Panel {
            focus: Some(ComponentType::Collider),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        let (commit, _) = click(
            &ctx,
            &mut panel,
            &scene,
            &mut edited,
            &format!("document:{id}:collider/sensor"),
        );
        assert!(commit);
        assert!(edited.collider.as_ref().unwrap().sensor);
        assert_eq!(scene.entities[&id], original);
        let mut engine = torutgen_core::Engine::new(scene.clone()).unwrap();
        let ids = BTreeSet::from([id]);
        let changes = entity_changes(
            &scene,
            &original,
            &edited,
            &ids,
            &BTreeMap::from([(id, original.clone())]),
            &ids,
        )
        .unwrap();
        engine
            .apply_changes(scene.revision, &changes, false, false)
            .unwrap();
        assert!(
            engine.scene().entities[&id]
                .collider
                .as_ref()
                .unwrap()
                .sensor
        );
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities[&id], original);
    }
    #[test]
    fn actual_model_selector_handles_missing_nullable_fields_without_invalid_uuid() {
        let scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        let model = scene
            .assets
            .values()
            .find(|a| a.kind == torutgen_assets::AssetKind::Model)
            .unwrap()
            .id;
        let mut edited = scene.entities[&id].clone();
        let mut panel = Panel {
            focus: Some(ComponentType::MeshRenderer),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        click(
            &ctx,
            &mut panel,
            &scene,
            &mut edited,
            &format!("document:{id}:mesh_renderer/asset"),
        );
        click(
            &ctx,
            &mut panel,
            &scene,
            &mut edited,
            &format!("document:{id}:mesh_renderer/asset/option/{model}"),
        );
        assert_eq!(edited.mesh_renderer.as_ref().unwrap().asset, Some(model));
        assert!(edited.mesh_renderer.as_ref().unwrap().metallic.is_none());
        assert!(edited.mesh_renderer.as_ref().unwrap().roughness.is_none());
        assert!(panel.error.is_none());
    }
    #[test]
    fn actual_character_preset_menu_builds_dependencies_and_a_playable_collider() {
        let mut scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        scene.entities.get_mut(&id).unwrap().transform.position = [0., 2., 0.];
        let mut edited = scene.entities[&id].clone();
        let ctx = egui::Context::default();
        let mut panel = Panel::default();
        click(&ctx, &mut panel, &scene, &mut edited, "preset-menu");
        let (commit, _) = click(
            &ctx,
            &mut panel,
            &scene,
            &mut edited,
            "preset:Karakter kapsülü",
        );
        assert!(commit);
        assert!(edited.character.is_some());
        assert_eq!(
            edited.rigid_body.as_ref().unwrap().mode,
            torutgen_core::BodyMode::Kinematic
        );
        assert_eq!(
            edited.collider.as_ref().unwrap().shape,
            torutgen_core::ColliderShape::Capsule
        );
        let mut floor = scene.entities[&id].clone();
        floor.id = Uuid::from_u128(2);
        floor.transform = Transform {
            position: [0., -0.1, 0.],
            scale: [10., 0.1, 10.],
            ..Default::default()
        };
        floor.collider = Some(Default::default());
        scene.entities.insert(floor.id, floor);
        scene.entities.insert(id, edited);
        let mut runtime = torutgen_runtime::Runtime::default();
        let session = runtime.start(&scene).unwrap();
        runtime.pause(session).unwrap();
        runtime.step(session, 90).unwrap();
        assert!((runtime.scene().unwrap().world_matrix(id).unwrap().w_axis.y - 1.01).abs() < 0.05);
    }
    #[test]
    fn mixed_model_batch_fits_each_mesh_and_requires_a_clear_working_copy() {
        let mut scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        let other = Uuid::from_u128(2);
        let model = scene
            .assets
            .values()
            .find(|a| a.kind == torutgen_assets::AssetKind::Model)
            .unwrap()
            .id;
        let mut entity = scene.entities[&id].clone();
        entity.id = other;
        entity.mesh_renderer.as_mut().unwrap().asset = Some(model);
        entity.transform.position = [3., 2., 0.];
        scene.entities.insert(other, entity);
        let original = scene.clone();
        let ids = BTreeSet::from([id, other]);
        let panel = Panel::default();
        let conflicts = BTreeSet::new();
        let mut context = EditContext {
            scene: &scene,
            scope: "document",
            selection: &ids,
            conflicts: &conflicts,
            batch_ready: true,
        };
        let action = panel
            .batch(&context, Operation::Preset(Preset::Dynamic))
            .unwrap()
            .unwrap();
        let Action::InspectorBatch { base, changes, .. } = action else {
            panic!("batch required")
        };
        assert_eq!(scene, original);
        let mut engine = torutgen_core::Engine::new(scene.clone()).unwrap();
        engine.apply_changes(base, &changes, false, false).unwrap();
        let a = engine.scene().entities[&id].collider.as_ref().unwrap();
        let b = engine.scene().entities[&other].collider.as_ref().unwrap();
        assert_ne!(a.half_extents, b.half_extents);
        assert_eq!(a.half_extents, [1.; 3]);
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities, original.entities);
        context.batch_ready = false;
        assert!(
            panel
                .batch(&context, Operation::Preset(Preset::Dynamic))
                .is_err()
        );
    }
    #[test]
    fn advanced_component_draft_blocks_the_same_inspector_fields() {
        let mut scene = fixture();
        let id = torutgen_core::STARTER_CUBE;
        scene.entities.get_mut(&id).unwrap().collider = Some(Default::default());
        let mut entity = scene.entities[&id].clone();
        let mut panel = Panel {
            focus: Some(ComponentType::Collider),
            ..Default::default()
        };
        let before = entity.clone();
        let ctx = egui::Context::default();
        let ids = BTreeSet::from([id]);
        let conflicts = BTreeSet::from([ComponentType::Collider]);
        frame(
            &ctx,
            &mut panel,
            &scene,
            &mut entity,
            &ids,
            &conflicts,
            vec![],
        );
        frame(
            &ctx,
            &mut panel,
            &scene,
            &mut entity,
            &ids,
            &conflicts,
            vec![],
        );
        let pos = panel.forms.controls[&format!("document:{id}:collider/sensor")].center();
        frame(
            &ctx,
            &mut panel,
            &scene,
            &mut entity,
            &ids,
            &conflicts,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: Default::default(),
                },
            ],
        );
        let (commit, actions) = frame(
            &ctx,
            &mut panel,
            &scene,
            &mut entity,
            &ids,
            &conflicts,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            }],
        );
        assert!(!commit);
        assert!(actions.is_empty());
        assert_eq!(entity, before);
        assert_eq!(panel.conflicts, vec![ComponentType::Collider]);
    }
    #[test]
    fn actual_asset_drag_into_the_reference_field_respects_document_scope() {
        for (scope, accepted) in [("document", true), ("other document", false)] {
            let scene = fixture();
            let model = scene
                .assets
                .values()
                .find(|a| a.kind == torutgen_assets::AssetKind::Model)
                .unwrap()
                .id;
            let id = torutgen_core::STARTER_CUBE;
            let ids = BTreeSet::from([id]);
            let conflicts = BTreeSet::new();
            let mut entity = scene.entities[&id].clone();
            let mut panel = Panel {
                focus: Some(ComponentType::MeshRenderer),
                ..Default::default()
            };
            let ctx = egui::Context::default();
            let mut rectangles = [Rect::NOTHING; 2];
            let mut draw = |events| {
                let mut commit = false;
                let _ = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(660., 1800.))),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_max_width(360.);
                        let source = ui
                            .add(egui::Button::new("Model source").sense(Sense::click_and_drag()));
                        rectangles[0] = source.rect;
                        source.dnd_set_drag_payload(super::super::drag_drop::Payload::new(
                            &scene,
                            scope,
                            super::super::drag_drop::Content::Asset(model),
                        ));
                        commit = panel.show(
                            ui,
                            &EditContext {
                                scene: &scene,
                                scope: "document",
                                selection: &ids,
                                conflicts: &conflicts,
                                batch_ready: true,
                            },
                            &mut entity,
                            &mut Vec::new(),
                        );
                        rectangles[1] =
                            panel.forms.controls[&format!("document:{id}:mesh_renderer/asset")];
                    },
                );
                (commit, rectangles)
            };
            draw(vec![]);
            let (_, rects) = draw(vec![]);
            let from = rects[0].center();
            let to = rects[1].center();
            let button = |pos, pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            draw(vec![egui::Event::PointerMoved(from), button(from, true)]);
            draw(vec![egui::Event::PointerMoved(from + Vec2::new(20., 0.))]);
            draw(vec![egui::Event::PointerMoved(to)]);
            let (commit, _) = draw(vec![button(to, false)]);
            assert_eq!(
                entity.mesh_renderer.as_ref().unwrap().asset,
                accepted.then_some(model)
            );
            assert_eq!(commit, accepted);
            assert_eq!(panel.forms.message.is_none(), accepted);
        }
    }
}
