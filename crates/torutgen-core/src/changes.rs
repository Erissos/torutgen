//! Bounded semantic edits and three-way reversal. Interleaved edits are never overwritten.
use super::*;
use serde_json::Value;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub path: Vec<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}
pub fn scene_changes(before: &Scene, after: &Scene) -> Result<Vec<Change>> {
    let before = serde_json::to_value(before)?;
    let after = serde_json::to_value(after)?;
    let mut result = Vec::new();
    for key in ["entities", "assets", "camera", "background"] {
        diff(
            &mut result,
            vec![key.into()],
            before.get(key),
            after.get(key),
        );
    }
    ensure!(result.len() <= 8192, "TASK_LIMIT: use a smaller edit batch");
    ensure!(
        serde_json::to_vec(&result)?.len() <= 2 * 1024 * 1024,
        "TASK_LIMIT: change record exceeds 2 MiB"
    );
    Ok(result)
}
fn diff(out: &mut Vec<Change>, path: Vec<String>, before: Option<&Value>, after: Option<&Value>) {
    if before == after {
        return;
    }
    // Asset records and added/removed entities/components are indivisible identities.
    if !(path[0] == "assets" && path.len() == 2)
        && let (Some(Value::Object(a)), Some(Value::Object(b))) = (before, after)
    {
        let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
        for key in keys {
            let mut child = path.clone();
            child.push(key.clone());
            diff(out, child, a.get(key), b.get(key));
        }
    } else {
        out.push(Change {
            path,
            before: before.cloned(),
            after: after.cloned(),
        });
    }
}
fn at<'a>(value: &'a Value, path: &[String]) -> Option<&'a Value> {
    path.iter().try_fold(value, |value, key| value.get(key))
}
impl Engine {
    /// Replay/reverse an internal semantic patch after checking every touched value.
    /// Validation and conflict detection complete before source/history changes.
    pub fn apply_changes(
        &mut self,
        base: u64,
        changes: &[Change],
        reverse: bool,
        dry_run: bool,
    ) -> Result<Scene> {
        self.check_revision(base)?;
        ensure!(changes.len() <= 8192, "TASK_LIMIT");
        let mut value = serde_json::to_value(&self.scene)?;
        for change in changes {
            ensure!(
                !change.path.is_empty()
                    && matches!(
                        change.path[0].as_str(),
                        "entities" | "assets" | "camera" | "background"
                    )
                    && change.path.len() <= 20,
                "TASK_PATH"
            );
            let (expected, desired) = if reverse {
                (&change.after, &change.before)
            } else {
                (&change.before, &change.after)
            };
            let current = at(&value, &change.path);
            if current == desired.as_ref() {
                continue;
            }
            ensure!(
                current == expected.as_ref(),
                "TASK_CONFLICT: {} changed after this task; inspect the field before retrying",
                change.path.join("/")
            );
            let mut parent = &mut value;
            for key in &change.path[..change.path.len() - 1] {
                parent = parent.get_mut(key).ok_or_else(|| {
                    anyhow::anyhow!("TASK_CONFLICT: parent missing at {}", change.path.join("/"))
                })?;
            }
            let object = parent
                .as_object_mut()
                .ok_or_else(|| anyhow::anyhow!("TASK_PATH: non-object parent"))?;
            let key = change.path.last().unwrap();
            if let Some(desired) = desired {
                object.insert(key.clone(), desired.clone());
            } else {
                object.remove(key);
            }
        }
        let mut next: Scene = serde_json::from_value(value)?;
        next.validate()?;
        if next == self.scene {
            return Ok(next);
        }
        next.revision = self.next_revision()?;
        if !dry_run {
            self.remember();
            self.scene = next.clone();
            self.redo.clear();
        }
        Ok(next)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoped_reversal_preserves_interleaved_human_fields_and_is_undoable() {
        let mut engine = Engine::new(Scene::default()).unwrap();
        let before = engine.scene().clone();
        engine
            .apply(
                0,
                &[Command::SetTransform {
                    id: STARTER_CUBE,
                    transform: Transform {
                        position: [2., 0., 0.],
                        ..Default::default()
                    },
                }],
                false,
            )
            .unwrap();
        let changes = scene_changes(&before, engine.scene()).unwrap();
        engine
            .apply(
                1,
                &[Command::Rename {
                    id: STARTER_CUBE,
                    name: "Human name".into(),
                }],
                false,
            )
            .unwrap();
        engine.apply_changes(2, &changes, true, false).unwrap();
        assert_eq!(engine.scene().entities[&STARTER_CUBE].name, "Human name");
        assert_eq!(
            engine.scene().entities[&STARTER_CUBE].transform.position,
            [0.; 3]
        );
        engine.undo(3).unwrap();
        assert_eq!(
            engine.scene().entities[&STARTER_CUBE].transform.position,
            [2., 0., 0.]
        );
    }
    #[test]
    fn touched_field_conflict_and_added_entity_edits_are_atomic() {
        let mut engine = Engine::new(Scene::default()).unwrap();
        let before = engine.scene().clone();
        engine
            .apply(
                0,
                &[Command::Rename {
                    id: STARTER_CUBE,
                    name: "AI".into(),
                }],
                false,
            )
            .unwrap();
        let changes = scene_changes(&before, engine.scene()).unwrap();
        engine
            .apply(
                1,
                &[Command::Rename {
                    id: STARTER_CUBE,
                    name: "Human".into(),
                }],
                false,
            )
            .unwrap();
        let current = engine.scene().clone();
        assert!(
            engine
                .apply_changes(2, &changes, true, false)
                .unwrap_err()
                .to_string()
                .contains("TASK_CONFLICT")
        );
        assert_eq!(engine.scene(), &current);
        let id = Uuid::new_v4();
        engine
            .apply(
                2,
                &[Command::SpawnCube {
                    id,
                    name: "AI object".into(),
                    transform: Default::default(),
                    color: [1.; 3],
                }],
                false,
            )
            .unwrap();
        let changes = scene_changes(&current, engine.scene()).unwrap();
        engine
            .apply(
                3,
                &[Command::Rename {
                    id,
                    name: "Human object".into(),
                }],
                false,
            )
            .unwrap();
        let current = engine.scene().clone();
        assert!(engine.apply_changes(4, &changes, true, false).is_err());
        assert_eq!(engine.scene(), &current);
    }
}
