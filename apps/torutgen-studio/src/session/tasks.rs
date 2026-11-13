use super::*;
use serde::Serialize;
mod proposals;
#[derive(Clone, Serialize)]
pub(crate) struct TaskView {
    pub id: Uuid,
    pub title: String,
    pub actor: String,
    pub project_id: Uuid,
    pub project_path: PathBuf,
    pub base_revision: u64,
    pub applied_revision: Option<u64>,
    pub proposal: Option<ProposalView>,
    pub validation: Option<crate::checks::View>,
    pub reverted_revision: Option<u64>,
    pub field_count: usize,
    pub entity_ids: BTreeSet<Uuid>,
    pub selectable_entity_ids: BTreeSet<Uuid>,
    pub fields: Vec<FieldView>,
    pub saved: bool,
}
#[derive(Clone, Serialize)]
pub(crate) struct FieldView {
    pub entity_id: Option<Uuid>,
    pub label: String,
    pub before: String,
    pub after: String,
}
#[derive(Clone, Serialize)]
pub(crate) struct ProposalView {
    pub state: ProposalState,
    pub original_fields: usize,
    pub selected_indices: Vec<usize>,
    pub decision_actor: Option<String>,
}
#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProposalState {
    Pending,
    Applied,
    Cancelled,
}
struct Proposal {
    changes: Vec<torutgen_core::Change>,
}
pub(super) struct Task {
    proposal: Option<Proposal>,
    pub(super) view: TaskView,
    changes: Vec<torutgen_core::Change>,
    bytes: usize,
}
#[derive(Default)]
pub(super) struct Tasks {
    entries: VecDeque<Task>,
}
impl Tasks {
    pub fn record(
        &mut self,
        title: String,
        actor: String,
        path: PathBuf,
        before: &torutgen_core::Scene,
        after: &torutgen_core::Scene,
        changes: Vec<torutgen_core::Change>,
    ) -> TaskView {
        let (fields, entity_ids) = describe_changes(before, after, &changes);
        let bytes = serde_json::to_vec(&changes).unwrap().len();
        let view = TaskView {
            id: Uuid::new_v4(),
            title,
            actor,
            project_path: path,
            project_id: before.project_id,
            base_revision: before.revision,
            applied_revision: Some(after.revision),
            proposal: None,
            validation: None,
            reverted_revision: None,
            field_count: changes.len(),
            selectable_entity_ids: entity_ids
                .iter()
                .copied()
                .filter(|id| after.entities.contains_key(id))
                .collect(),
            entity_ids,
            fields,
            saved: false,
        };
        self.entries.push_back(Task {
            view: view.clone(),
            proposal: None,
            changes,
            bytes,
        });
        self.trim();
        view
    }
    pub(super) fn touch(&mut self, id: Uuid) {
        if let Some(index) = self.entries.iter().position(|t| t.view.id == id)
            && let Some(task) = self.entries.remove(index)
        {
            self.entries.push_back(task);
        }
    }
    fn trim(&mut self) {
        while self.entries.len() > 64
            || self.entries.iter().map(|t| t.bytes).sum::<usize>() > 16 * 1024 * 1024
        {
            self.entries.pop_front();
        }
    }
    pub fn list(&self, path: &Path, project: Uuid) -> Vec<TaskView> {
        self.entries
            .iter()
            .filter(|t| t.view.project_path == path && t.view.project_id == project)
            .map(|t| t.view.clone())
            .collect()
    }
    pub(super) fn get(&self, id: Uuid, path: &Path, project: Uuid) -> Result<&Task> {
        self.entries
            .iter()
            .find(|t| {
                t.view.id == id && t.view.project_path == path && t.view.project_id == project
            })
            .context("TASK_NOT_FOUND: task history is scoped to this project path and live session")
    }
    pub fn note_saved(&mut self, path: &Path, scene: &torutgen_core::Scene) {
        let value = serde_json::to_value(scene).unwrap();
        for task in self
            .entries
            .iter_mut()
            .filter(|t| t.view.project_path == path && t.view.project_id == scene.project_id)
        {
            task.view.saved = task.view.applied_revision.is_some()
                && task.view.reverted_revision.is_none()
                && task.changes.iter().all(|change| {
                    change.path.iter().try_fold(&value, |v, key| v.get(key))
                        == change.after.as_ref()
                });
        }
    }
}

