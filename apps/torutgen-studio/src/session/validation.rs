use super::*;
impl App {
    pub(super) fn decorate_check(&self, mut view: tasks::TaskView) -> tasks::TaskView {
        view.selectable_entity_ids = view
            .entity_ids
            .iter()
            .copied()
            .filter(|id| self.engine.scene().entities.contains_key(id))
            .collect();
        view.validation = self.checks.get(
            view.id,
            &self.project.path,
            self.engine.scene().project_id,
            self.source_epoch,
            self.engine.scene().revision,
        );
        view
    }
    pub(super) fn task_views(&self) -> Vec<tasks::TaskView> {
        self.tasks
            .list(&self.project.path, self.engine.scene().project_id)
            .into_iter()
            .map(|view| self.decorate_check(view))
            .collect()
    }
    pub(super) fn start_task_check(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        ensure!(
            args["base_revision"].as_u64() == Some(self.engine.scene().revision),
            "REVISION_CONFLICT"
        );
        let id = serde_json::from_value(args["task_id"].clone())?;
        let task = self
            .tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        ensure!(
            task.view.applied_revision.is_some() && task.view.reverted_revision.is_none(),
            "TASK_NOT_APPLIED"
        );
        self.refresh_assets()?;
        let view = self.checks.start(crate::checks::Request {
            task: id,
            actor: self.invocation_actor.clone(),
            path: self.project.path.clone(),
            epoch: self.source_epoch,
            scene: self.engine.scene(),
            assets: self.assets.clone(),
            spec: serde_json::from_value(args["spec"].clone())?,
        })?;
        self.tasks.touch(id);
        Ok(json!({"validation":view,"source_unchanged":true,"scene_saved":false}))
    }
    pub(super) fn cancel_task_check(&mut self, args: &Value) -> Result<Value> {
        self.check_project(args)?;
        let id = serde_json::from_value(args["task_id"].clone())?;
        self.tasks
            .get(id, &self.project.path, self.engine.scene().project_id)?;
        ensure!(
            self.checks
                .get(
                    id,
                    &self.project.path,
                    self.engine.scene().project_id,
                    self.source_epoch,
                    self.engine.scene().revision
                )
                .is_some(),
            "VALIDATION_NOT_FOUND"
        );
        self.checks.cancel(id)?;
        Ok(
            json!({"validation":self.checks.get(id,&self.project.path,self.engine.scene().project_id,self.source_epoch,self.engine.scene().revision),"source_unchanged":true}),
        )
    }
    pub fn poll_checks(&mut self) {
        for id in self.checks.poll() {
            if let Some(view) = self.checks.get_unscoped(id) {
                let passed = view.phase == crate::checks::Phase::Passed;
                self.log(
                    &view.actor,
                    format!(
                        "Görev denetimi {} · {:?} · r{}",
                        view.task_id, view.phase, view.source_revision
                    ),
                    !passed,
                );
                self.append_audit(json!({"time_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(),"actor":view.actor,"tool":"task_validation_completed","project_id":view.project_id,"task_id":view.task_id,"validation_id":view.id,"source_revision":view.source_revision,"source_sha256":view.source_sha256,"phase":view.phase,"request_sha256":torutgen_assets::hash(&serde_json::to_vec(&view.spec).unwrap_or_default()),"response_sha256":torutgen_assets::hash(&serde_json::to_vec(&view).unwrap_or_default()),"success":passed}));
            }
        }
    }
}
