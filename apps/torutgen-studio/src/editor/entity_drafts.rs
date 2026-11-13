//! Inspector buffers use the same durable working-copy store as scripts and components.
use super::*;
use anyhow::{Context, ensure};
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntityRecord {
    pub entity: Entity,
    pub selection: BTreeSet<Uuid>,
    pub targets: BTreeMap<Uuid, Entity>,
    pub roots: BTreeSet<Uuid>,
}
fn local_changes(before: &Entity, after: &Entity) -> Result<Vec<torutgen_core::Change>> {
    let first = Scene {
        entities: BTreeMap::from([(before.id, before.clone())]),
        ..Scene::default()
    };
    let mut second = first.clone();
    second.entities.insert(after.id, after.clone());
    torutgen_core::scene_changes(&first, &second)
}

#[cfg(test)]
mod inspector_role_tests {
    use super::*;
    #[test]
    fn primary_camera_is_unique_under_multi_edit_and_other_camera_fields_survive() {
        let mut scene = Scene::default();
        let id = torutgen_core::STARTER_CUBE;
        let other = Uuid::from_u128(2);
        scene.entities.get_mut(&id).unwrap().camera = Some(torutgen_core::SceneCamera::default());
        let mut second = scene.entities[&id].clone();
        second.id = other;
        second.name = "Keep this camera".into();
        second.camera.as_mut().unwrap().primary = true;
        second.camera.as_mut().unwrap().fov_degrees = 123.;
        scene.entities.insert(other, second);
        let before = scene.clone();
        let original = scene.entities[&id].clone();
        let mut edited = original.clone();
        edited.camera.as_mut().unwrap().primary = true;
        let ids = BTreeSet::from([id, other]);
        let targets = scene.entities.clone();
        let changes = entity_changes(&scene, &original, &edited, &ids, &targets, &ids).unwrap();
        let mut engine = torutgen_core::Engine::new(scene).unwrap();
        engine.apply_changes(0, &changes, false, false).unwrap();
        assert!(
            engine.scene().entities[&id]
                .camera
                .as_ref()
                .unwrap()
                .primary
        );
        assert!(
            !engine.scene().entities[&other]
                .camera
                .as_ref()
                .unwrap()
                .primary
        );
        assert_eq!(
            engine.scene().entities[&other]
                .camera
                .as_ref()
                .unwrap()
                .fov_degrees,
            123.
        );
        assert_eq!(engine.scene().entities[&other].name, "Keep this camera");
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities, before.entities);
    }
    #[test]
    fn adding_a_component_to_mixed_selection_preserves_existing_component_settings() {
        let mut scene = Scene::default();
        let id = torutgen_core::STARTER_CUBE;
        let other = Uuid::from_u128(2);
        let mut second = scene.entities[&id].clone();
        second.id = other;
        second.collider = Some(torutgen_core::Collider {
            sensor: true,
            half_extents: [0.2; 3],
            ..Default::default()
        });
        scene.entities.insert(other, second);
        let original = scene.entities[&id].clone();
        let mut edited = original.clone();
        edited.collider = Some(Default::default());
        let ids = BTreeSet::from([id, other]);
        let targets = scene.entities.clone();
        let changes = entity_changes(&scene, &original, &edited, &ids, &targets, &ids).unwrap();
        let mut engine = torutgen_core::Engine::new(scene).unwrap();
        engine.apply_changes(0, &changes, false, false).unwrap();
        assert!(
            engine.scene().entities[&other]
                .collider
                .as_ref()
                .unwrap()
                .sensor
        );
        assert_eq!(
            engine.scene().entities[&other]
                .collider
                .as_ref()
                .unwrap()
                .half_extents,
            [0.2; 3]
        );
        assert!(engine.scene().entities[&id].collider.is_some());
    }
}
/// Primary fields are three-way checked. Relative group transforms use independent roots only.
pub(crate) fn entity_changes(
    scene: &Scene,
    original: &Entity,
    edited: &Entity,
    selection: &BTreeSet<Uuid>,
    targets: &BTreeMap<Uuid, Entity>,
    roots: &BTreeSet<Uuid>,
) -> Result<Vec<torutgen_core::Change>> {
    ensure!(
        original.id == edited.id && selection.contains(&edited.id),
        "DRAFT_ENTITY_ID"
    );
    ensure!(
        selection.len() <= 1024,
        "DRAFT_LIMIT: at most 1024 inspector targets"
    );
    let current = scene
        .entities
        .get(&edited.id)
        .context("DRAFT_ENTITY_MISSING: working copy retained")?;
    if original.transform != edited.transform {
        ensure!(
            current.parent == original.parent,
            "TRANSFORM_PARENT_CONFLICT: parent changed; working copy retained"
        );
    }
    ensure!(
        targets.get(&original.id) == Some(original)
            && roots.is_subset(selection)
            && targets.len() == selection.len()
            && selection
                .iter()
                .all(|id| targets.get(id).is_some_and(|entity| entity.id == *id)),
        "DRAFT_ENTITY_ID: incomplete group snapshot"
    );
    if original.transform != edited.transform {
        ensure!(
            selection_roots(scene, selection)
                .into_iter()
                .collect::<BTreeSet<_>>()
                == *roots,
            "TRANSFORM_PARENT_CONFLICT: group hierarchy changed; working copy retained"
        );
    }

    let mut changes = local_changes(original, edited)?;
    if !roots.contains(&edited.id) {
        changes.retain(|c| c.path.get(3).is_none_or(|key| key != "transform"));
    }
    let primary = changes.clone();
    for id in selection.iter().copied().filter(|id| *id != edited.id) {
        let other = targets
            .get(&id)
            .context("DRAFT_ENTITY_MISSING: group target removed; working copy retained")?;
        let value = serde_json::to_value(other)?;
        for change in &primary {
            let field = change.path.get(2).map(String::as_str);
            if !matches!(field, Some("visible" | "components"))
                || change.path.get(3).is_some_and(|key| key == "transform")
            {
                continue;
            }
            if change.path.len() > 4
                && value
                    .get("components")
                    .and_then(|v| v.get(&change.path[3]))
                    .is_none()
            {
                continue;
            }
            // Primary-camera role is unique, not a shared multi-selection property.
            if change.path.get(3).is_some_and(|v| v == "camera")
                && change.path.get(4).is_some_and(|v| v == "primary")
            {
                continue;
            }
            if change.path.len() == 4
                && change.before.is_none()
                && value
                    .get("components")
                    .and_then(|v| v.get(&change.path[3]))
                    .is_some()
            {
                continue;
            }
            let mut copy = change.clone();
            copy.path[1] = id.to_string();
            copy.before = copy
                .path
                .iter()
                .skip(2)
                .try_fold(&value, |v, key| v.get(key))
                .cloned();
            if copy.path.len() == 4
                && copy.path[3] == "camera"
                && let Some(data) = copy.after.as_mut().and_then(|v| v.as_object_mut())
            {
                data.insert("primary".into(), serde_json::json!(false));
            }
            changes.push(copy);
        }
        if original.transform != edited.transform && roots.contains(&id) {
            ensure!(
                scene
                    .entities
                    .get(&id)
                    .is_some_and(|current| current.parent == other.parent),
                "TRANSFORM_PARENT_CONFLICT: group parent changed; working copy retained"
            );
            let mut desired = other.clone();
            let delta = Vec3::from_array(edited.transform.position)
                - Vec3::from_array(original.transform.position);
            let rotation = Vec3::from_array(edited.transform.rotation_degrees)
                - Vec3::from_array(original.transform.rotation_degrees);
            let ratio = Vec3::from_array(edited.transform.scale)
                / Vec3::from_array(original.transform.scale);
            desired.transform.position =
                (Vec3::from_array(other.transform.position) + delta).to_array();
            desired.transform.rotation_degrees =
                (Vec3::from_array(other.transform.rotation_degrees) + rotation).to_array();
            desired.transform.scale = (Vec3::from_array(other.transform.scale) * ratio).to_array();
            changes.extend(local_changes(other, &desired)?);
        }
    }
    if edited.camera.as_ref().is_some_and(|camera| camera.primary)
        && !original
            .camera
            .as_ref()
            .is_some_and(|camera| camera.primary)
    {
        for entity in scene
            .entities
            .values()
            .filter(|e| e.id != edited.id && e.camera.as_ref().is_some_and(|c| c.primary))
        {
            changes.push(torutgen_core::Change {
                path: vec![
                    "entities".into(),
                    entity.id.to_string(),
                    "components".into(),
                    "camera".into(),
                    "primary".into(),
                ],
                before: Some(serde_json::json!(true)),
                after: Some(serde_json::json!(false)),
            });
        }
    }
    ensure!(
        changes.len() <= 8192 && serde_json::to_vec(&changes)?.len() <= 2 * 1024 * 1024,
        "DRAFT_LIMIT: group edit exceeds change budget"
    );
    Ok(changes)
}
pub(crate) fn document_action(document: &documents::Document) -> Result<Action> {
    let original: EntityRecord = serde_json::from_str(&document.original)?;
    let edited: EntityRecord = serde_json::from_str(&document.text)?;
    ensure!(
        Some(original.entity.id) == document.asset_id
            && original.entity.id == edited.entity.id
            && original.selection == edited.selection
            && original.targets == edited.targets
            && original.roots == edited.roots,
        "DRAFT_ENTITY_ID: corrupt working copy preserved"
    );
    Ok(Action::InspectorCommit {
        project_id: document.project_id,
        scope: document.scope.clone(),
        original: Box::new(original.entity),
        edited: Box::new(edited.entity),
        selection: edited.selection,
        document_hash: torutgen_assets::hash(document.text.as_bytes()),
        targets: edited.targets,
        roots: edited.roots,
    })
}
fn guard_previous(
    store: &documents::Documents,
    scope: &str,
    project: Uuid,
    id: Uuid,
    original: &str,
) -> Result<()> {
    if let Some(previous) = store.get_entity(scope, project, id).filter(|d| d.dirty()) {
        document_action(previous).context(
            "DRAFT_INVALID: previous working copy retained; inspect or discard it explicitly",
        )?;
        ensure!(
            previous.original == original,
            "DRAFT_CONFLICT: original inspector snapshot differs; previous working copy retained"
        );
    }
    Ok(())
}
impl Editor {
    pub(super) fn bind_entity(&mut self, scene: &Scene, id: Uuid) -> Draft {
        if !self.in_runtime
            && let Some(document) = self
                .production
                .documents
                .get_entity(&self.production.scope, self.production.project_id, id)
                .filter(|document| document.dirty())
        {
            let parsed = (|| -> Result<Draft> {
                let original: EntityRecord = serde_json::from_str(&document.original)?;
                let edited: EntityRecord = serde_json::from_str(&document.text)?;
                ensure!(
                    original.entity.id == id
                        && edited.entity.id == id
                        && original.selection == edited.selection
                        && original.targets == edited.targets
                        && original.roots == edited.roots,
                    "DRAFT_ENTITY_ID"
                );
                Ok(Draft {
                    base: scene.revision,
                    original: original.entity,
                    edited: edited.entity,
                    selection: edited.selection,
                    targets: edited.targets,
                    roots: edited.roots,
                })
            })();
            match parsed {
                Ok(draft) => return draft,
                Err(error) => {
                    self.transition_error =
                        Some(format!("DRAFT_INVALID: {error:#}; journal preserved"))
                }
            }
        }
        let entity = scene.entities[&id].clone();
        Draft {
            base: scene.revision,
            original: entity.clone(),
            edited: entity,
            selection: self.selection.clone(),
            targets: if self.in_runtime {
                BTreeMap::new()
            } else {
                self.selection
                    .iter()
                    .filter_map(|id| scene.entities.get(id).map(|entity| (*id, entity.clone())))
                    .collect()
            },
            roots: selection_roots(scene, &self.selection)
                .into_iter()
                .collect(),
        }
    }
    pub(super) fn entity_action(&self, draft: &Draft) -> Result<Action> {
        let original = EntityRecord {
            entity: draft.original.clone(),
            selection: draft.selection.clone(),
            targets: draft.targets.clone(),
            roots: draft.roots.clone(),
        };
        let edited = EntityRecord {
            entity: draft.edited.clone(),
            selection: draft.selection.clone(),
            targets: draft.targets.clone(),
            roots: draft.roots.clone(),
        };
        guard_previous(
            &self.production.documents,
            &self.production.scope,
            self.production.project_id,
            draft.edited.id,
            &serde_json::to_string(&original)?,
        )?;
        let text = serde_json::to_string(&edited)?;
        Ok(Action::InspectorCommit {
            project_id: self.production.project_id,
            scope: self.production.scope.clone(),
            original: Box::new(original.entity),
            edited: Box::new(edited.entity),
            selection: edited.selection,
            document_hash: torutgen_assets::hash(text.as_bytes()),
            targets: edited.targets,
            roots: edited.roots,
        })
    }
    pub(super) fn remember_entity(&mut self) -> Result<()> {
        if self.in_runtime {
            return Ok(());
        }
        let Some(draft) = &self.draft else {
            return Ok(());
        };
        let previous = self
            .production
            .documents
            .get_entity(
                &self.production.scope,
                self.production.project_id,
                draft.edited.id,
            )
            .filter(|d| d.dirty());
        if draft.edited == draft.original && previous.is_none() {
            return Ok(());
        }
        let original = serde_json::to_string(&EntityRecord {
            entity: draft.original.clone(),
            selection: draft.selection.clone(),
            targets: draft.targets.clone(),
            roots: draft.roots.clone(),
        })?;
        if let Err(error) = guard_previous(
            &self.production.documents,
            &self.production.scope,
            self.production.project_id,
            draft.edited.id,
            &original,
        ) {
            self.transition_error = Some(format!("{error:#}"));
            // Preserve the old record, while still allowing selection/Keep/Exit and journal flush.
            return Ok(());
        }
        let text = serde_json::to_string(&EntityRecord {
            entity: draft.edited.clone(),
            selection: draft.selection.clone(),
            targets: draft.targets.clone(),
            roots: draft.roots.clone(),
        })?;
        self.production.documents.put(documents::Document {
            kind: documents::Kind::Entity,
            scope: self.production.scope.clone(),
            project_id: self.production.project_id,
            asset_id: Some(draft.edited.id),
            name: draft.edited.name.clone(),
            source_path: format!("Özellikler · {} nesne", draft.selection.len()),
            source_hash: torutgen_assets::hash(original.as_bytes()),
            original,
            text,
            edited_ms: 0,
        })
    }
    pub(super) fn entity_draft_menu(&mut self, ui: &mut egui::Ui, id: Uuid) -> bool {
        if self.in_runtime {
            return false;
        }
        let Some(document) = self
            .production
            .documents
            .get_entity(&self.production.scope, self.production.project_id, id)
            .filter(|d| d.dirty())
            .cloned()
        else {
            return false;
        };
        let mut discard = false;
        let menu = ui.menu_button("Özellik taslağını incele...", |ui| {
            ui.set_max_width((ui.ctx().content_rect().width() - 40.).clamp(160., 400.));
            ui.label("Bu kayıt henüz kaynak sahne dosyasına yazılmadı. Bırakmak sadece bu nesnenin özellik taslağını temizler.");
            egui::CollapsingHeader::new("Kaydı göster · salt okunur").show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(180.).show(ui, |ui| { ui.monospace(document.text.chars().take(8192).collect::<String>()); });
                if document.text.chars().count() > 8192 { ui.label("İlk 8192 karakter gösteriliyor; tam kayıt kopyalanabilir."); }
            });
            if ui.button("Tam taslak kaydını kopyala").clicked() { ui.ctx().copy_text(document.text.clone()); }
            if ui.button("Bu özellik taslağını bırak").clicked() { discard = true; ui.close(); }
        });
        if discard {
            self.production.documents.accept_entity(
                &self.production.scope,
                self.production.project_id,
                id,
                &torutgen_assets::hash(document.text.as_bytes()),
            );
            self.draft = None;
            self.transition_error = None;
        }
        discard || menu.inner.is_some()
    }
    pub(crate) fn entity_committed(&mut self, id: Uuid, hash: &str) {
        self.production.documents.accept_entity(
            &self.production.scope,
            self.production.project_id,
            id,
            hash,
        );
        if self
            .draft
            .as_ref()
            .is_some_and(|draft| draft.edited.id == id)
        {
            self.draft = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torutgen_core::{Engine, STARTER_CUBE};
    #[test]
    fn corrupt_or_incompatible_previous_record_cannot_be_replaced_by_a_clean_fallback() {
        let scene = Scene::default();
        let original = serde_json::to_string(&EntityRecord {
            entity: scene.entities[&STARTER_CUBE].clone(),
            selection: BTreeSet::from([STARTER_CUBE]),
            targets: scene.entities.clone(),
            roots: BTreeSet::from([STARTER_CUBE]),
        })
        .unwrap();
        let mut store = documents::Documents::default();
        let broken = documents::Document {
            kind: documents::Kind::Entity,
            scope: "test".into(),
            project_id: scene.project_id,
            asset_id: Some(STARTER_CUBE),
            name: "Broken draft".into(),
            source_path: "Inspector".into(),
            original: original.clone(),
            text: "{broken".into(),
            source_hash: torutgen_assets::hash(original.as_bytes()),
            edited_ms: 0,
        };
        store.put(broken.clone()).unwrap();
        assert!(guard_previous(&store, "test", scene.project_id, STARTER_CUBE, &original).is_err());
        assert_eq!(
            store
                .get_entity("test", scene.project_id, STARTER_CUBE)
                .unwrap()
                .text,
            broken.text
        );
        let mut edited: EntityRecord = serde_json::from_str(&original).unwrap();
        edited.entity.name = "Recovered draft".into();
        let mut valid = broken.clone();
        valid.text = serde_json::to_string(&edited).unwrap();
        store.put(valid).unwrap();
        assert!(guard_previous(&store, "test", scene.project_id, STARTER_CUBE, &original).is_ok());
        assert!(
            guard_previous(
                &store,
                "test",
                scene.project_id,
                STARTER_CUBE,
                "different base"
            )
            .is_err()
        );
        let hash = torutgen_assets::hash(
            store
                .get_entity("test", scene.project_id, STARTER_CUBE)
                .unwrap()
                .text
                .as_bytes(),
        );
        store.accept_entity("test", scene.project_id, STARTER_CUBE, &hash);
        assert_eq!(store.dirty_count("test", scene.project_id), 0);
    }

    fn patch(scene: &Scene, original: &Entity, edited: &Entity) -> Vec<torutgen_core::Change> {
        entity_changes(
            scene,
            original,
            edited,
            &BTreeSet::from([original.id]),
            &BTreeMap::from([(original.id, original.clone())]),
            &BTreeSet::from([original.id]),
        )
        .unwrap()
    }
    #[test]
    fn inspector_merge_preserves_interleaved_ai_fields_and_undo() {
        let mut engine = Engine::new(Scene::default()).unwrap();
        let original = engine.scene().entities[&STARTER_CUBE].clone();
        let mut edited = original.clone();
        edited.name = "Human draft".into();
        let mut transform = original.transform.clone();
        transform.position[0] = 9.;
        engine
            .apply(
                0,
                &[Command::SetTransform {
                    id: STARTER_CUBE,
                    transform,
                }],
                false,
            )
            .unwrap();
        let changes = patch(engine.scene(), &original, &edited);
        engine
            .apply_changes(engine.scene().revision, &changes, false, false)
            .unwrap();
        assert_eq!(engine.scene().entities[&STARTER_CUBE].name, "Human draft");
        assert_eq!(
            engine.scene().entities[&STARTER_CUBE].transform.position[0],
            9.
        );
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities[&STARTER_CUBE].name, original.name);
        assert_eq!(
            engine.scene().entities[&STARTER_CUBE].transform.position[0],
            9.
        );
    }
    #[test]
    fn inspector_conflict_leaves_all_fields_and_history_unchanged() {
        let mut engine = Engine::new(Scene::default()).unwrap();
        let original = engine.scene().entities[&STARTER_CUBE].clone();
        let mut edited = original.clone();
        edited.name = "Human draft".into();
        edited.visible = false;
        engine
            .apply(
                0,
                &[Command::Rename {
                    id: STARTER_CUBE,
                    name: "AI rename".into(),
                }],
                false,
            )
            .unwrap();
        let before = engine.scene().clone();
        let changes = patch(engine.scene(), &original, &edited);
        assert!(
            engine
                .apply_changes(before.revision, &changes, false, false)
                .unwrap_err()
                .to_string()
                .contains("TASK_CONFLICT")
        );
        assert_eq!(engine.scene(), &before);
        engine.undo(before.revision).unwrap();
        assert_eq!(engine.scene().entities[&STARTER_CUBE].name, original.name);
    }
    #[test]
    fn group_color_does_not_copy_unedited_material_fields() {
        let mut scene = Scene::default();
        let original = scene.entities[&STARTER_CUBE].clone();
        let other_id = Uuid::from_u128(99);
        let mut other = original.clone();
        other.id = other_id;
        other.name = "Other material".into();
        other.mesh_renderer.as_mut().unwrap().roughness = Some(0.8);
        scene.entities.insert(other_id, other);
        let targets = scene.entities.clone();
        let selection = BTreeSet::from([STARTER_CUBE, other_id]);
        let mut edited = original.clone();
        edited.mesh_renderer.as_mut().unwrap().color = [0.1, 0.2, 0.3];
        // A newer unrelated material edit must also survive.
        scene
            .entities
            .get_mut(&other_id)
            .unwrap()
            .mesh_renderer
            .as_mut()
            .unwrap()
            .metallic = Some(0.7);
        let changes =
            entity_changes(&scene, &original, &edited, &selection, &targets, &selection).unwrap();
        let mut engine = Engine::new(scene).unwrap();
        engine.apply_changes(0, &changes, false, false).unwrap();
        let material = engine.scene().entities[&other_id]
            .mesh_renderer
            .as_ref()
            .unwrap();
        assert_eq!(material.color, [0.1, 0.2, 0.3]);
        assert_eq!(material.roughness, Some(0.8));
        assert_eq!(material.metallic, Some(0.7));
    }
    #[test]
    fn nested_group_transform_moves_roots_once_and_recovery_retry_is_idempotent() {
        let mut scene = Scene::default();
        let original = scene.entities[&STARTER_CUBE].clone();
        let child = Uuid::from_u128(99);
        let mut child_entity = original.clone();
        child_entity.id = child;
        child_entity.parent = Some(STARTER_CUBE);
        child_entity.transform.position = [2., 0., 0.];
        scene.entities.insert(child, child_entity);
        let other = Uuid::from_u128(100);
        let mut other_entity = original.clone();
        other_entity.id = other;
        other_entity.transform.position = [10., 0., 0.];
        scene.entities.insert(other, other_entity);
        let targets = scene.entities.clone();
        let selection = BTreeSet::from([STARTER_CUBE, child, other]);
        let roots = BTreeSet::from([STARTER_CUBE, other]);
        let mut edited = original.clone();
        edited.transform.position[0] = 3.;
        let mut engine = Engine::new(scene).unwrap();
        let changes = entity_changes(
            engine.scene(),
            &original,
            &edited,
            &selection,
            &targets,
            &roots,
        )
        .unwrap();
        engine.apply_changes(0, &changes, false, false).unwrap();
        assert_eq!(
            engine.scene().entities[&child].transform.position,
            [2., 0., 0.]
        );
        assert_eq!(
            engine.scene().entities[&other].transform.position,
            [13., 0., 0.]
        );
        let applied = engine.scene().clone();
        let retry = entity_changes(
            engine.scene(),
            &original,
            &edited,
            &selection,
            &targets,
            &roots,
        )
        .unwrap();
        engine
            .apply_changes(applied.revision, &retry, false, false)
            .unwrap();
        assert_eq!(engine.scene(), &applied);
    }
    #[test]
    fn changed_parent_and_corrupt_group_snapshot_are_rejected() {
        let mut scene = Scene::default();
        let original = scene.entities[&STARTER_CUBE].clone();
        let mut edited = original.clone();
        edited.transform.position[0] = 3.;
        let parent_id = Uuid::from_u128(99);
        let mut parent = original.clone();
        parent.id = parent_id;
        scene.entities.insert(parent_id, parent);
        scene.entities.get_mut(&STARTER_CUBE).unwrap().parent = Some(parent_id);
        let selection = BTreeSet::from([STARTER_CUBE]);
        let targets = BTreeMap::from([(STARTER_CUBE, original.clone())]);
        assert!(
            entity_changes(&scene, &original, &edited, &selection, &targets, &selection)
                .unwrap_err()
                .to_string()
                .contains("PARENT_CONFLICT")
        );
        scene.entities.get_mut(&STARTER_CUBE).unwrap().parent = None;
        assert!(
            entity_changes(
                &scene,
                &original,
                &edited,
                &selection,
                &BTreeMap::new(),
                &selection
            )
            .is_err()
        );
    }
}