fn describe_changes(
    before: &torutgen_core::Scene,
    after: &torutgen_core::Scene,
    changes: &[torutgen_core::Change],
) -> (Vec<FieldView>, BTreeSet<Uuid>) {
    let fields = changes
        .iter()
        .take(64)
        .map(|change| {
            let id = if change.path.first().is_some_and(|p| p == "entities") {
                change.path.get(1).and_then(|id| id.parse::<Uuid>().ok())
            } else {
                None
            };
            let name = id
                .and_then(|id| after.entities.get(&id).or_else(|| before.entities.get(&id)))
                .map(|entity| entity.name.clone())
                .unwrap_or_else(|| change.path[0].clone());
            let field = change
                .path
                .iter()
                .skip(if id.is_some() { 2 } else { 1 })
                .cloned()
                .collect::<Vec<_>>()
                .join(" / ");
            FieldView {
                entity_id: id,
                label: format!("{name} · {field}"),
                before: brief(&change.before),
                after: brief(&change.after),
            }
        })
        .collect();
    let entity_ids = changes
        .iter()
        .filter(|c| c.path[0] == "entities")
        .filter_map(|c| c.path.get(1)?.parse().ok())
        .collect();
    (fields, entity_ids)
}
fn brief(value: &Option<Value>) -> String {
    value
        .as_ref()
        .map(|v| {
            let text = if let Some(s) = v.as_str() {
                s.to_string()
            } else {
                v.to_string()
            };
            let mut result = text.chars().take(160).collect::<String>();
            if text.chars().count() > 160 {
                result.push('…');
            }
            result
        })
        .unwrap_or("∅".into())
}
impl App {
    pub(super) fn inspect_task(&self, args: &Value) -> Result<Value> {
        let id = serde_json::from_value(args["task_id"].clone())?;
        let task = self
            .tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        Ok(
            json!({"task":self.decorate_check(task.view.clone()),"changes":task.changes,"proposed_changes":task.proposal.as_ref().map(|p|&p.changes),"scope":"Scene data only. Source files and external side effects are not reversed."}),
        )
    }
    pub(super) fn revert_task(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
        let id: Uuid = serde_json::from_value(args["task_id"].clone())?;
        let base = args["base_revision"]
            .as_u64()
            .context("base_revision required")?;
        let task = self
            .tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        ensure!(
            task.view.reverted_revision.is_none(),
            "TASK_ALREADY_REVERTED"
        );
        ensure!(
            task.view.applied_revision.is_some() && !task.changes.is_empty(),
            "TASK_NOT_APPLIED: no owned changes to reverse"
        );
        let changes = task.changes.clone();
        let candidate = self.engine.apply_changes(base, &changes, true, true)?;
        let library = Arc::new(torutgen_assets::AssetLibrary::load(
            self.project.path.parent().unwrap(),
            &candidate.assets,
            Some(&self.assets),
        )?);
        let dry = args["dry_run"].as_bool().unwrap_or(false);
        if !dry {
            self.engine.apply_changes(base, &changes, true, false)?;
            self.assets = library;
            self.asset_revision = self.engine.scene().revision;
            if let Some(renderer) = &mut self.renderer {
                renderer.set_assets(self.assets.clone());
            }
            let task = self
                .tasks
                .entries
                .iter_mut()
                .find(|t| t.view.id == id)
                .unwrap();
            task.view.reverted_revision = Some(self.engine.scene().revision);
        }
        Ok(
            json!({"task_id":id,"dry_run":dry,"revision":candidate.revision,"scene_saved":false,"source_files_reversed":false,"preserves_unrelated_edits":true}),
        )
    }
}
