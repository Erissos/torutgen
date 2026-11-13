use super::*;
#[test]
fn observed_game_values_cannot_expand_a_retained_check_report_without_bound() {
    for value in [
        json!({"nested":["x".repeat(100_000)]}),
        json!(["x".repeat(100_000)]),
        json!("🦀".repeat(8000)),
    ] {
        assert!(
            serde_json::to_vec(&observed_scalar(Some(&value)))
                .unwrap()
                .len()
                < 1024
        );
    }
    assert_eq!(observed_scalar(None), json!({"missing":true}));
    assert_eq!(observed_scalar(Some(&Value::Null)), Value::Null);
    assert_eq!(observed_scalar(Some(&json!(12))), json!(12));
}
struct Fixture {
    task: Uuid,
    actor: String,
    path: PathBuf,
    epoch: Uuid,
    scene: Arc<Scene>,
    assets: Arc<AssetLibrary>,
    spec: Spec,
}
fn start(checks: &mut Checks, work: Fixture) -> Result<View> {
    checks.start(Request {
        task: work.task,
        actor: work.actor,
        path: work.path,
        epoch: work.epoch,
        scene: work.scene.as_ref(),
        assets: work.assets,
        spec: work.spec,
    })
}
fn work() -> Fixture {
    let mut scene = Scene::default();
    scene
        .entities
        .get_mut(&torutgen_core::STARTER_CUBE)
        .unwrap()
        .motion = Some(torutgen_core::Motion {
        angular_velocity_degrees: [0., 60., 0.],
        ..Default::default()
    });
    Fixture {
        task: Uuid::new_v4(),
        actor: "Local test".into(),
        path: PathBuf::from("test.scene.json"),
        epoch: Uuid::new_v4(),
        scene: Arc::new(scene),
        assets: Arc::default(),
        spec: Spec {
            steps: vec![Step {
                ticks: 60,
                input: InputState::default(),
            }],
            assertions: vec![Assertion::TransformNear {
                id: torutgen_core::STARTER_CUBE,
                field: TransformField::Rotation,
                value: [0., 60., 0.],
                tolerance: 0.001,
            }],
        },
    }
}
fn wait(checks: &mut Checks, task: Uuid) -> View {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        checks.poll();
        let view = checks.get_unscoped(task).unwrap();
        if view.phase.terminal() {
            return view;
        }
        assert!(Instant::now() < deadline, "check worker timed out");
        std::thread::sleep(Duration::from_millis(3));
    }
}
#[test]
fn actual_isolated_runtime_assertions_preserve_the_source_and_mark_stale_results() {
    let mut checks = Checks::default();
    let work = work();
    let task = work.task;
    let path = work.path.clone();
    let epoch = work.epoch;
    let before = work.scene.clone();
    let view = start(&mut checks, work).unwrap();
    assert_eq!(
        view.source_sha256,
        torutgen_assets::hash(&serde_json::to_vec(before.as_ref()).unwrap())
    );
    let result = wait(&mut checks, task);
    assert_eq!(result.phase, Phase::Passed);
    assert_eq!(result.report.unwrap().runtime_tick, 60);
    assert!(
        checks
            .get(task, &path, before.project_id, epoch, before.revision)
            .unwrap()
            .verified_current
    );
    assert!(
        !checks
            .get(
                task,
                &path,
                before.project_id,
                Uuid::new_v4(),
                before.revision
            )
            .unwrap()
            .verified_current
    );
    assert!(
        !checks
            .get(task, &path, before.project_id, epoch, before.revision + 1)
            .unwrap()
            .verified_current
    );
    assert!(
        checks
            .get(
                task,
                Path::new("copy.scene.json"),
                before.project_id,
                epoch,
                before.revision
            )
            .is_none()
    );
    assert_eq!(
        before.entities[&torutgen_core::STARTER_CUBE]
            .transform
            .rotation_degrees,
        [0.; 3]
    );
}
#[test]
fn failed_expectations_are_engine_results_and_never_verified_current() {
    let mut checks = Checks::default();
    let mut work = work();
    work.spec.assertions = vec![
        Assertion::GameValue {
            key: "score".into(),
            value: json!(99),
        },
        Assertion::EntityExists {
            id: Uuid::new_v4(),
            exists: true,
        },
    ];
    let task = work.task;
    let path = work.path.clone();
    let epoch = work.epoch;
    let scene = work.scene.clone();
    start(&mut checks, work).unwrap();
    let result = wait(&mut checks, task);
    assert_eq!(result.phase, Phase::Failed);
    let report = result.report.unwrap();
    assert_eq!(report.assertions.len(), 2);
    assert!(report.assertions.iter().all(|r| !r.passed));
    let view = checks
        .get(task, &path, scene.project_id, epoch, scene.revision)
        .unwrap();
    assert!(view.matches_current_source);
    assert!(!view.verified_current);
}
#[test]
fn queued_and_running_cancellation_cannot_publish_a_passing_report() {
    let mut checks = Checks::default();
    let first = work();
    let first_id = first.task;
    start(&mut checks, first).unwrap();
    let second = work();
    let second_id = second.task;
    start(&mut checks, second).unwrap();
    checks.cancel(second_id).unwrap();
    assert_eq!(
        checks.get_unscoped(second_id).unwrap().phase,
        Phase::Cancelled
    );
    checks.cancel(first_id).unwrap();
    let result = wait(&mut checks, first_id);
    assert_eq!(result.phase, Phase::Cancelled);
    assert!(result.report.is_none());
    assert!(result.cancellation_requested);
}
#[test]
fn bounded_specs_and_queue_reject_before_replacing_an_existing_result() {
    let mut checks = Checks::default();
    let mut invalid = work();
    invalid.spec.steps[0].ticks = 601;
    assert!(start(&mut checks, invalid).is_err());
    let mut invalid = work();
    invalid.spec.assertions = vec![Assertion::GameValue {
        key: "score".into(),
        value: json!({"nested":"not scalar"}),
    }];
    assert!(start(&mut checks, invalid).is_err());
    for _ in 0..4 {
        start(&mut checks, work()).unwrap();
    }
    assert!(
        start(&mut checks, work())
            .err()
            .unwrap()
            .to_string()
            .contains("VALIDATION_LIMIT")
    );
    let ids = checks.order.iter().copied().collect::<Vec<_>>();
    for id in ids {
        checks.cancel(id).unwrap();
    }
    assert_eq!(checks.tickets.len(), 4);
}
