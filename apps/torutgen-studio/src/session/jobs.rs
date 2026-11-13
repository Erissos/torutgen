use super::*;
impl App {
    pub(super) fn start_import(&mut self, args: &Value, reimport: bool) -> Result<Value> {
        self.start_import_with_grant(args, reimport, None)
    }
    pub(super) fn start_import_with_grant(
        &mut self,
        args: &Value,
        reimport: bool,
        selected_file: Option<PathBuf>,
    ) -> Result<Value> {
        self.check_project(args)?;
        ensure!(!self.runtime.active(), "PLAY_MODE_ACTIVE");
        let base = args["base_revision"]
            .as_u64()
            .context("base_revision required")?;
        ensure!(base == self.engine.scene().revision, "REVISION_CONFLICT");
        let (id, source, name, kind, license, revision) = if reimport {
            let id: Uuid = serde_json::from_value(args["asset_id"].clone())?;
            let old = self
                .engine
                .scene()
                .assets
                .get(&id)
                .context("ASSET_NOT_FOUND")?;
            (
                id,
                old.source_path.clone(),
                old.name.clone(),
                old.kind,
                old.license.clone(),
                old.revision
                    .checked_add(1)
                    .context("Asset revision exhausted")?,
            )
        } else {
            (
                Uuid::new_v4(),
                args["source"]
                    .as_str()
                    .context("source required")?
                    .to_string(),
                args["name"].as_str().context("name required")?.to_string(),
                args.get("kind")
                    .map(|v| serde_json::from_value(v.clone()))
                    .transpose()?
                    .unwrap_or(torutgen_assets::AssetKind::Model),
                serde_json::from_value(args["license"].clone())?,
                1,
            )
        };
        let root = self
            .project
            .path
            .parent()
            .context("Project root missing")?
            .to_path_buf();
        let source = if let Some(selected) = &selected_file {
            ensure!(
                !reimport,
                "ASSET_PATH: selected grant only for initial import"
            );
            let filename = selected
                .file_name()
                .and_then(|n| n.to_str())
                .context("ASSET_PATH: UTF-8 filename required")?;
            torutgen_assets::validate_relative(filename)?;
            format!("assets/imports/{id}/{filename}")
        } else {
            torutgen_assets::scoped_path(&root, &source)?;
            source
        };
        license.validate()?;
        ensure!(
            !name.trim().is_empty() && name.len() <= 256,
            "ASSET_NAME: use a name of 1..256 bytes"
        );
        let view = self.jobs.start(crate::jobs::Import {
            project_path: self.project.path.clone(),
            project_id: self.engine.scene().project_id,
            base_revision: base,
            root,
            asset_id: id,
            source,
            selected_file,
            name,
            kind,
            license,
            revision,
            records: self.engine.scene().assets.clone(),
            previous: self.assets.clone(),
            actor: self.invocation_actor.clone(),
        })?;
        Ok(json!({"job":view,"scene_applied":false,"scene_saved":false}))
    }
    pub fn poll_jobs(&mut self) {
        for (id, prepared) in self.jobs.completions() {
            let view = self.jobs.get(id).unwrap();
            let result = (|| -> Result<u64> {
                ensure!(
                    view.project_path == self.project.path
                        && view.project_id == self.engine.scene().project_id
                        && self.project.path.parent() == Some(prepared.root.as_path()),
                    "PROJECT_CONFLICT: prepared import belongs to a different project; cache preserved"
                );
                ensure!(
                    self.jobs.can_rebase(
                        &self.project.path,
                        self.engine.scene().project_id,
                        view.base_revision,
                        self.engine.scene().revision
                    ),
                    "REVISION_CONFLICT: scene changed during import; inspect and retry; prepared cache preserved"
                );
                ensure!(
                    !self.runtime.active(),
                    "PLAY_MODE_ACTIVE: stop and retry the prepared import"
                );
                ensure!(
                    self.engine.scene().assets.get(&prepared.record.id)
                        == prepared.old_record.as_ref(),
                    "ASSET_CONFLICT: the asset changed during preparation; inspect and retry"
                );
                let library = Arc::new(
                    self.assets
                        .merge_prepared(&prepared.record, &prepared.library)?,
                );
                self.engine.apply(
                    self.engine.scene().revision,
                    &[Command::UpsertAsset {
                        asset: Box::new(prepared.record),
                    }],
                    false,
                )?;
                self.assets = library;
                self.asset_revision = self.engine.scene().revision;
                if let Some(renderer) = &mut self.renderer {
                    renderer.set_assets(self.assets.clone());
                }
                Ok(self.engine.scene().revision)
            })();
            self.jobs.finish(id, result);
        }
        let jobs = self.jobs.list();
        self.observed_jobs
            .retain(|id, _| jobs.iter().any(|job| job.id == *id));
        for job in jobs.into_iter().filter(|job| job.phase.finished()) {
            if self.observed_jobs.get(&job.id) != Some(&job.phase) {
                self.observed_jobs.insert(job.id, job.phase.clone());
                let error = matches!(
                    job.phase,
                    crate::jobs::Phase::Failed | crate::jobs::Phase::Conflict
                );
                self.log(
                    &job.actor,
                    format!("{} · {}", job.title, job.message),
                    error,
                );
                self.append_audit(json!({"event":"background_job_completed","time_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis(),"job":job,"error":error}));
            }
        }
    }
}
