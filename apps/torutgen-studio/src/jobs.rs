//! Bounded background import. Workers only prepare immutable assets; the UI thread commits.
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
        mpsc,
    },
};
use torutgen_assets::{AssetKind, AssetLibrary, AssetLicense, AssetRecord};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Queued,
    Importing,
    Loading,
    Ready,
    Applied,
    Conflict,
    Cancelling,
    Cancelled,
    Failed,
}
impl Phase {
    pub fn finished(&self) -> bool {
        matches!(
            self,
            Self::Applied | Self::Conflict | Self::Cancelled | Self::Failed
        )
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub id: Uuid,
    pub project_path: PathBuf,
    pub artifact_sha256: Option<String>,
    pub project_id: Uuid,
    pub base_revision: u64,
    pub asset_id: Uuid,
    pub title: String,
    pub source: String,
    pub actor: String,
    pub phase: Phase,
    pub completed_steps: u8,
    pub total_steps: u8,
    pub scene_applied: bool,
    pub scene_saved: bool,
    pub message: String,
    pub applied_revision: Option<u64>,
}
pub struct Import {
    pub project_path: PathBuf,
    pub project_id: Uuid,
    pub base_revision: u64,
    pub root: PathBuf,
    pub asset_id: Uuid,
    pub source: String,
    pub selected_file: Option<PathBuf>,
    pub name: String,
    pub kind: AssetKind,
    pub license: AssetLicense,
    pub revision: u64,
    pub records: BTreeMap<Uuid, AssetRecord>,
    pub previous: Arc<AssetLibrary>,
    pub actor: String,
}
pub struct Prepared {
    pub old_record: Option<AssetRecord>,
    pub record: AssetRecord,
    pub library: Arc<AssetLibrary>,
    pub root: PathBuf,
}
struct Ticket {
    view: View,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
}
type Completion = (Uuid, std::result::Result<Prepared, String>);
pub struct Jobs {
    tickets: BTreeMap<Uuid, Ticket>,
    order: VecDeque<Uuid>,
    queue: VecDeque<(Uuid, Import)>,
    active: Option<Uuid>,
    sender: mpsc::SyncSender<Completion>,
    receiver: mpsc::Receiver<Completion>,
}
impl Default for Jobs {
    fn default() -> Self {
        let (sender, receiver) = mpsc::sync_channel(1);
        Self {
            tickets: BTreeMap::new(),
            order: VecDeque::new(),
            queue: VecDeque::new(),
            active: None,
            sender,
            receiver,
        }
    }
}
impl Jobs {
    pub fn start(&mut self, import: Import) -> Result<View> {
        ensure!(
            self.queue.len() + usize::from(self.active.is_some()) < 16,
            "JOB_LIMIT: at most 16 queued/running imports"
        );
        let id = Uuid::new_v4();
        let view = View {
            id,
            project_path: import.project_path.clone(),
            artifact_sha256: None,
            project_id: import.project_id,
            base_revision: import.base_revision,
            asset_id: import.asset_id,
            title: format!("İçe aktar: {}", import.name),
            source: import.source.clone(),
            actor: import.actor.clone(),
            phase: Phase::Queued,
            completed_steps: 0,
            total_steps: 3,
            scene_applied: false,
            scene_saved: false,
            message: "Sırada; sahne değişmedi".into(),
            applied_revision: None,
        };
        self.tickets.insert(
            id,
            Ticket {
                view: view.clone(),
                cancel: Arc::new(AtomicBool::new(false)),
                stage: Arc::new(AtomicU8::new(0)),
            },
        );
        self.order.push_back(id);
        self.queue.push_back((id, import));
        self.launch();
        self.trim();
        Ok(self.get(id).unwrap_or(view))
    }
    fn launch(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some((id, import)) = self.queue.pop_front() else {
            return;
        };
        let ticket = &mut self.tickets.get_mut(&id).unwrap();
        ticket.view.phase = Phase::Importing;
        ticket.view.message = "Kaynak ve bağımlılıklar işleniyor; sahne değişmedi".into();
        let cancel = ticket.cancel.clone();
        let stage = ticket.stage.clone();
        let sender = self.sender.clone();
        self.active = Some(id);
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                prepare(import, &cancel, &stage)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("WORKER_PANIC: import preparation aborted")))
            .map_err(|e| format!("{e:#}"));
            let _ = sender.send((id, result));
        });
    }
    pub fn get(&self, id: Uuid) -> Option<View> {
        self.tickets.get(&id).map(|ticket| {
            let mut view = ticket.view.clone();
            if matches!(view.phase, Phase::Importing | Phase::Loading)
                && ticket.stage.load(Ordering::Acquire) == 1
                && !ticket.cancel.load(Ordering::Acquire)
            {
                view.phase = Phase::Loading;
                view.completed_steps = 1;
                view.message = "Türev kaynaklar doğrulanıyor; sahne değişmedi".into();
            }
            view
        })
    }
    pub fn list(&self) -> Vec<View> {
        self.order.iter().filter_map(|id| self.get(*id)).collect()
    }
    pub fn cancel(&mut self, id: Uuid) -> Result<View> {
        let ticket = self.tickets.get_mut(&id).context("JOB_NOT_FOUND")?;
        if !ticket.view.phase.finished() {
            ticket.cancel.store(true, Ordering::Release);
            if self.active == Some(id) {
                ticket.view.phase = Phase::Cancelling;
                ticket.view.message =
                    "İptal istendi; hazırlık güvenli sınırda duracak, sahneye uygulanmayacak"
                        .into();
            } else {
                self.queue.retain(|(queued, _)| *queued != id);
                ticket.view.phase = Phase::Cancelled;
                ticket.view.message = "Sıradaki iş iptal edildi; sahne değişmedi".into();
            }
        }
        Ok(self.get(id).unwrap())
    }
    pub fn completions(&mut self) -> Vec<(Uuid, Prepared)> {
        let mut ready = Vec::new();
        while let Ok((id, result)) = self.receiver.try_recv() {
            if self.active == Some(id) {
                self.active = None;
            }
            let ticket = self.tickets.get_mut(&id).unwrap();
            if ticket.cancel.load(Ordering::Acquire) {
                ticket.view.phase = Phase::Cancelled;
                ticket.view.message =
                    "İptal edildi; sahne değişmedi. Hazırlanmış immutable cache dosyaları korunur."
                        .into();
            } else {
                match result {
                    Ok(prepared) => {
                        ticket.view.phase = Phase::Ready;
                        ticket.view.artifact_sha256 = Some(prepared.record.artifact_sha256.clone());
                        ticket.view.completed_steps = 2;
                        ready.push((id, prepared));
                    }
                    Err(error) => {
                        ticket.view.phase = Phase::Failed;
                        ticket.view.message = error;
                    }
                }
            }
            self.launch();
        }
        ready
    }
    pub fn finish(&mut self, id: Uuid, result: Result<u64>) {
        if let Some(ticket) = self.tickets.get_mut(&id) {
            match result {
                Ok(revision) => {
                    ticket.view.phase = Phase::Applied;
                    ticket.view.completed_steps = 3;
                    ticket.view.scene_applied = true;
                    ticket.view.applied_revision = Some(revision);
                    ticket.view.message =
                        "İçe aktarıldı ve sahne kataloğuna uygulandı; proje henüz kaydedilmedi"
                            .into();
                }
                Err(error) => {
                    let message = format!("{error:#}");
                    ticket.view.phase =
                        if message.contains("CONFLICT") || message.contains("PLAY_MODE_ACTIVE") {
                            Phase::Conflict
                        } else {
                            Phase::Failed
                        };
                    ticket.view.message = message;
                }
            }
        }
    }
    pub fn note_saved(&mut self, path: &std::path::Path, scene: &torutgen_core::Scene) {
        for ticket in self.tickets.values_mut().filter(|t| {
            t.view.project_path == path
                && t.view.project_id == scene.project_id
                && t.view.scene_applied
        }) {
            ticket.view.scene_saved =
                scene
                    .assets
                    .get(&ticket.view.asset_id)
                    .is_some_and(|record| {
                        Some(&record.artifact_sha256) == ticket.view.artifact_sha256.as_ref()
                    });
            if ticket.view.phase == Phase::Applied {
                ticket.view.message = if ticket.view.scene_saved {
                    "İçe aktarıldı; varlık kaydı proje dosyasına yazıldı".into()
                } else {
                    "İçe aktarıldı ve sahne kataloğuna uygulandı; proje henüz kaydedilmedi".into()
                };
            }
        }
    }
    pub fn can_rebase(
        &self,
        path: &std::path::Path,
        project: Uuid,
        base: u64,
        current: u64,
    ) -> bool {
        if base == current {
            return true;
        }
        if current < base || current - base > 64 {
            return false;
        }
        (base + 1..=current).all(|revision| {
            self.tickets.values().any(|ticket| {
                ticket.view.project_path == path
                    && ticket.view.project_id == project
                    && ticket.view.applied_revision == Some(revision)
            })
        })
    }
    fn trim(&mut self) {
        while self.order.len() > 64 {
            let index = self
                .order
                .iter()
                .position(|id| self.tickets[id].view.phase.finished());
            let Some(index) = index else { break };
            let id = self.order.remove(index).unwrap();
            self.tickets.remove(&id);
        }
    }
}
fn prepare(mut import: Import, cancel: &AtomicBool, stage: &AtomicU8) -> Result<Prepared> {
    ensure!(!cancel.load(Ordering::Acquire), "JOB_CANCELLED");
    if let Some(selected) = &import.selected_file {
        let folder = format!("assets/imports/{}", import.asset_id);
        import.source = torutgen_assets::stage_selected_file(selected, &import.root, &folder)?;
        ensure!(
            !cancel.load(Ordering::Acquire),
            "JOB_CANCELLED: prepared source copies retained"
        );
    }
    if import.kind == AssetKind::Script {
        let path = torutgen_assets::scoped_path(&import.root, &import.source)?;
        let text = torutgen_assets::read_bounded(&path, 128 * 1024)?;
        torutgen_runtime::validate_script(std::str::from_utf8(&text)?)?;
    }
    let record = if import.kind == AssetKind::Model {
        torutgen_assets::import_model(
            &import.root,
            &import.source,
            import.asset_id,
            import.name,
            import.license,
            &Default::default(),
            import.revision,
        )?
    } else {
        torutgen_assets::import_file(
            &import.root,
            &import.source,
            import.asset_id,
            import.name,
            import.kind,
            import.license,
            import.revision,
        )?
    };
    stage.store(1, Ordering::Release);
    ensure!(!cancel.load(Ordering::Acquire), "JOB_CANCELLED");
    let old_record = import.records.get(&import.asset_id).cloned();
    let mut records = import.records;
    records.insert(record.id, record.clone());
    let library = Arc::new(AssetLibrary::load(
        &import.root,
        &records,
        Some(&import.previous),
    )?);
    ensure!(!cancel.load(Ordering::Acquire), "JOB_CANCELLED");
    Ok(Prepared {
        old_record,
        record,
        library,
        root: import.root,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec(root: PathBuf) -> Import {
        Import {
            project_path: root.join("game.scene.json"),
            project_id: Uuid::new_v4(),
            base_revision: 0,
            root,
            asset_id: Uuid::new_v4(),
            source: "rules.rhai".into(),
            selected_file: None,
            name: "Rules".into(),
            kind: AssetKind::Script,
            license: AssetLicense {
                identifier: "LicenseRef-Test".into(),
                attribution: "Local test".into(),
                source_url: "local:test".into(),
            },
            revision: 1,
            records: Default::default(),
            previous: Arc::default(),
            actor: "Test".into(),
        }
    }
    fn directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!("torutgen-jobs-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("rules.rhai"), "fn tick(ctx){#{actions:[]}}").unwrap();
        path
    }
    fn wait(jobs: &mut Jobs) -> Vec<(Uuid, Prepared)> {
        // This checks completion semantics, not import latency. Native smoke tests measure latency.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline {
            let ready = jobs.completions();
            if !ready.is_empty() || jobs.list().iter().all(|v| v.phase.finished()) {
                return ready;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("worker timeout after 15s: {:?}", jobs.list())
    }
    fn cleanup(path: PathBuf) {
        assert!(
            path.starts_with(std::env::temp_dir())
                && path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("torutgen-jobs-")
        );
        std::fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn worker_prepares_without_claiming_scene_commit_or_save() {
        let root = directory();
        let mut jobs = Jobs::default();
        let view = jobs.start(spec(root.clone())).unwrap();
        let ready = wait(&mut jobs);
        assert_eq!(ready.len(), 1);
        let state = jobs.get(view.id).unwrap();
        assert_eq!(state.phase, Phase::Ready);
        assert!(!state.scene_applied && !state.scene_saved);
        jobs.finish(view.id, Ok(1));
        assert_eq!(jobs.get(view.id).unwrap().phase, Phase::Applied);
        assert!(!jobs.get(view.id).unwrap().scene_saved);
        cleanup(root);
    }
    #[test]
    fn cancellation_discards_prepared_result_and_never_claims_rollback() {
        let root = directory();
        let mut jobs = Jobs::default();
        let id = jobs.start(spec(root.clone())).unwrap().id;
        jobs.cancel(id).unwrap();
        assert!(wait(&mut jobs).is_empty());
        assert_eq!(jobs.get(id).unwrap().phase, Phase::Cancelled);
        assert!(!jobs.get(id).unwrap().scene_applied);
        assert_eq!(
            std::fs::read_to_string(root.join("rules.rhai")).unwrap(),
            "fn tick(ctx){#{actions:[]}}"
        );
        cleanup(root);
    }
    #[test]
    fn stale_commit_has_explicit_conflict_and_preserves_prepared_cache() {
        let root = directory();
        let mut jobs = Jobs::default();
        let id = jobs.start(spec(root.clone())).unwrap().id;
        let ready = wait(&mut jobs);
        let artifact = root.join(&ready[0].1.record.artifact_path);
        jobs.finish(
            id,
            Err(anyhow::anyhow!(
                "REVISION_CONFLICT: human edited while import ran"
            )),
        );
        assert_eq!(jobs.get(id).unwrap().phase, Phase::Conflict);
        assert!(artifact.is_file());
        assert!(!jobs.get(id).unwrap().scene_applied);
        cleanup(root);
    }
    #[test]
    fn invalid_behavior_finishes_failed_without_publishing_an_asset() {
        let root = directory();
        std::fs::write(root.join("rules.rhai"), "fn tick(").unwrap();
        let mut jobs = Jobs::default();
        let id = jobs.start(spec(root.clone())).unwrap().id;
        assert!(wait(&mut jobs).is_empty());
        assert_eq!(jobs.get(id).unwrap().phase, Phase::Failed);
        cleanup(root);
    }
}
