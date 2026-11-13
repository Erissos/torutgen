//! Isolated task checks: one worker, bounded snapshots/steps, cooperative cancellation, no source writes.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use torutgen_assets::AssetLibrary;
use torutgen_core::Scene;
use torutgen_runtime::{InputState, Runtime};
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    pub steps: Vec<Step>,
    #[serde(default)]
    pub assertions: Vec<Assertion>,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    pub ticks: u32,
    #[serde(default)]
    pub input: InputState,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Assertion {
    GameValue {
        key: String,
        value: Value,
    },
    EntityExists {
        id: Uuid,
        exists: bool,
    },
    TransformNear {
        id: Uuid,
        field: TransformField,
        value: [f32; 3],
        tolerance: f32,
    },
}
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TransformField {
    Position,
    Rotation,
    Scale,
}
impl Spec {
    fn total(&self) -> u32 {
        self.steps.iter().map(|s| s.ticks).sum()
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.steps.is_empty()
                && self.steps.len() <= 8
                && self.steps.iter().all(|s| (1..=600).contains(&s.ticks))
                && self.total() <= 600,
            "VALIDATION_LIMIT: use 1..8 steps, at most 600 total tick calls"
        );
        ensure!(
            self.assertions.len() <= 32 && serde_json::to_vec(self)?.len() <= 16 * 1024,
            "VALIDATION_LIMIT: at most 32 assertions / 16 KiB spec"
        );
        for step in &self.steps {
            step.input.validate()?;
        }
        for assertion in &self.assertions {
            match assertion {
                Assertion::GameValue { key, value } => ensure!(
                    !key.is_empty()
                        && key.len() <= 64
                        && !value.is_object()
                        && !value.is_array()
                        && serde_json::to_vec(value)?.len() <= 1024,
                    "VALIDATION_ASSERTION: use a scalar game field up to 1024 bytes"
                ),
                Assertion::TransformNear {
                    value, tolerance, ..
                } => ensure!(
                    value.iter().all(|n| n.is_finite())
                        && tolerance.is_finite()
                        && (0.000001..=1000.).contains(tolerance),
                    "VALIDATION_ASSERTION: finite transform/tolerance required"
                ),
                _ => (),
            }
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    Queued,
    Running,
    Passed,
    Failed,
    Cancelled,
}
impl Phase {
    fn terminal(self) -> bool {
        matches!(self, Self::Passed | Self::Failed | Self::Cancelled)
    }
}
#[derive(Clone, Serialize)]
pub(crate) struct View {
    pub id: Uuid,
    pub task_id: Uuid,
    pub actor: String,
    pub project_id: Uuid,
    pub project_path: PathBuf,
    pub source_revision: u64,
    pub source_sha256: String,
    pub spec: Spec,
    pub phase: Phase,
    pub completed_steps: u32,
    pub total_steps: u32,
    pub cancellation_requested: bool,
    pub matches_current_source: bool,
    pub verified_current: bool,
    pub report: Option<Report>,
    pub error: Option<String>,
}
#[derive(Clone, Serialize)]
pub(crate) struct Report {
    pub schema_and_references_checked: bool,
    pub runtime_tick: u64,
    pub processed_steps: u32,
    pub assertions: Vec<AssertionResult>,
    pub passed: bool,
    pub scope: &'static str,
}
#[derive(Clone, Serialize)]
pub(crate) struct AssertionResult {
    pub expectation: Assertion,
    pub actual: Value,
    pub passed: bool,
}
struct Ticket {
    view: View,
    epoch: Uuid,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU32>,
}
pub(crate) struct Request<'a> {
    pub task: Uuid,
    pub actor: String,
    pub path: PathBuf,
    pub epoch: Uuid,
    pub scene: &'a Scene,
    pub assets: Arc<AssetLibrary>,
    pub spec: Spec,
}
struct Work {
    pub task: Uuid,
    pub scene: Arc<Scene>,
    pub assets: Arc<AssetLibrary>,
    pub spec: Spec,
}
type Completion = (Uuid, Result<Report, String>);
pub(crate) struct Checks {
    tickets: BTreeMap<Uuid, Ticket>,
    order: VecDeque<Uuid>,
    queue: VecDeque<Work>,
    active: Option<Uuid>,
    sender: mpsc::SyncSender<Completion>,
    receiver: mpsc::Receiver<Completion>,
}
impl Default for Checks {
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
struct SnapshotBuffer(Vec<u8>);
impl std::io::Write for SnapshotBuffer {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.0.len() + bytes.len() > 16 * 1024 * 1024 {
            return Err(std::io::Error::other(
                "VALIDATION_LIMIT: source snapshot exceeds 16 MiB",
            ));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl Checks {
    pub fn start(&mut self, work: Request<'_>) -> Result<View> {
        work.spec.validate()?;
        ensure!(
            self.active.is_none_or(|id| id != work.task)
                && !self.queue.iter().any(|w| w.task == work.task),
            "VALIDATION_ACTIVE: task already has a pending check"
        );
        ensure!(
            self.queue.len() + usize::from(self.active.is_some()) < 4,
            "VALIDATION_LIMIT: at most four pending checks"
        );
        ensure!(
            work.scene
                .entities
                .values()
                .filter(|e| e.collider.is_some())
                .count()
                <= 1024
                && work
                    .scene
                    .entities
                    .values()
                    .filter(|e| e.behavior.as_ref().is_some_and(|b| b.enabled))
                    .count()
                    <= 64,
            "VALIDATION_LIMIT: snapshot supports at most 1024 colliders and 64 active behaviors"
        );
        let triangles = work
            .scene
            .entities
            .values()
            .filter(|e| {
                e.collider
                    .as_ref()
                    .is_some_and(|c| matches!(c.shape, torutgen_core::ColliderShape::Mesh))
            })
            .filter_map(|e| e.mesh_renderer.as_ref()?.asset)
            .filter_map(|id| work.scene.assets.get(&id))
            .map(|a| a.metadata.triangles as u64)
            .sum::<u64>();
        ensure!(
            triangles <= 2_000_000,
            "VALIDATION_LIMIT: mesh collider triangle budget"
        );
        let mut snapshot = SnapshotBuffer(Vec::new());
        serde_json::to_writer(&mut snapshot, work.scene)?;
        let view = View {
            id: Uuid::new_v4(),
            task_id: work.task,
            actor: work.actor.clone(),
            project_id: work.scene.project_id,
            project_path: work.path.clone(),
            source_revision: work.scene.revision,
            source_sha256: torutgen_assets::hash(&snapshot.0),
            spec: work.spec.clone(),
            phase: Phase::Queued,
            completed_steps: 0,
            total_steps: work.spec.total(),
            cancellation_requested: false,
            matches_current_source: true,
            verified_current: false,
            report: None,
            error: None,
        };
        self.order.retain(|id| *id != work.task);
        self.order.push_back(work.task);
        self.tickets.insert(
            work.task,
            Ticket {
                view: view.clone(),
                epoch: work.epoch,
                cancel: Arc::default(),
                progress: Arc::default(),
            },
        );
        // Clone only after the snapshot/resource budgets have accepted the borrowed source.
        self.queue.push_back(Work {
            task: work.task,
            scene: Arc::new(work.scene.clone()),
            assets: work.assets,
            spec: work.spec,
        });
        while self.order.len() > 64 {
            if let Some(index) = self
                .order
                .iter()
                .position(|id| self.tickets[id].view.phase.terminal())
            {
                let id = self.order.remove(index).unwrap();
                self.tickets.remove(&id);
            } else {
                break;
            }
        }
        self.launch();
        Ok(view)
    }
    fn launch(&mut self) {
        if self.active.is_some() {
            return;
        }
        let Some(work) = self.queue.pop_front() else {
            return;
        };
        let ticket = self.tickets.get_mut(&work.task).unwrap();
        ticket.view.phase = Phase::Running;
        self.active = Some(work.task);
        let cancel = ticket.cancel.clone();
        let progress = ticket.progress.clone();
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run(&work.scene, &work.assets, &work.spec, &cancel, &progress)
            }))
            .unwrap_or_else(|_| Err(anyhow::anyhow!("VALIDATION_WORKER_PANIC")))
            .map_err(|e| format!("{e:#}").chars().take(2000).collect());
            let _ = sender.send((work.task, result));
        });
    }
    pub fn poll(&mut self) -> Vec<Uuid> {
        let mut finished = Vec::new();
        while let Ok((id, result)) = self.receiver.try_recv() {
            self.active = None;
            if let Some(ticket) = self.tickets.get_mut(&id) {
                ticket.view.completed_steps = ticket.progress.load(Ordering::Acquire);
                if ticket.cancel.load(Ordering::Acquire) {
                    ticket.view.phase = Phase::Cancelled;
                    ticket.view.report = None;
                } else {
                    match result {
                        Ok(report) => {
                            ticket.view.phase = if report.passed {
                                Phase::Passed
                            } else {
                                Phase::Failed
                            };
                            ticket.view.report = Some(report);
                        }
                        Err(error) => {
                            ticket.view.phase = Phase::Failed;
                            ticket.view.error = Some(error);
                        }
                    }
                }
                finished.push(id);
            }
            self.launch();
        }
        finished
    }
    pub fn get(
        &self,
        task: Uuid,
        path: &Path,
        project: Uuid,
        epoch: Uuid,
        revision: u64,
    ) -> Option<View> {
        let ticket = self.tickets.get(&task)?;
        if ticket.view.project_path != path || ticket.view.project_id != project {
            return None;
        }
        let mut view = ticket.view.clone();
        view.completed_steps = ticket.progress.load(Ordering::Acquire);
        view.cancellation_requested = ticket.cancel.load(Ordering::Acquire);
        view.matches_current_source = ticket.epoch == epoch && view.source_revision == revision;
        view.verified_current = view.phase == Phase::Passed && view.matches_current_source;
        Some(view)
    }
    pub fn get_unscoped(&self, task: Uuid) -> Option<View> {
        let ticket = self.tickets.get(&task)?;
        let mut view = ticket.view.clone();
        view.cancellation_requested = ticket.cancel.load(Ordering::Acquire);
        view.matches_current_source = false;
        view.verified_current = false;
        Some(view)
    }
    pub fn cancel(&mut self, task: Uuid) -> Result<()> {
        let ticket = self
            .tickets
            .get_mut(&task)
            .context("VALIDATION_NOT_FOUND")?;
        if ticket.view.phase.terminal() {
            return Ok(());
        }
        ticket.cancel.store(true, Ordering::Release);
        if self.active != Some(task) {
            self.queue.retain(|w| w.task != task);
            ticket.view.phase = Phase::Cancelled;
        }
        Ok(())
    }
}
fn run(
    scene: &Scene,
    assets: &Arc<AssetLibrary>,
    spec: &Spec,
    cancel: &AtomicBool,
    progress: &AtomicU32,
) -> Result<Report> {
    let deadline = Instant::now() + Duration::from_secs(15);
    let boundary = || -> Result<()> {
        ensure!(!cancel.load(Ordering::Acquire), "VALIDATION_CANCELLED");
        ensure!(
            Instant::now() < deadline,
            "VALIDATION_TIMEOUT: exceeded 15 seconds at a safe tick boundary"
        );
        Ok(())
    };
    boundary()?;
    let mut runtime = Runtime::default();
    runtime.set_assets(assets.clone())?;
    let session = runtime.start(scene)?;
    runtime.pause(session)?;
    for step in &spec.steps {
        runtime.set_input(session, step.input)?;
        for _ in 0..step.ticks {
            boundary()?;
            runtime.step(session, 1)?;
            progress.fetch_add(1, Ordering::Release);
        }
    }
    boundary()?;
    let status = runtime.status();
    let world = runtime.scene()?;
    let assertions = spec
        .assertions
        .iter()
        .map(|expectation| {
            let actual = match expectation {
                Assertion::GameValue { key, .. } => observed_scalar(status.game.get(key)),
                Assertion::EntityExists { id, .. } => json!(world.entities.contains_key(id)),
                Assertion::TransformNear { id, field, .. } => world
                    .entities
                    .get(id)
                    .map(|e| {
                        json!(match field {
                            TransformField::Position => e.transform.position,
                            TransformField::Rotation => e.transform.rotation_degrees,
                            TransformField::Scale => e.transform.scale,
                        })
                    })
                    .unwrap_or(Value::Null),
            };
            let passed = match expectation {
                Assertion::GameValue { key, value } => status.game.get(key) == Some(value),
                Assertion::EntityExists { exists, .. } => actual == json!(exists),
                Assertion::TransformNear {
                    value, tolerance, ..
                } => actual.as_array().is_some_and(|a| {
                    a.len() == 3
                        && a.iter().zip(value).all(|(a, b)| {
                            a.as_f64()
                                .is_some_and(|a| (a - *b as f64).abs() <= *tolerance as f64)
                        })
                }),
            };
            AssertionResult {
                expectation: expectation.clone(),
                actual,
                passed,
            }
        })
        .collect::<Vec<_>>();
    Ok(Report {
        schema_and_references_checked: true,
        runtime_tick: status.tick,
        processed_steps: progress.load(Ordering::Acquire),
        passed: assertions.iter().all(|c| c.passed),
        assertions,
        scope: "Isolated CPU runtime and explicit assertions only; no GPU/audio output, source writes, external tools or human playability claim.",
    })
}

fn observed_scalar(value: Option<&Value>) -> Value {
    match value {
        None => json!({"missing":true}),
        Some(Value::Object(_)) => json!({"type":"object","omitted":true}),
        Some(Value::Array(values)) => json!({"type":"array","items":values.len(),"omitted":true}),
        Some(Value::String(text)) if text.len() > 256 => {
            json!({"type":"string","bytes":text.len(),"preview":text.chars().take(128).collect::<String>(),"truncated":true})
        }
        Some(value) => value.clone(),
    }
}

#[cfg(test)]
mod tests;
