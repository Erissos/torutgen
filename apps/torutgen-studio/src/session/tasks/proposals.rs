//! Reviewable semantic proposals. Selection and every conflict are checked before commit.
use super::*;
impl App {
    pub(in crate::session) fn propose_task(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        let title = args["title"]
            .as_str()
            .context("title required")?
            .trim()
            .to_string();
        ensure!(
            !title.is_empty() && title.len() <= 160,
            "TASK_TITLE: use 1..160 UTF-8 bytes"
        );
        let base = args["base_revision"]
            .as_u64()
            .context("base_revision required")?;
        let commands: Vec<Command> = serde_json::from_value(args["commands"].clone())?;
        let before = self.engine.scene().clone();
        let candidate = self.engine.apply(base, &commands, true)?;
        let changes = torutgen_core::scene_changes(&before, &candidate)?;
        ensure!(
            !changes.is_empty() && changes.len() <= 64,
            "PROPOSAL_LIMIT: use 1..64 semantic fields per review"
        );
        let bytes = serde_json::to_vec(&changes)?.len();
        ensure!(bytes <= 1024 * 1024, "PROPOSAL_LIMIT: review exceeds 1 MiB");
        torutgen_assets::AssetLibrary::load(
            self.project.path.parent().unwrap(),
            &candidate.assets,
            Some(&self.assets),
        )?;
        let (fields, entity_ids) = describe_changes(&before, &candidate, &changes);
        let view = TaskView {
            id: Uuid::new_v4(),
            title,
            actor: self.invocation_actor.clone(),
            project_id: before.project_id,
            project_path: self.project.path.clone(),
            base_revision: base,
            applied_revision: None,
            proposal: Some(ProposalView {
                state: ProposalState::Pending,
                original_fields: changes.len(),
                selected_indices: Vec::new(),
                decision_actor: None,
            }),
            validation: None,
            reverted_revision: None,
            field_count: changes.len(),
            selectable_entity_ids: entity_ids
                .iter()
                .copied()
                .filter(|id| before.entities.contains_key(id))
                .collect(),
            entity_ids,
            fields,
            saved: false,
        };
        self.tasks.entries.push_back(Task {
            view: view.clone(),
            changes: Vec::new(),
            proposal: Some(Proposal { changes }),
            bytes,
        });
        self.tasks.trim();
        Ok(
            json!({"task":view,"scene_applied":false,"scene_saved":false,"human_approval_claimed":false}),
        )
    }
    pub(in crate::session) fn cancel_proposal(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        let id = serde_json::from_value(args["task_id"].clone())?;
        let task = self
            .tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        ensure!(
            task.view
                .proposal
                .as_ref()
                .is_some_and(|p| p.state == ProposalState::Pending),
            "PROPOSAL_NOT_PENDING"
        );
        let task = self
            .tasks
            .entries
            .iter_mut()
            .find(|t| t.view.id == id)
            .unwrap();
        let proposal = task.view.proposal.as_mut().unwrap();
        proposal.state = ProposalState::Cancelled;
        proposal.decision_actor = Some(self.invocation_actor.clone());
        Ok(
            json!({"task":task.view,"scene_applied":false,"scene_saved":false,"source_unchanged":true}),
        )
    }
    pub(in crate::session) fn apply_proposal(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
        let id = serde_json::from_value(args["task_id"].clone())?;
        let base = args["base_revision"]
            .as_u64()
            .context("base_revision required")?;
        let task = self
            .tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        ensure!(
            task.view
                .proposal
                .as_ref()
                .is_some_and(|p| p.state == ProposalState::Pending),
            "PROPOSAL_NOT_PENDING"
        );
        let original = &task.proposal.as_ref().unwrap().changes;
        let indices: Vec<usize> = serde_json::from_value(args["selected_indices"].clone())?;
        let unique: BTreeSet<_> = indices.iter().copied().collect();
        ensure!(
            !indices.is_empty()
                && unique.len() == indices.len()
                && indices.iter().all(|i| *i < original.len()),
            "PROPOSAL_SELECTION: choose unique valid field indices"
        );
        // Always use original order, independent of caller order, for a deterministic selection.
        let selected = unique
            .iter()
            .map(|i| original[*i].clone())
            .collect::<Vec<_>>();
        let candidate = self.engine.apply_changes(base, &selected, false, true)?;
        let library = Arc::new(torutgen_assets::AssetLibrary::load(
            self.project.path.parent().unwrap(),
            &candidate.assets,
            Some(&self.assets),
        )?);
        let actual = torutgen_core::scene_changes(self.engine.scene(), &candidate)?;
        let bytes = serde_json::to_vec(original)?.len() + serde_json::to_vec(&actual)?.len();
        ensure!(
            bytes <= 2 * 1024 * 1024,
            "PROPOSAL_LIMIT: decision record exceeds 2 MiB"
        );
        if args["dry_run"].as_bool().unwrap_or(false) {
            return Ok(
                json!({"task_id":id,"dry_run":true,"scene":candidate,"selected_indices":unique,"actual_change_count":actual.len(),"scene_applied":false,"scene_saved":false}),
            );
        }
        let (fields, entity_ids) = describe_changes(self.engine.scene(), &candidate, &actual);
        self.engine.apply_changes(base, &selected, false, false)?;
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
        task.changes = actual;
        task.bytes = bytes;
        task.view.fields = fields;
        task.view.selectable_entity_ids = entity_ids
            .iter()
            .copied()
            .filter(|id| candidate.entities.contains_key(id))
            .collect();
        task.view.entity_ids = entity_ids;
        task.view.field_count = task.changes.len();
        task.view.applied_revision = Some(self.engine.scene().revision);
        let proposal = task.view.proposal.as_mut().unwrap();
        proposal.state = ProposalState::Applied;
        proposal.selected_indices = unique.into_iter().collect();
        proposal.decision_actor = Some(self.invocation_actor.clone());
        let view = task.view.clone();
        self.tasks.touch(id);
        self.tasks.trim();
        Ok(
            json!({"task":view,"dry_run":false,"revision":self.engine.scene().revision,"scene_saved":false,"human_approval_claimed":false}),
        )
    }
}
