use super::*;
use torutgen_core::{
    Behavior, BodyMode, Character, Collider, ColliderShape, Components, Entity, RigidBody,
    Transform,
};
fn entity(id: u128, name: &str, position: [f32; 3], components: Components) -> Entity {
    Entity {
        id: Uuid::from_u128(id),
        name: name.into(),
        parent: None,
        visible: true,
        components: Components {
            transform: Transform {
                position,
                ..Default::default()
            },
            ..components
        },
    }
}
fn physics_scene() -> Scene {
    let mut s = Scene::default();
    s.entities.clear();
    s.entities.insert(
        Uuid::from_u128(1),
        entity(
            1,
            "ground",
            [0., -0.5, 0.],
            Components {
                collider: Some(Collider {
                    half_extents: [10., 0.5, 10.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    s.entities.insert(
        Uuid::from_u128(2),
        entity(
            2,
            "player",
            [-2., 0.8, 0.],
            Components {
                rigid_body: Some(RigidBody {
                    mode: BodyMode::Kinematic,
                    ..Default::default()
                }),
                collider: Some(Collider {
                    shape: ColliderShape::Capsule,
                    radius: 0.3,
                    half_height: 0.4,
                    ..Default::default()
                }),
                character: Some(Character::default()),
                ..Default::default()
            },
        ),
    );
    s
}
#[test]
fn character_is_blocked_by_walls_and_can_jump() {
    let mut s = physics_scene();
    s.entities.insert(
        Uuid::from_u128(3),
        entity(
            3,
            "wall",
            [0., 1., 0.],
            Components {
                collider: Some(Collider {
                    half_extents: [0.2, 1., 4.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut r = Runtime::default();
    let session = r.start(&s).unwrap();
    r.pause(session).unwrap();
    r.step(session, 30).unwrap();
    assert!(r.physics.grounded(Uuid::from_u128(2)));
    r.set_input(
        session,
        InputState {
            move_x: 1.,
            ..Default::default()
        },
    )
    .unwrap();
    r.step(session, 120).unwrap();
    let p = r.scene().unwrap().entities[&Uuid::from_u128(2)]
        .transform
        .position;
    assert!(p[0] < -0.49 && p[0] > -0.6, "{p:?}");
    assert!((p[1] - 0.71).abs() < 0.04);
    r.set_input(
        session,
        InputState {
            jump: true,
            ..Default::default()
        },
    )
    .unwrap();
    r.step(session, 15).unwrap();
    assert!(
        r.scene().unwrap().entities[&Uuid::from_u128(2)]
            .transform
            .position[1]
            > 1.5
    );
    r.set_input(session, InputState::default()).unwrap();
    r.step(session, 90).unwrap();
    assert!(r.physics.grounded(Uuid::from_u128(2)));
    assert_eq!(&s, r.source.as_ref().unwrap().as_ref());
}
#[test]
fn dynamic_body_falls_and_rests_on_collision_floor() {
    let mut s = physics_scene();
    s.entities.remove(&Uuid::from_u128(2));
    s.entities.insert(
        Uuid::from_u128(4),
        entity(
            4,
            "ball",
            [0., 3., 0.],
            Components {
                rigid_body: Some(RigidBody {
                    mode: BodyMode::Dynamic,
                    ..Default::default()
                }),
                collider: Some(Collider {
                    shape: ColliderShape::Sphere,
                    radius: 0.3,
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut r = Runtime::default();
    let id = r.start(&s).unwrap();
    r.pause(id).unwrap();
    r.step(id, 240).unwrap();
    let y = r.scene().unwrap().entities[&Uuid::from_u128(4)]
        .transform
        .position[1];
    assert!((y - 0.3).abs() < 0.03, "{y}");
}
#[test]
fn sensor_reports_enter_stay_and_exit() {
    let mut s = physics_scene();
    s.entities.insert(
        Uuid::from_u128(5),
        entity(
            5,
            "trigger",
            [-1., 0.8, 0.],
            Components {
                collider: Some(Collider {
                    sensor: true,
                    half_extents: [0.3, 1., 0.5],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut r = Runtime::default();
    let id = r.start(&s).unwrap();
    r.pause(id).unwrap();
    r.set_input(
        id,
        InputState {
            move_x: 1.,
            ..Default::default()
        },
    )
    .unwrap();
    let (mut enter, mut stay, mut exit) = (false, false, false);
    for _ in 0..60 {
        r.step(id, 1).unwrap();
        for c in &r.physics.events {
            if c.entity == Uuid::from_u128(5) {
                enter |= c.entered;
                stay |= !c.entered && !c.exited;
                exit |= c.exited;
            }
        }
    }
    assert!(enter && stay && exit);
}
fn scripted(source: &str) -> (Scene, Arc<AssetLibrary>) {
    let mut s = Scene::default();
    let id = Uuid::from_u128(90);
    let mut assets = AssetLibrary::default();
    assets.scripts.insert(id, Arc::new(source.into()));
    s.assets.insert(
        id,
        torutgen_assets::AssetRecord {
            id,
            name: "test".into(),
            kind: torutgen_assets::AssetKind::Script,
            source_path: "test.rhai".into(),
            source_sha256: "0".repeat(64),
            artifact_path: format!(".torutgen/assets/{id}/{}.rhai", "0".repeat(64)),
            artifact_sha256: "0".repeat(64),
            dependencies: Vec::new(),
            license: torutgen_assets::AssetLicense {
                identifier: "LicenseRef-Test".into(),
                attribution: String::new(),
                source_url: String::new(),
            },
            revision: 1,
            metadata: Default::default(),
        },
    );
    s.entities
        .get_mut(&torutgen_core::STARTER_CUBE)
        .unwrap()
        .behavior = Some(Behavior {
        script: id,
        enabled: true,
        parameters: Map::new(),
    });
    (s, Arc::new(assets))
}
#[test]
fn script_custom_state_and_game_actions_are_reusable() {
    let (s, assets) = scripted(
        "fn tick(ctx){let count=if ctx.tick==0 {0}else{ctx.state.count};#{state:#{count:count+1},actions:[#{op:\"move\",delta:[ctx.dt,0.0,0.0]},#{op:\"game\",values:#{score:count+1}}]}}",
    );
    let mut r = Runtime::default();
    r.set_assets(assets).unwrap();
    let id = r.start(&s).unwrap();
    r.pause(id).unwrap();
    r.step(id, 60).unwrap();
    assert_eq!(r.status().game["score"], 60);
    assert!(
        (r.scene().unwrap().entities[&torutgen_core::STARTER_CUBE]
            .transform
            .position[0]
            - 1.)
            .abs()
            < 0.00001
    );
    let next = r.restart(id).unwrap();
    assert_ne!(id, next);
    assert_eq!(r.status().tick, 0);
    assert_eq!(r.scene().unwrap(), &s);
}
#[test]
fn malformed_actions_do_not_partially_change_world_or_game() {
    let (s, assets) = scripted(
        "fn tick(ctx){#{actions:[#{op:\"game\",values:#{score:999}},#{op:\"move\",delta:[2000000.0,0.0,0.0]}]}}",
    );
    let mut r = Runtime::default();
    r.set_assets(assets).unwrap();
    r.start(&s).unwrap();
    assert!(r.advance(FIXED_SECONDS).is_err());
    assert_eq!(r.scene().unwrap(), &s);
    assert_eq!(r.status().game["score"], 0);
    assert_eq!(r.status().tick, 0);
    assert_eq!(r.state(), State::Paused);
}
#[test]
fn physics_replay_matches_across_frame_rates() {
    let s = physics_scene();
    let (mut a, mut b) = (Runtime::default(), Runtime::default());
    let ia = a.start(&s).unwrap();
    let ib = b.start(&s).unwrap();
    a.set_input(
        ia,
        InputState {
            move_x: 0.4,
            ..Default::default()
        },
    )
    .unwrap();
    b.set_input(
        ib,
        InputState {
            move_x: 0.4,
            ..Default::default()
        },
    )
    .unwrap();
    for _ in 0..60 {
        a.advance(1. / 30.).unwrap();
    }
    for _ in 0..240 {
        b.advance(1. / 120.).unwrap();
    }
    assert_eq!(a.scene().unwrap(), b.scene().unwrap());
}
#[test]
fn exported_replay_verifies_and_rejects_tampered_inputs() {
    let (s, assets) = scripted(
        "fn tick(ctx){#{actions:[#{op:\"move\",delta:[ctx.input.move_x*ctx.dt,0.0,0.0]}]}}",
    );
    let mut r = Runtime::default();
    r.set_assets(assets.clone()).unwrap();
    let id = r.start(&s).unwrap();
    r.pause(id).unwrap();
    r.set_input(
        id,
        InputState {
            move_x: 1.,
            ..Default::default()
        },
    )
    .unwrap();
    r.step(id, 120).unwrap();
    let mut record = r.replay_record().unwrap();
    Runtime::verify_replay(&s, assets.clone(), &record).unwrap();
    record.frames[0].input.move_x = 0.5;
    assert!(Runtime::verify_replay(&s, assets, &record).is_err());
}
#[test]
fn persistent_physics_soak_stays_finite_for_ten_thousand_ticks() {
    let s = physics_scene();
    let mut r = Runtime::default();
    let id = r.start(&s).unwrap();
    r.pause(id).unwrap();
    for _ in 0..20 {
        r.step(id, 500).unwrap();
    }
    assert_eq!(r.status().tick, 10000);
    let p = r.scene().unwrap().entities[&Uuid::from_u128(2)]
        .transform
        .position;
    assert!((p[1] - 0.71).abs() < 0.04);
    assert!(r.physics.grounded(Uuid::from_u128(2)));
}
#[test]
fn script_error_before_physics_does_not_reset_dynamic_velocity_on_resume() {
    let (mut source, assets) = scripted(
        "fn tick(ctx){if ctx.input.interact {return #{actions:[#{op:\"move\",delta:[2000000.0,0.0,0.0]}]};}#{actions:[]}}",
    );
    let e = source
        .entities
        .get_mut(&torutgen_core::STARTER_CUBE)
        .unwrap();
    e.transform.position = [0., 10., 0.];
    e.rigid_body = Some(RigidBody {
        mode: BodyMode::Dynamic,
        ..Default::default()
    });
    e.collider = Some(Collider::default());
    let (mut a, mut b) = (Runtime::default(), Runtime::default());
    a.set_assets(assets.clone()).unwrap();
    b.set_assets(assets).unwrap();
    let ia = a.start(&source).unwrap();
    let ib = b.start(&source).unwrap();
    a.pause(ia).unwrap();
    b.pause(ib).unwrap();
    a.step(ia, 40).unwrap();
    b.step(ib, 40).unwrap();
    b.set_input(
        ib,
        InputState {
            interact: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(b.step(ib, 1).is_err());
    b.resume(ib).unwrap();
    a.step(ia, 1).unwrap();
    b.advance(FIXED_SECONDS).unwrap();
    assert_eq!(a.scene().unwrap(), b.scene().unwrap());
}
#[test]
fn failed_physics_step_requires_restart_and_preserves_the_visible_world() {
    let (mut source, assets) =
        scripted("fn tick(ctx){#{actions:[#{op:\"velocity\",value:[1000.0,0.0,0.0]}]}}");
    let e = source
        .entities
        .get_mut(&torutgen_core::STARTER_CUBE)
        .unwrap();
    e.transform.position = [999999.9, 0., 0.];
    e.rigid_body = Some(RigidBody {
        mode: BodyMode::Dynamic,
        gravity_scale: 0.,
        ..Default::default()
    });
    e.collider = Some(Collider::default());
    let mut r = Runtime::default();
    r.set_assets(assets).unwrap();
    let id = r.start(&source).unwrap();
    assert!(r.advance(FIXED_SECONDS).is_err());
    assert_eq!(r.scene().unwrap(), &source);
    assert!(
        r.resume(id)
            .unwrap_err()
            .to_string()
            .contains("RUNTIME_RESTART_REQUIRED")
    );
    let next = r.restart(id).unwrap();
    assert_ne!(id, next);
    assert_eq!(r.scene().unwrap(), &source);
}
#[test]
fn child_collider_follows_its_moving_parent() {
    let mut scene = physics_scene();
    scene
        .entities
        .get_mut(&Uuid::from_u128(2))
        .unwrap()
        .transform
        .position = [2., 0.8, 0.];
    let parent = Uuid::from_u128(10);
    let child = Uuid::from_u128(11);
    scene.entities.insert(
        parent,
        entity(
            10,
            "moving parent",
            [0., 0., 0.],
            Components {
                motion: Some(torutgen_core::Motion {
                    linear_velocity: [1., 0., 0.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut trigger = entity(
        11,
        "child trigger",
        [0., 0.8, 0.],
        Components {
            collider: Some(Collider {
                sensor: true,
                half_extents: [0.3, 1., 0.3],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    trigger.parent = Some(parent);
    scene.entities.insert(child, trigger);
    let mut r = Runtime::default();
    let id = r.start(&scene).unwrap();
    r.pause(id).unwrap();
    let mut entered = false;
    for _ in 0..180 {
        r.step(id, 1).unwrap();
        entered |= r
            .physics
            .events
            .iter()
            .any(|c| c.entity == child && c.other == Uuid::from_u128(2) && c.entered);
    }
    assert!(entered);
    assert!((r.scene().unwrap().world_matrix(child).unwrap().w_axis.x - 3.).abs() < 0.001);
}

#[test]
fn parented_character_uses_world_collisions_and_local_writeback() {
    let mut scene = physics_scene();
    let player = Uuid::from_u128(2);
    let group = Uuid::from_u128(90);
    let mut parent = entity(90, "rotated group", [5., 0., 3.], Components::default());
    parent.transform.rotation_degrees = [0., 90., 0.];
    parent.transform.scale = [2.; 3];
    scene.entities.insert(group, parent);
    let mut engine = torutgen_core::Engine::new(scene).unwrap();
    engine
        .apply(
            0,
            &[torutgen_core::Command::Reparent {
                ids: vec![player],
                parent: Some(group),
                keep_world: true,
            }],
            false,
        )
        .unwrap();
    let scene = engine.scene().clone();
    let mut runtime = Runtime::default();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 30).unwrap();
    assert!(runtime.physics.grounded(player));
    let before = runtime
        .scene()
        .unwrap()
        .world_matrix(player)
        .unwrap()
        .w_axis
        .truncate();
    runtime
        .set_input(
            session,
            InputState {
                move_x: 1.,
                ..Default::default()
            },
        )
        .unwrap();
    runtime.step(session, 60).unwrap();
    let world = runtime
        .scene()
        .unwrap()
        .world_matrix(player)
        .unwrap()
        .w_axis
        .truncate();
    let mut reference = Runtime::default();
    let reference_session = reference.start(&physics_scene()).unwrap();
    reference.pause(reference_session).unwrap();
    reference.step(reference_session, 30).unwrap();
    reference
        .set_input(
            reference_session,
            InputState {
                move_x: 1.,
                ..Default::default()
            },
        )
        .unwrap();
    reference.step(reference_session, 60).unwrap();
    let expected = reference
        .scene()
        .unwrap()
        .world_matrix(player)
        .unwrap()
        .w_axis
        .truncate();
    assert!(
        world.abs_diff_eq(expected, 0.01),
        "reference {expected:?}, parented {world:?}"
    );
    assert!(world.x - before.x > 4., "movement must make progress");
    assert!((world.y - 0.71).abs() < 0.05);
    assert!((world.z - before.z).abs() < 0.01);
    assert_eq!(runtime.source.as_ref().unwrap().as_ref(), &scene);
    runtime.stop(session).unwrap();
    assert_eq!(engine.scene(), &scene);
}

fn group_bodies(mut scene: Scene, ids: Vec<Uuid>, group_id: u128) -> Scene {
    let group = Uuid::from_u128(group_id);
    let mut parent = entity(group_id, "Level group", [5., 0., 3.], Components::default());
    parent.transform.rotation_degrees = [0., 90., 0.];
    parent.transform.scale = [2.; 3];
    scene.entities.insert(group, parent);
    let mut engine = torutgen_core::Engine::new(scene).unwrap();
    engine
        .apply(
            0,
            &[torutgen_core::Command::Reparent {
                ids,
                parent: Some(group),
                keep_world: true,
            }],
            false,
        )
        .unwrap();
    engine.scene().clone()
}
#[test]
fn grouped_character_wall_jump_and_replay_match_root_simulation() {
    let player = Uuid::from_u128(2);
    let mut base = physics_scene();
    base.entities.insert(
        Uuid::from_u128(3),
        entity(
            3,
            "wall",
            [0., 1., 0.],
            Components {
                collider: Some(Collider {
                    half_extents: [0.2, 1., 4.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let grouped = group_bodies(base.clone(), vec![player, Uuid::from_u128(3)], 90);
    let (mut a, mut b) = (Runtime::default(), Runtime::default());
    let sa = a.start(&base).unwrap();
    let sb = b.start(&grouped).unwrap();
    a.pause(sa).unwrap();
    b.pause(sb).unwrap();
    for (input, ticks) in [
        (InputState::default(), 30),
        (
            InputState {
                move_x: 1.,
                ..Default::default()
            },
            120,
        ),
        (
            InputState {
                jump: true,
                ..Default::default()
            },
            15,
        ),
        (InputState::default(), 90),
    ] {
        a.set_input(sa, input).unwrap();
        b.set_input(sb, input).unwrap();
        a.step(sa, ticks).unwrap();
        b.step(sb, ticks).unwrap();
        let pa = a.scene().unwrap().world_matrix(player).unwrap().w_axis;
        let pb = b.scene().unwrap().world_matrix(player).unwrap().w_axis;
        assert!(pa.abs_diff_eq(pb, 0.02), "root {pa:?}, grouped {pb:?}");
        if ticks == 120 {
            assert!(pb.x < -0.49 && pb.x > -0.61);
        }
        if ticks == 15 {
            assert!(pb.y > 1.5);
        }
    }
    assert!(b.physics.grounded(player));
    assert_eq!(b.source.as_ref().unwrap().as_ref(), &grouped);
    let replay = b.replay_record().unwrap();
    let replayed = Runtime::verify_replay(&grouped, b.assets.clone(), &replay).unwrap();
    assert_eq!(b.scene().unwrap(), replayed.scene().unwrap());
}
#[test]
fn parented_dynamic_body_falls_in_world_and_preserves_source() {
    let ball = Uuid::from_u128(4);
    let mut base = physics_scene();
    base.entities.remove(&Uuid::from_u128(2));
    base.entities.insert(
        ball,
        entity(
            4,
            "box",
            [1., 3., 0.],
            Components {
                rigid_body: Some(RigidBody {
                    mode: BodyMode::Dynamic,
                    ..Default::default()
                }),
                collider: Some(Collider {
                    half_extents: [0.5; 3],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let grouped = group_bodies(base.clone(), vec![ball], 90);
    let (mut a, mut b) = (Runtime::default(), Runtime::default());
    let sa = a.start(&base).unwrap();
    let sb = b.start(&grouped).unwrap();
    a.pause(sa).unwrap();
    b.pause(sb).unwrap();
    a.step(sa, 180).unwrap();
    b.step(sb, 180).unwrap();
    let pa = a.scene().unwrap().world_matrix(ball).unwrap().w_axis;
    let pb = b.scene().unwrap().world_matrix(ball).unwrap().w_axis;
    assert!(pa.abs_diff_eq(pb, 0.01));
    assert!((pb.y - 0.5).abs() < 0.04);
    assert_eq!(b.source.as_ref().unwrap().as_ref(), &grouped);
}
#[test]
fn moving_group_and_independent_physics_parent_do_not_double_transform_children() {
    for (parent_id, child_id) in [(90, 2), (2, 90)] {
        let mut scene = Scene::default();
        scene.entities.clear();
        let parent = Uuid::from_u128(parent_id);
        let child = Uuid::from_u128(child_id);
        scene.entities.insert(
            parent,
            entity(
                parent_id,
                "physical parent",
                [0., 4., 0.],
                Components {
                    rigid_body: Some(RigidBody {
                        mode: BodyMode::Dynamic,
                        ..Default::default()
                    }),
                    collider: Some(Collider {
                        half_extents: [0.4; 3],
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ),
        );
        let mut nested = entity(
            child_id,
            "independent body",
            [3., 0., 0.],
            Components {
                rigid_body: Some(RigidBody {
                    mode: BodyMode::Dynamic,
                    gravity_scale: 0.,
                    ..Default::default()
                }),
                collider: Some(Collider {
                    half_extents: [0.4; 3],
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        nested.parent = Some(parent);
        scene.entities.insert(child, nested);
        let mut runtime = Runtime::default();
        let session = runtime.start(&scene).unwrap();
        runtime.pause(session).unwrap();
        runtime.step(session, 60).unwrap();
        let world = runtime.scene().unwrap();
        let p = world.world_matrix(parent).unwrap().w_axis;
        let c = world.world_matrix(child).unwrap().w_axis;
        assert!(p.y < 0.);
        assert!((c.y - 4.).abs() < 0.001);
        assert!((c.x - 3.).abs() < 0.001);
        assert!(world.entities[&child].transform.position[1] > 4.);
    }
    let mut scene = Scene::default();
    scene.entities.clear();
    let group = Uuid::from_u128(90);
    let child = Uuid::from_u128(2);
    scene.entities.insert(
        group,
        entity(
            90,
            "animated group",
            [0.; 3],
            Components {
                motion: Some(torutgen_core::Motion {
                    linear_velocity: [2., 0., 0.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut ball = entity(
        2,
        "body",
        [0., 2., 0.],
        Components {
            rigid_body: Some(RigidBody {
                mode: BodyMode::Dynamic,
                gravity_scale: 0.,
                ..Default::default()
            }),
            collider: Some(Collider::default()),
            ..Default::default()
        },
    );
    ball.parent = Some(group);
    scene.entities.insert(child, ball);
    let mut runtime = Runtime::default();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 60).unwrap();
    let world = runtime.scene().unwrap().world_matrix(child).unwrap().w_axis;
    assert!((world.x - 2.).abs() < 0.002);
    assert!((world.y - 2.).abs() < 0.001);
}
#[test]
fn compound_sensor_follows_body_same_tick_and_reports_collider_and_body_identity() {
    let (mut scene, assets) = scripted(
        "fn tick(ctx){let n=0;for c in ctx.contacts{if c.entered{n+=1;}} #{actions:[#{op:\"game\",values:#{score:ctx.game.score+n,world_x:ctx.world_position[0],actor_x:ctx.actors[0].world_position[0]}}]}} ",
    );
    let owner = torutgen_core::STARTER_CUBE;
    scene.entities.get_mut(&owner).unwrap().rigid_body = Some(RigidBody {
        mode: BodyMode::Kinematic,
        ..Default::default()
    });
    scene.entities.get_mut(&owner).unwrap().motion = Some(torutgen_core::Motion {
        linear_velocity: [1., 0., 0.],
        ..Default::default()
    });
    scene.entities.get_mut(&owner).unwrap().user_data = Some(torutgen_core::UserData {
        tags: vec!["actor".into()],
        ..Default::default()
    });
    let child = Uuid::from_u128(5);
    let mut sensor = entity(
        5,
        "compound sensor",
        [0.; 3],
        Components {
            collider: Some(Collider {
                sensor: true,
                half_extents: [0.2; 3],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    sensor.parent = Some(owner);
    scene.entities.insert(child, sensor);
    scene.entities.insert(
        Uuid::from_u128(6),
        entity(
            6,
            "target",
            [1., 0., 0.],
            Components {
                collider: Some(Collider {
                    half_extents: [0.1; 3],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut runtime = Runtime::default();
    runtime.set_assets(assets).unwrap();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    assert_eq!(runtime.status().physics.rigid_bodies, 2);
    assert_eq!(runtime.status().physics.colliders, 2);
    assert_eq!(runtime.status().physics.compound_colliders, 1);
    let mut entered = false;
    for _ in 0..60 {
        runtime.step(session, 1).unwrap();
        entered |= runtime.physics.events.iter().any(|c| {
            c.entity == child && c.body == owner && c.other == Uuid::from_u128(6) && c.entered
        });
    }
    assert!(entered);
    assert_eq!(runtime.status().game["score"], json!(1));
    assert!((runtime.status().game["world_x"].as_f64().unwrap() - 59. / 60.).abs() < 0.001);
    assert_eq!(
        runtime.status().game["world_x"],
        runtime.status().game["actor_x"]
    );
}
#[test]
fn compound_child_and_body_despawn_remove_rapier_shapes_in_either_uuid_order() {
    for child_id in [0x10, 0x100] {
        let (mut scene, assets) = scripted(
            "fn tick(ctx){if ctx.tick==2{#{actions:[#{op:\"despawn\"}]}}else{#{actions:[]}}}",
        );
        let owner = Uuid::from_u128(50);
        let mut original = scene.entities.remove(&torutgen_core::STARTER_CUBE).unwrap();
        original.id = owner;
        scene.entities.insert(owner, original);
        scene.entities.get_mut(&owner).unwrap().rigid_body = Some(RigidBody {
            mode: BodyMode::Kinematic,
            ..Default::default()
        });
        let mut sensor = entity(
            child_id,
            "child",
            [0.; 3],
            Components {
                collider: Some(Collider {
                    sensor: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        sensor.parent = Some(owner);
        scene.entities.insert(sensor.id, sensor);
        let mut runtime = Runtime::default();
        runtime.set_assets(assets).unwrap();
        let session = runtime.start(&scene).unwrap();
        runtime.pause(session).unwrap();
        runtime.step(session, 4).unwrap();
        assert!(runtime.scene().unwrap().entities.is_empty());
        assert_eq!(runtime.status().script_entities, 0);
        assert_eq!(runtime.status().physics.rigid_bodies, 0);
        assert_eq!(runtime.status().physics.colliders, 0);
        assert_eq!(runtime.status().physics.compound_colliders, 0);
    }
}

#[test]
fn script_world_context_preserves_local_actions_and_exposes_unavailable_shear_rotation() {
    let (mut scene, assets) = scripted(
        "fn tick(ctx){#{actions:[#{op:\"game\",values:#{local_x:ctx.position[0],world_z:ctx.world_position[2],actor_z:ctx.actors[0].world_position[2],orientation:ctx.world_rotation}},#{op:\"move\",delta:[0.1,0.0,0.0]}]}}",
    );
    let actor = torutgen_core::STARTER_CUBE;
    scene.entities.get_mut(&actor).unwrap().user_data = Some(torutgen_core::UserData {
        tags: vec!["actor".into()],
        ..Default::default()
    });
    let scene = group_bodies(scene, vec![actor], 50);
    let mut runtime = Runtime::default();
    runtime.set_assets(assets).unwrap();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 2).unwrap();
    let game = runtime.status().game;
    assert!((game["world_z"].as_f64().unwrap() + 0.2).abs() < 0.001);
    assert_eq!(game["world_z"], game["actor_z"]);
    assert!((game["local_x"].as_f64().unwrap() - 1.6).abs() < 0.001);
    assert!(game["orientation"].is_array());
    assert!(
        (runtime
            .scene()
            .unwrap()
            .world_matrix(actor)
            .unwrap()
            .w_axis
            .z
            + 0.4)
            .abs()
            < 0.001
    );
    let (mut scene, assets) = scripted(
        "fn tick(ctx){#{actions:[#{op:\"game\",values:#{orientation:ctx.world_rotation}}]}}",
    );
    let group = Uuid::from_u128(50);
    let mut parent = entity(50, "nonuniform", [0.; 3], Components::default());
    parent.transform.scale = [2., 1., 1.];
    scene.entities.insert(group, parent);
    let actor = scene.entities.get_mut(&actor).unwrap();
    actor.parent = Some(group);
    actor.transform.rotation_degrees = [0., 45., 0.];
    let mut runtime = Runtime::default();
    runtime.set_assets(assets).unwrap();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 1).unwrap();
    assert!(runtime.status().game["orientation"].is_null());
}

#[test]
fn character_query_sync_does_not_cancel_other_kinematic_targets() {
    let mut scene = physics_scene();
    scene.entities.get_mut(&Uuid::from_u128(1)).unwrap().motion = Some(torutgen_core::Motion {
        angular_velocity_degrees: [0., 60., 0.],
        ..Default::default()
    });
    let rig = Uuid::from_u128(50);
    scene.entities.insert(
        rig,
        entity(
            50,
            "moving rig",
            [0., 2., 0.],
            Components {
                rigid_body: Some(RigidBody {
                    mode: BodyMode::Kinematic,
                    ..Default::default()
                }),
                motion: Some(torutgen_core::Motion {
                    linear_velocity: [1., 0., 0.],
                    ..Default::default()
                }),
                ..Default::default()
            },
        ),
    );
    let mut sensor = entity(
        51,
        "sensor",
        [0.; 3],
        Components {
            collider: Some(Collider {
                sensor: true,
                half_extents: [0.2; 3],
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    sensor.parent = Some(rig);
    scene.entities.insert(sensor.id, sensor);
    let mut runtime = Runtime::default();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 60).unwrap();
    assert!((runtime.scene().unwrap().world_matrix(rig).unwrap().w_axis.x - 1.).abs() < 0.001);
    assert!(
        (runtime
            .scene()
            .unwrap()
            .world_matrix(Uuid::from_u128(51))
            .unwrap()
            .w_axis
            .x
            - 1.)
            .abs()
            < 0.001
    );
    assert!(runtime.physics.grounded(Uuid::from_u128(2)));
}

#[test]
fn excessive_compound_contacts_fail_before_script_or_world_commit() {
    let (mut scene, assets) = scripted("fn tick(ctx){#{actions:[]}}");
    let owner = torutgen_core::STARTER_CUBE;
    scene.entities.get_mut(&owner).unwrap().rigid_body = Some(RigidBody {
        mode: BodyMode::Kinematic,
        ..Default::default()
    });
    for id in 1000..2025 {
        let mut sensor = entity(
            id,
            "sensor",
            [0.; 3],
            Components {
                collider: Some(Collider {
                    sensor: true,
                    half_extents: [0.1; 3],
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        sensor.parent = Some(owner);
        scene.entities.insert(sensor.id, sensor);
    }
    scene.entities.insert(
        Uuid::from_u128(50),
        entity(
            50,
            "overlap target",
            [0.; 3],
            Components {
                collider: Some(Collider::default()),
                ..Default::default()
            },
        ),
    );
    let mut runtime = Runtime::default();
    runtime.set_assets(assets).unwrap();
    let session = runtime.start(&scene).unwrap();
    runtime.pause(session).unwrap();
    runtime.step(session, 1).unwrap();
    let before = runtime.scene().unwrap().clone();
    let game = runtime.status().game;
    assert!(
        runtime
            .step(session, 1)
            .unwrap_err()
            .to_string()
            .contains("1024 contacts")
    );
    assert_eq!(runtime.scene().unwrap(), &before);
    assert_eq!(runtime.status().game, game);
    assert_eq!(runtime.status().tick, 1);
    assert_eq!(runtime.state(), State::Paused);
}
