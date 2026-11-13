use super::*;
pub(in crate::editor) fn component_value(
    scene: &Scene,
    id: Uuid,
    kind: ComponentType,
) -> Result<serde_json::Value> {
    let entity = scene
        .entities
        .get(&id)
        .ok_or_else(|| anyhow::anyhow!("DRAFT_ENTITY_MISSING: working copy retained"))?;
    let value = serde_json::to_value(&entity.components)?;
    let name = serde_json::to_value(kind)?;
    Ok(value
        .get(name.as_str().unwrap())
        .map(|data| json!({"type":name,"data":data}))
        .unwrap_or(serde_json::Value::Null))
}
impl State {
    pub(in crate::editor) fn has_selected_working_copies(&self, ids: &BTreeSet<Uuid>) -> bool {
        self.documents
            .dirty(&self.scope, self.project_id)
            .into_iter()
            .any(|doc| {
                if doc.kind == super::super::documents::Kind::Entity {
                    serde_json::from_str::<super::super::entity_drafts::EntityRecord>(&doc.text)
                        .map(|record| !record.selection.is_disjoint(ids))
                        .unwrap_or_else(|_| doc.asset_id.is_some_and(|id| ids.contains(&id)))
                } else {
                    matches!(doc.kind, super::super::documents::Kind::Component { .. })
                        && doc.asset_id.is_some_and(|id| ids.contains(&id))
                }
            })
            || self.component_binding.is_some_and(|(id, _)| {
                ids.contains(&id) && self.component_json != self.component_original
            })
    }
    pub(in crate::editor) fn component_draft_conflicts(&self, id: Uuid) -> BTreeSet<ComponentType> {
        let mut kinds = self
            .documents
            .dirty(&self.scope, self.project_id)
            .into_iter()
            .filter_map(|d| {
                if d.asset_id == Some(id) {
                    if let super::super::documents::Kind::Component { component } = d.kind {
                        Some(component)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect::<BTreeSet<_>>();
        if let Some((entity, kind)) = self.component_binding
            && entity == id
            && self.component_json != self.component_original
        {
            kinds.insert(kind);
        }
        kinds
    }
    pub(super) fn entity_draft_changes_component(&self, id: Uuid, kind: ComponentType) -> bool {
        self.documents
            .dirty(&self.scope, self.project_id)
            .into_iter()
            .filter(|d| d.kind == super::super::documents::Kind::Entity)
            .any(|document| {
                let parsed = (
                    serde_json::from_str::<super::super::entity_drafts::EntityRecord>(
                        &document.original,
                    ),
                    serde_json::from_str::<super::super::entity_drafts::EntityRecord>(
                        &document.text,
                    ),
                );
                if let (Ok(before), Ok(after)) = parsed {
                    if !after.selection.contains(&id) {
                        return false;
                    }
                    let key = serde_json::to_value(kind).unwrap();
                    let a = serde_json::to_value(before.entity.components).unwrap();
                    let b = serde_json::to_value(after.entity.components).unwrap();
                    a.get(key.as_str().unwrap()) != b.get(key.as_str().unwrap())
                } else {
                    document.asset_id == Some(id)
                }
            })
    }

    pub(in crate::editor) fn collect_actions(&mut self, scene: &Scene) -> Result<Vec<Action>> {
        self.remember()?;
        let documents = self.documents.dirty(&self.scope, scene.project_id);
        let mut actions = Vec::new();
        let mut components = Vec::new();
        for document in documents {
            if document.kind == super::super::documents::Kind::Entity {
                let action = super::super::entity_drafts::document_action(&document)?;
                if let Action::InspectorCommit {
                    original,
                    edited,
                    selection,
                    targets,
                    roots,
                    ..
                } = &action
                {
                    let changes = super::super::entity_changes(
                        scene, original, edited, selection, targets, roots,
                    )?;
                    let mut engine = torutgen_core::Engine::new(scene.clone())?;
                    engine.apply_changes(scene.revision, &changes, false, true)?;
                }
                actions.push(action);
                continue;
            }
            if let super::super::documents::Kind::Component { component } = document.kind {
                let entity = document
                    .asset_id
                    .ok_or_else(|| anyhow::anyhow!("DRAFT_ENTITY_MISSING"))?;
                let current = component_value(scene, entity, component)?;
                anyhow::ensure!(
                    torutgen_assets::hash(&serde_json::to_vec(&current)?) == document.source_hash,
                    "COMPONENT_CONFLICT: {} changed since this draft was opened; working copy retained",
                    document.name
                );
                let value: Component = serde_json::from_str(&document.text)?;
                anyhow::ensure!(
                    serde_json::to_value(&value)?["type"] == serde_json::to_value(component)?,
                    "COMPONENT_TYPE: working-copy type mismatch"
                );
                components.push(Command::SetComponent {
                    id: entity,
                    component: value,
                });
                continue;
            }
            torutgen_runtime::validate_script(&document.text)?;
            let action = if let Some(id) = document.asset_id {
                anyhow::ensure!(
                    scene.assets.contains_key(&id),
                    "DRAFT_ASSET_MISSING: {} remains in working copies",
                    document.name
                );
                Action::Tool {
                    name: "script_update".into(),
                    args: json!({"project_id":scene.project_id,"base_revision":scene.revision,"asset_id":id,"expected_source_sha256":document.source_hash,"source":document.text}),
                }
            } else {
                Action::Tool {
                    name: "script_create".into(),
                    args: json!({"project_id":scene.project_id,"base_revision":scene.revision,"filename":document.source_path,"name":document.name,"source":document.text,"license":{"identifier":"LicenseRef-Project-Authored","attribution":"Project-authored behavior; no separate public license granted","source_url":"local:project"}}),
                }
            };
            if let Action::Tool { name, args } = &action {
                crate::protocol::validate(name, args)?;
            }
            actions.push(action);
        }
        if !components.is_empty() {
            actions.insert(
                0,
                Action::Commands {
                    base: scene.revision,
                    commands: components,
                },
            );
        }
        Ok(actions)
    }

    pub(super) fn reload_component(&mut self, panel: &PanelContext<'_>, id: Uuid) {
        if let Some((entity, component)) = self.component_binding {
            self.documents
                .discard_component(&self.scope, self.project_id, entity, component);
        }
        self.component_binding = None;
        self.component_json.clear();
        self.component_message.clear();
        self.bind_component(panel, id);
    }
    pub(in crate::editor) fn accept_components(&mut self, scene: &Scene) {
        self.documents
            .accept_components(&self.scope, self.project_id, scene);
        if let Some((id, kind)) = self.component_binding
            && let Ok(value) = component_value(scene, id, kind)
            && let (Ok(current), Ok(edited)) = (
                serde_json::from_value::<Component>(value.clone()),
                serde_json::from_str::<Component>(&self.component_json),
            )
            && current == edited
        {
            self.component_original = self.component_json.clone();
            self.component_source_hash =
                torutgen_assets::hash(&serde_json::to_vec(&value).unwrap());
        }
    }
    pub(super) fn remember_component(&mut self) -> Result<()> {
        let Some((id, kind)) = self.component_binding else {
            return Ok(());
        };
        if self.component_json.is_empty() {
            return Ok(());
        }
        self.documents.put(super::super::documents::Document {
            kind: super::super::documents::Kind::Component { component: kind },
            scope: self.scope.clone(),
            project_id: self.project_id,
            asset_id: Some(id),
            name: self.component_name.clone(),
            source_path: format!("Bileşen: {kind:?}"),
            text: self.component_json.clone(),
            original: self.component_original.clone(),
            source_hash: self.component_source_hash.clone(),
            edited_ms: 0,
        })
    }
    pub(super) fn bind_component(&mut self, panel: &PanelContext<'_>, id: Uuid) {
        let registry = torutgen_core::component_registry();
        let entry = &registry.as_array().unwrap()[self.component_type];
        let kind: ComponentType = serde_json::from_value(entry["type"].clone()).unwrap();
        if self.component_binding == Some((id, kind)) {
            return;
        }
        if let Err(error) = self.remember_component() {
            self.message = format!("{error:#}");
            return;
        }
        let current = match component_value(panel.scene, id, kind) {
            Ok(value) => value,
            Err(error) => {
                self.message = format!("{error:#}");
                return;
            }
        };
        self.component_binding = Some((id, kind));
        self.component_name = format!(
            "{} · {}",
            panel.scene.entities[&id].name,
            entry["type"].as_str().unwrap()
        );
        if let Some(document) = self
            .documents
            .get_component(&self.scope, self.project_id, id, kind)
            .filter(|d| d.dirty())
            .cloned()
        {
            self.component_json = document.text;
            self.component_original = document.original;
            self.component_source_hash = document.source_hash;
        } else {
            self.component_source_hash =
                torutgen_assets::hash(&serde_json::to_vec(&current).unwrap());
            let original = if current.is_null() {
                json!({"type":entry["type"],"data":entry["default"]})
            } else {
                current
            };
            self.component_json = serde_json::to_string_pretty(&original).unwrap();
            self.component_original = self.component_json.clone();
        }
    }
    pub(super) fn apply_component(
        &mut self,
        panel: &PanelContext<'_>,
        id: Uuid,
        actions: &mut Vec<Action>,
    ) {
        let Some((bound, kind)) = self.component_binding else {
            return;
        };
        if bound != id {
            self.message = "Önce açık bileşen taslağını kaydedin veya bırakın.".into();
            return;
        }
        if self.entity_draft_changes_component(id, kind) {
            self.component_message="INSPECTOR_DRAFT: aynı bileşenin özellik taslağı korunuyor; önce onu uygulayın veya bırakın.".into();
            return;
        }
        let result = (|| -> Result<Command> {
            let current = component_value(panel.scene, id, kind)?;
            anyhow::ensure!(
                torutgen_assets::hash(&serde_json::to_vec(&current)?) == self.component_source_hash,
                "COMPONENT_CONFLICT: bileşen değişti; taslak korundu. Kaynağı yenileyin."
            );
            let component: Component = serde_json::from_str(&self.component_json)?;
            anyhow::ensure!(
                serde_json::to_value(&component)?["type"] == serde_json::to_value(kind)?,
                "COMPONENT_TYPE: seçili bileşen türüyle eşleşmiyor"
            );
            Ok(Command::SetComponent { id, component })
        })();
        match result {
            Ok(command) => actions.push(Action::Commands {
                base: panel.scene.revision,
                commands: vec![command],
            }),
            Err(error) => self.component_message = format!("{error:#}"),
        }
    }
}
