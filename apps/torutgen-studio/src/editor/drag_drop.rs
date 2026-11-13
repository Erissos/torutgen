//! In-process, document-scoped drags. Source data changes only on a validated release.
use super::*;
use anyhow::{Context, ensure};
#[derive(Clone)]
pub(super) enum Content {
    Entities(Vec<Uuid>),
    Asset(Uuid),
}
#[derive(Clone)]
pub(super) struct Payload {
    pub project: Uuid,
    pub revision: u64,
    pub scope: String,
    pub content: Content,
}
impl Payload {
    pub fn new(scene: &Scene, scope: &str, content: Content) -> Self {
        Self {
            project: scene.project_id,
            revision: scene.revision,
            scope: scope.into(),
            content,
        }
    }
    pub fn action(
        &self,
        scene: &Scene,
        scope: &str,
        parent: Option<Uuid>,
        position: Option<[f32; 3]>,
    ) -> Result<Action> {
        ensure!(
            self.project == scene.project_id && self.scope == scope,
            "PROJECT_CONFLICT: drag belongs to another document"
        );
        ensure!(
            self.revision == scene.revision,
            "REVISION_CONFLICT: scene changed during drag"
        );
        if let Some(id) = parent {
            ensure!(scene.entities.contains_key(&id), "ENTITY_NOT_FOUND");
        }
        match &self.content {
            Content::Entities(ids) => {
                let commands = vec![Command::Reparent {
                    ids: ids.clone(),
                    parent,
                    keep_world: true,
                }];
                torutgen_core::plan_reparent(scene, ids, parent, true)?;
                Ok(Action::Commands {
                    base: scene.revision,
                    commands,
                })
            }
            Content::Asset(id) => {
                let asset = scene.assets.get(id).context("ASSET_NOT_FOUND")?;
                match asset.kind {
                    torutgen_assets::AssetKind::Model => {
                        let extent = Vec3::from_array(asset.metadata.bounds_max)
                            - Vec3::from_array(asset.metadata.bounds_min);
                        let scale = 2. / extent.max_element().max(0.001);
                        let mut placement = position.unwrap_or([0.; 3]);
                        if position.is_some() && parent.is_none() {
                            placement[1] -= asset.metadata.bounds_min[1] * scale;
                        }

                        Ok(Action::Tool {
                            name: "asset_instantiate".into(),
                            args: serde_json::json!({"project_id":scene.project_id,"base_revision":scene.revision,"asset_id":id,"entity_id":Uuid::new_v4(),"parent":parent,"transform":{"position":placement,"scale":vec![scale;3]}}),
                        })
                    }
                    torutgen_assets::AssetKind::Script => {
                        let id = parent.context("DROP_TARGET: drop a behavior onto an object")?;
                        ensure!(
                            scene.entities[&id].components.behavior.is_none(),
                            "BEHAVIOR_EXISTS: use the component panel to replace an existing behavior"
                        );
                        Ok(Action::Commands {
                            base: scene.revision,
                            commands: vec![Command::SetComponent {
                                id,
                                component: Component::Behavior(torutgen_core::Behavior {
                                    script: asset.id,
                                    enabled: true,
                                    parameters: Default::default(),
                                }),
                            }],
                        })
                    }
                    _ => anyhow::bail!("DROP_KIND: drag a model or behavior"),
                }
            }
        }
    }
}
pub(super) fn target(
    response: &egui::Response,
    ui: &egui::Ui,
    scene: &Scene,
    scope: &str,
    parent: Option<Uuid>,
    position: Option<[f32; 3]>,
    active: bool,
) -> Result<Option<Action>> {
    if let Some(payload) = response.dnd_hover_payload::<Payload>() {
        let result = if active {
            Err(anyhow::anyhow!("PLAY_MODE_ACTIVE"))
        } else {
            payload.action(scene, scope, parent, position)
        };
        let color = if result.is_ok() {
            ACCENT
        } else {
            Color32::from_rgb(232, 110, 110)
        };
        ui.painter().rect_stroke(
            response.rect,
            2.,
            egui::Stroke::new(2., color),
            egui::StrokeKind::Inside,
        );
        response.clone().on_hover_text(match result {
            Ok(_) => {
                if parent.is_some() {
                    "Bırak: bu nesneye bağla · dünya dönüşümü korunur".into()
                } else {
                    "Bırak: sahne köküne taşı / model yerleştir".into()
                }
            }
            Err(e) => e.to_string(),
        });
    }
    if let Some(payload) = response.dnd_release_payload::<Payload>() {
        ensure!(!active, "PLAY_MODE_ACTIVE");
        return payload.action(scene, scope, parent, position).map(Some);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_and_behavior_payloads_use_real_asset_records_and_keep_existing_behavior() {
        let mut scene: Scene = serde_json::from_str(include_str!(
            "../../../../examples/playable/harvest-run/game.scene.json"
        ))
        .unwrap();
        let model = scene
            .assets
            .values()
            .find(|a| a.kind == torutgen_assets::AssetKind::Model)
            .unwrap()
            .id;
        let script = scene
            .assets
            .values()
            .find(|a| a.kind == torutgen_assets::AssetKind::Script)
            .unwrap()
            .id;
        let parent = scene
            .entities
            .values()
            .find(|e| e.components.behavior.is_none())
            .unwrap()
            .id;
        let payload = Payload::new(&scene, "doc", Content::Asset(model));
        let Action::Tool { name, args } =
            payload.action(&scene, "doc", Some(parent), None).unwrap()
        else {
            panic!("model must instantiate")
        };
        assert_eq!(name, "asset_instantiate");
        assert_eq!(args["parent"], serde_json::json!(parent));
        let payload = Payload::new(&scene, "doc", Content::Asset(script));
        assert!(payload.action(&scene, "doc", None, None).is_err());
        let Action::Commands { commands, .. } =
            payload.action(&scene, "doc", Some(parent), None).unwrap()
        else {
            panic!("behavior must attach")
        };
        let Command::SetComponent {
            component: Component::Behavior(behavior),
            ..
        } = &commands[0]
        else {
            panic!("behavior component required")
        };
        assert_eq!(behavior.script, script);
        assert!(behavior.enabled);
        scene.entities.get_mut(&parent).unwrap().components.behavior = Some(behavior.clone());
        assert!(
            payload
                .action(&scene, "doc", Some(parent), None)
                .err()
                .expect("existing behavior must be protected")
                .to_string()
                .contains("BEHAVIOR_EXISTS")
        );
    }
    #[test]
    fn real_tree_row_pointer_drag_reparents_only_on_release_and_undoes() {
        let mut scene = Scene::default();
        let source = torutgen_core::STARTER_CUBE;
        let parent = Uuid::from_u128(500);
        let mut entity = scene.entities[&source].clone();
        entity.id = parent;
        entity.name = "Parent".into();
        entity.transform.position = [5., 0., 0.];
        scene.entities.insert(parent, entity);
        let before = scene.clone();
        let ctx = egui::Context::default();
        let mut rectangles = [Rect::NOTHING; 2];
        let mut frame = |events| {
            let mut actions = Vec::new();
            let _ = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(400., 200.))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let row = super::super::hierarchy::row_label(ui, "Child", false, true, false);
                    rectangles[0] = row.rect;
                    row.dnd_set_drag_payload(Payload::new(
                        &scene,
                        "document",
                        Content::Entities(vec![source]),
                    ));
                    let row = super::super::hierarchy::row_label(ui, "Parent", false, true, true);
                    rectangles[1] = row.rect;
                    if let Some(action) =
                        target(&row, ui, &scene, "document", Some(parent), None, false).unwrap()
                    {
                        actions.push(action);
                    }
                },
            );
            actions
        };
        frame(vec![]);
        frame(vec![]);
        // The first row begins at (8,8) and the second at y=34 in the default egui layout.
        let from = Pos2::new(60., 18.);
        let to = Pos2::new(60., 46.);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        assert!(frame(vec![egui::Event::PointerMoved(from), button(from, true)]).is_empty());
        assert!(frame(vec![egui::Event::PointerMoved(from + Vec2::new(20., 0.))]).is_empty());
        assert!(frame(vec![egui::Event::PointerMoved(to)]).is_empty());
        let mut actions = frame(vec![button(to, false)]);
        assert_eq!(
            actions.len(),
            1,
            "real pointer release must reach the parent target"
        );
        assert_eq!(scene, before);
        let Action::Commands { base, commands } = actions.remove(0) else {
            panic!("expected reparent")
        };
        let mut engine = torutgen_core::Engine::new(scene).unwrap();
        let world = engine.scene().world_matrix(source).unwrap();
        engine.apply(base, &commands, false).unwrap();
        assert_eq!(engine.scene().entities[&source].parent, Some(parent));
        assert!(
            engine
                .scene()
                .world_matrix(source)
                .unwrap()
                .abs_diff_eq(world, 0.0001)
        );
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities, before.entities);
    }
    #[test]
    fn stale_cross_document_and_cycle_drags_are_rejected() {
        let scene = Scene::default();
        let id = torutgen_core::STARTER_CUBE;
        let payload = Payload::new(&scene, "a", Content::Entities(vec![id]));
        assert!(payload.action(&scene, "b", None, None).is_err());
        assert!(payload.action(&scene, "a", Some(id), None).is_err());
        let mut changed = scene.clone();
        changed.revision += 1;
        assert!(payload.action(&changed, "a", None, None).is_err());
    }
}
