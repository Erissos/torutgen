//! Fixed-step isolated simulation. No window, GPU, Studio or transport dependencies.
#[cfg(test)]
mod game_tests;
mod input;
mod physics;
mod replay;
mod scripts;
use anyhow::{Context, Result, ensure};
pub use input::{Axis, Binding, InputBuffer, InputKey, InputMap, InputState};
pub use physics::{Contact, PhysicsStats};
pub use replay::{InputFrame, Replay};
pub use scripts::{ScriptDiagnostic, validate_script};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use torutgen_assets::AssetLibrary;
use torutgen_core::Scene;
use uuid::Uuid;

pub const TICK_HZ: u32 = 60;
pub const FIXED_SECONDS: f64 = 1.0 / TICK_HZ as f64;
const MAX_CATCH_UP: u32 = 8;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Stopped,
    Playing,
    Paused,
}
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub state: State,
    pub session_id: Option<Uuid>,
    pub source_project_id: Option<Uuid>,
    pub source_revision: Option<u64>,
    pub tick: u64,
    pub simulated_seconds: f64,
    pub fixed_hz: u32,
    pub dropped_seconds: f64,
    pub input: InputState,
    pub input_map: InputMap,
    pub last_error: Option<String>,
    pub game: Map<String, Value>,
    pub script_entities: usize,
    pub contacts: usize,
    pub physics: PhysicsStats,
    pub tick_cpu_ms: f64,
}
#[derive(Default)]
pub struct Runtime {
    recording: Vec<InputFrame>,
    source: Option<Arc<Scene>>,
    assets: Arc<AssetLibrary>,
    physics: physics::Physics,
    scripts: scripts::Scripts,
    behavior_ids: Vec<Uuid>,
    states: BTreeMap<Uuid, Map<String, Value>>,
    game: Map<String, Value>,
    events: Vec<Value>,
    sounds: Vec<Uuid>,
    tick_cpu_ms: f64,
    restart_held: bool,
    state: State,
    world: Option<Scene>,
    session: Option<Uuid>,
    source_revision: Option<u64>,
    tick: u64,
    accumulated_ticks: f64,
    dropped_seconds: f64,
    input: InputState,
    keyboard: InputState,
    input_map: InputMap,
    last_error: Option<String>,
}
impl Runtime {
    pub fn state(&self) -> State {
        self.state
    }
    pub fn active(&self) -> bool {
        self.state != State::Stopped
    }
    pub fn scene(&self) -> Result<&Scene> {
        self.world.as_ref().context("RUNTIME_STOPPED")
    }
    pub fn view(&self) -> Result<Scene> {
        self.scene()?.game_view()
    }
    pub fn status(&self) -> Status {
        Status {
            state: self.state,
            session_id: self.session,
            source_project_id: self.world.as_ref().map(|s| s.project_id),
            source_revision: self.source_revision,
            tick: self.tick,
            simulated_seconds: self.tick as f64 * FIXED_SECONDS,
            fixed_hz: TICK_HZ,
            dropped_seconds: self.dropped_seconds,
            input: self.input.combined(self.keyboard),
            input_map: self.input_map.clone(),
            last_error: self.last_error.clone(),
            game: self.game.clone(),
            script_entities: self
                .behavior_ids
                .iter()
                .filter(|id| {
                    self.world
                        .as_ref()
                        .is_some_and(|scene| scene.entities.contains_key(id))
                })
                .count(),
            contacts: self.physics.events.len(),
            physics: self.physics.stats(),
            tick_cpu_ms: self.tick_cpu_ms,
        }
    }
    pub fn set_assets(&mut self, assets: Arc<AssetLibrary>) -> Result<()> {
        ensure!(!self.active(), "PLAY_MODE_ACTIVE");
        self.assets = assets;
        Ok(())
    }
    pub fn take_sounds(&mut self) -> Vec<Uuid> {
        std::mem::take(&mut self.sounds)
    }
    pub fn restart(&mut self, session: Uuid) -> Result<Uuid> {
        self.check_session(session)?;
        let source = self.source.clone().context("RUNTIME_STOPPED")?;
        let assets = self.assets.clone();
        let bindings = self.input_map.clone();
        let mut fresh = Self {
            assets,
            input_map: bindings,
            ..Default::default()
        };
        let id = fresh.start(&source)?;
        *self = fresh;
        Ok(id)
    }
    pub fn start(&mut self, source: &Scene) -> Result<Uuid> {
        ensure!(!self.active(), "RUNTIME_ALREADY_ACTIVE");
        source.validate()?;
        let session = Uuid::new_v4();
        let bindings = self.input_map.clone();
        let physics = physics::Physics::new(source, &self.assets)?;
        let scripts = scripts::Scripts::new(&self.assets)?;
        let behavior_ids: Vec<_> = source
            .entities
            .values()
            .filter(|e| e.behavior.as_ref().is_some_and(|b| b.enabled))
            .map(|e| e.id)
            .collect();
        ensure!(
            behavior_ids.len() <= 256,
            "SCRIPT_LIMIT: at most 256 active behaviors"
        );
        let game = json!({"phase":"playing","score":0,"health":100,"time":0.0,"hud":""})
            .as_object()
            .unwrap()
            .clone();
        *self = Self {
            source: Some(Arc::new(source.clone())),
            assets: self.assets.clone(),
            physics,
            scripts,
            behavior_ids,
            game,
            state: State::Playing,
            world: Some(source.clone()),
            session: Some(session),
            source_revision: Some(source.revision),
            input_map: bindings,
            ..Default::default()
        };
        Ok(session)
    }
    pub fn check_session(&self, session: Uuid) -> Result<()> {
        ensure!(
            self.active() && self.session == Some(session),
            "RUNTIME_SESSION_CONFLICT: inspect runtime_status"
        );
        Ok(())
    }
    pub fn pause(&mut self, session: Uuid) -> Result<()> {
        self.check_session(session)?;
        ensure!(
            self.state == State::Playing,
            "INVALID_RUNTIME_STATE: pause requires playing"
        );
        self.state = State::Paused;
        self.clear_input();
        self.accumulated_ticks = 0.;
        Ok(())
    }
    pub fn resume(&mut self, session: Uuid) -> Result<()> {
        self.check_session(session)?;
        ensure!(
            self.state == State::Paused,
            "INVALID_RUNTIME_STATE: resume requires paused"
        );
        ensure!(
            self.physics.can_resume(),
            "RUNTIME_RESTART_REQUIRED: physics did not commit a valid tick; restart or stop before running again"
        );
        self.clear_input();
        self.accumulated_ticks = 0.;
        self.last_error = None;
        self.state = State::Playing;
        Ok(())
    }
    pub fn stop(&mut self, session: Uuid) -> Result<()> {
        self.check_session(session)?;
        let bindings = self.input_map.clone();
        *self = Self {
            assets: self.assets.clone(),
            input_map: bindings,
            ..Default::default()
        };
        Ok(())
    }
    pub fn set_input(&mut self, session: Uuid, input: InputState) -> Result<()> {
        self.check_session(session)?;
        input.validate()?;
        self.input = input;
        Ok(())
    }
    pub fn set_keyboard(&mut self, input: InputState) {
        self.keyboard = if self.active() {
            input.clamped()
        } else {
            InputState::default()
        };
    }
    pub fn input_map(&self) -> &InputMap {
        &self.input_map
    }
    pub fn set_input_map(&mut self, map: InputMap) -> Result<()> {
        map.validate()?;
        self.input_map = map;
        self.clear_input();
        Ok(())
    }
    pub fn clear_input(&mut self) {
        self.input = InputState::default();
        self.keyboard = InputState::default();
    }
    pub fn step(&mut self, session: Uuid, count: u32) -> Result<()> {
        self.check_session(session)?;
        ensure!(
            self.state == State::Paused,
            "INVALID_RUNTIME_STATE: step requires paused"
        );
        ensure!(
            (1..=600).contains(&count),
            "RESOURCE_LIMIT: step requires 1..600 ticks"
        );
        for _ in 0..count {
            self.run_tick()?;
        }
        Ok(())
    }
    pub fn advance(&mut self, seconds: f64) -> Result<u32> {
        ensure!(
            seconds.is_finite() && seconds >= 0.,
            "INVALID_TIME: expected finite nonnegative seconds"
        );
        if self.state != State::Playing {
            return Ok(0);
        }
        let accepted = seconds.min(0.25);
        self.dropped_seconds += seconds - accepted;
        self.accumulated_ticks += accepted * TICK_HZ as f64;
        let available = (self.accumulated_ticks + 1e-9).floor() as u32;
        let run = available.min(MAX_CATCH_UP);
        self.accumulated_ticks = (self.accumulated_ticks - available as f64).max(0.);
        self.dropped_seconds += (available - run) as f64 * FIXED_SECONDS;
        for _ in 0..run {
            self.run_tick()?;
        }
        Ok(run)
    }
    fn run_tick(&mut self) -> Result<()> {
        let started = std::time::Instant::now();
        let result = self.tick_once();
        self.tick_cpu_ms = started.elapsed().as_secs_f64() * 1000.;
        if let Err(error) = &result {
            self.state = State::Paused;
            self.clear_input();
            self.accumulated_ticks = 0.;
            self.last_error = Some(format!("{error:#}"));
        }
        result
    }
    fn tick_once(&mut self) -> Result<()> {
        use scripts::Action;
        let input = self.input.combined(self.keyboard);
        if input.restart && !self.restart_held {
            let state = self.state;
            let session = self.session.unwrap();
            self.restart(session)?;
            self.state = state;
            self.restart_held = true;
            return Ok(());
        }
        self.restart_held = input.restart;
        if self.game.get("phase").and_then(Value::as_str) != Some("playing") {
            return Ok(());
        }
        let current = self.world.as_ref().context("RUNTIME_STOPPED")?;
        let record_input = self.recording.last().is_none_or(|f| f.input != input);
        ensure!(
            !record_input || self.recording.len() < 10000,
            "REPLAY_LIMIT: input changes"
        );
        let next_tick = self
            .tick
            .checked_add(1)
            .context("RESOURCE_LIMIT: tick exhausted")?;
        let next_revision = current
            .revision
            .checked_add(1)
            .context("RESOURCE_LIMIT: revision exhausted")?;
        let mut planned = BTreeMap::new();
        let mut velocities = BTreeMap::new();
        let mut colors = BTreeMap::new();
        let mut visibility = BTreeMap::new();
        let mut removed = BTreeSet::new();
        let mut states = BTreeMap::new();
        let mut game = self.game.clone();
        let mut events = Vec::new();
        let mut sounds = Vec::new();
        game.insert("time".into(), json!(next_tick as f64 * FIXED_SECONDS));
        for e in current.entities.values() {
            if let Some(motion) = &e.motion {
                let mut t = e.transform.clone();
                for (axis, value) in [input.move_x, input.move_y, input.move_z]
                    .into_iter()
                    .enumerate()
                {
                    t.position[axis] += (motion.linear_velocity[axis] + value * motion.input_speed)
                        * FIXED_SECONDS as f32;
                    t.rotation_degrees[axis] = (t.rotation_degrees[axis]
                        + motion.angular_velocity_degrees[axis] * FIXED_SECONDS as f32)
                        .rem_euclid(360.);
                }
                if t != e.transform {
                    planned.insert(e.id, t);
                }
            }
        }
        let actor_entities = if self.behavior_ids.is_empty() {
            Vec::new()
        } else {
            current
                .entities
                .values()
                .filter(|e| e.user_data.as_ref().is_some_and(|d| !d.tags.is_empty()))
                .take(257)
                .collect::<Vec<_>>()
        };
        ensure!(
            actor_entities.len() <= 256,
            "SCRIPT_LIMIT: at most 256 tagged actors in context"
        );
        let no_locals = BTreeMap::new();
        let mut source_worlds =
            physics::hierarchy::Worlds::new(current, &no_locals, BTreeMap::new());
        let mut world_poses = BTreeMap::new();
        for id in self
            .behavior_ids
            .iter()
            .chain(actor_entities.iter().map(|e| &e.id))
            .filter(|id| current.entities.contains_key(id))
        {
            if world_poses.contains_key(id) {
                continue;
            }
            let matrix = source_worlds.get(*id)?;
            let (scale, rotation, position) = matrix.to_scale_rotation_translation();
            ensure!(
                position.is_finite(),
                "RUNTIME_WORLD_BOUNDS: world context position must be finite"
            );
            let (x, y, z) = rotation.to_euler(glam::EulerRot::XYZ);
            let rotation = matrix
                .abs_diff_eq(
                    glam::Mat4::from_scale_rotation_translation(scale, rotation, position),
                    0.001,
                )
                .then_some([x.to_degrees(), y.to_degrees(), z.to_degrees()]);
            world_poses.insert(*id, (position.to_array(), rotation));
        }
        let actors=actor_entities.iter().map(|e|json!({"id":e.id,"name":e.name,"position":e.transform.position,"world_position":world_poses[&e.id].0,"tags":e.user_data.as_ref().unwrap().tags,"data":e.user_data.as_ref().unwrap().values})).collect::<Vec<_>>();
        let mut total_actions = 0;
        for id in &self.behavior_ids {
            let Some(e) = current.entities.get(id) else {
                continue;
            };
            let b = e.behavior.as_ref().unwrap();
            let owned_contacts = self
                .physics
                .events
                .iter()
                .filter(|c| c.entity == *id || c.body == *id)
                .take(1025)
                .collect::<Vec<_>>();
            ensure!(
                owned_contacts.len() <= 1024,
                "SCRIPT_LIMIT: at most 1024 contacts per behavior"
            );
            let contacts=owned_contacts.into_iter().map(|c|{let other=current.entities.get(&c.other);let other_body=current.entities.get(&c.other_body);json!({"collider":c.entity,"body":c.body,"other_body":c.other_body,"other_body_name":other_body.map(|e|e.name.as_str()).unwrap_or(""),"other_body_tags":other_body.and_then(|e|e.user_data.as_ref()).map(|d|d.tags.clone()).unwrap_or_default(),"other":c.other,"entered":c.entered,"exited":c.exited,"sensor":c.sensor,"name":other.map(|e|e.name.as_str()).unwrap_or(""),"tags":other.and_then(|e|e.user_data.as_ref()).map(|d|d.tags.clone()).unwrap_or_default()})}).collect::<Vec<_>>();
            let context = json!({"id":id,"tick":self.tick,"dt":FIXED_SECONDS,"input":input,"position":e.transform.position,"rotation":e.transform.rotation_degrees,"world_position":world_poses[id].0,"world_rotation":world_poses[id].1,"grounded":self.physics.grounded(*id),"params":b.parameters,"data":e.user_data.as_ref().map(|d|d.values.clone()).unwrap_or_default(),"state":self.states.get(id).cloned().unwrap_or_default(),"game":game,"contacts":contacts,"events":self.events,"actors":actors});
            let output = self
                .scripts
                .tick(b.script, &context)
                .with_context(|| format!("BEHAVIOR entity={id} name={}", e.name))?;
            if let Some(state) = output.state {
                states.insert(*id, state);
            }
            total_actions += output.actions.len();
            ensure!(total_actions <= 4096, "SCRIPT_LIMIT: total actions");
            for action in output.actions {
                match action {
                    Action::Move { delta } => {
                        bounded(delta, 100.)?;
                        let t = planned.entry(*id).or_insert_with(|| e.transform.clone());
                        for (i, v) in delta.into_iter().enumerate() {
                            t.position[i] += v;
                        }
                    }
                    Action::Position { value } => {
                        bounded(value, 1e6)?;
                        planned
                            .entry(*id)
                            .or_insert_with(|| e.transform.clone())
                            .position = value;
                    }
                    Action::Rotate { degrees } => {
                        bounded(degrees, 10000.)?;
                        let t = planned.entry(*id).or_insert_with(|| e.transform.clone());
                        for (i, v) in degrees.into_iter().enumerate() {
                            t.rotation_degrees[i] = (t.rotation_degrees[i] + v).rem_euclid(360.);
                        }
                    }
                    Action::Velocity { value } => {
                        bounded(value, 1000.)?;
                        ensure!(
                            e.rigid_body
                                .as_ref()
                                .is_some_and(|b| b.mode == torutgen_core::BodyMode::Dynamic),
                            "SCRIPT_ACTION: velocity requires dynamic body"
                        );
                        velocities.insert(*id, value);
                    }
                    Action::Despawn { id: target } => {
                        let target = target.unwrap_or(*id);
                        ensure!(
                            current.entities.contains_key(&target),
                            "SCRIPT_ACTION: despawn target missing"
                        );
                        removed.insert(target);
                    }
                    Action::Game { values } => {
                        for (k, v) in values {
                            ensure!(k != "time", "SCRIPT_ACTION: time is read-only");
                            game.insert(k, v);
                        }
                    }
                    Action::Emit { topic, data } => {
                        ensure!(
                            !topic.is_empty() && topic.len() <= 64,
                            "SCRIPT_ACTION: topic"
                        );
                        ensure!(events.len() < 128, "SCRIPT_LIMIT: events");
                        events.push(json!({"entity":id,"topic":topic,"data":data}));
                    }
                    Action::Sound { asset } => {
                        ensure!(
                            self.assets.audio.contains_key(&asset),
                            "SCRIPT_ACTION: audio asset missing"
                        );
                        ensure!(sounds.len() < 16, "SCRIPT_LIMIT: sounds");
                        sounds.push(asset);
                    }
                    Action::Color { value } => {
                        ensure!(
                            value
                                .iter()
                                .all(|v| v.is_finite() && (0.0..=1.).contains(v))
                                && e.mesh_renderer.is_some(),
                            "SCRIPT_ACTION: invalid mesh/color"
                        );
                        colors.insert(*id, value);
                    }
                    Action::Visible { value } => {
                        visibility.insert(*id, value);
                    }
                }
            }
        }
        torutgen_core::validate_data(&Value::Object(game.clone()))?;
        ensure!(
            matches!(
                game.get("phase").and_then(Value::as_str),
                Some("playing" | "won" | "lost")
            ),
            "SCRIPT_GAME: phase must be playing/won/lost"
        );
        ensure!(
            game.get("hud")
                .is_some_and(|v| v.as_str().is_some_and(|s| s.len() <= 2048)),
            "SCRIPT_GAME: hud string max 2048"
        );
        for t in planned.values() {
            bounded(t.position, 1e6)?;
            bounded(t.rotation_degrees, 1e6)?;
        }
        let updates = self.physics.step(current, &planned, &velocities, input)?;
        for (id, t) in updates {
            planned.insert(id, t);
        }
        // Cascading runtime deletion follows the same hierarchy rule as source commands.
        if !removed.is_empty() {
            loop {
                let extra: Vec<_> = current
                    .entities
                    .values()
                    .filter(|e| {
                        e.parent.is_some_and(|p| removed.contains(&p)) && !removed.contains(&e.id)
                    })
                    .map(|e| e.id)
                    .collect();
                if extra.is_empty() {
                    break;
                }
                removed.extend(extra);
            }
        }
        let changed = !planned.is_empty()
            || !removed.is_empty()
            || !colors.is_empty()
            || !visibility.is_empty();
        let world = self.world.as_mut().unwrap();
        for (id, t) in planned {
            world.entities.get_mut(&id).unwrap().transform = t;
        }
        for (id, color) in colors {
            world
                .entities
                .get_mut(&id)
                .unwrap()
                .mesh_renderer
                .as_mut()
                .unwrap()
                .color = color;
        }
        for (id, visible) in visibility {
            world.entities.get_mut(&id).unwrap().visible = visible;
        }
        for id in removed {
            world.entities.remove(&id);
            self.physics.remove(id);
            self.states.remove(&id);
        }
        if changed {
            world.revision = next_revision;
        }
        self.states.extend(states);
        self.game = game;
        self.events = events;
        self.sounds.extend(sounds);
        self.sounds.truncate(64);
        self.tick = next_tick;
        if record_input {
            self.recording.push(InputFrame {
                tick: next_tick - 1,
                input,
            });
        }
        Ok(())
    }
}

fn bounded(v: [f32; 3], limit: f32) -> Result<()> {
    ensure!(
        v.iter().all(|v| v.is_finite() && v.abs() <= limit),
        "RUNTIME_BOUNDS: invalid vector"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    #[test]
    fn quick_input_pulse_survives_until_a_tick() {
        let mut b = InputBuffer::default();
        let map = InputMap::default();
        b.press(InputKey::D);
        b.release(&InputKey::D);
        assert_eq!(b.sample(&map).move_x, 1.);
        assert_eq!(b.sample(&map).move_x, 1.);
        b.consume_tick();
        assert_eq!(b.sample(&map).move_x, 0.);
        b.press(InputKey::D);
        b.consume_tick();
        assert_eq!(b.sample(&map).move_x, 1.);
        b.clear();
        assert_eq!(b.sample(&map), InputState::default());
    }
    use torutgen_core::{Command, Component, Engine, Motion, STARTER_CUBE};
    fn source() -> Scene {
        let mut engine = Engine::default();
        engine
            .apply(
                0,
                &[Command::SetComponent {
                    id: STARTER_CUBE,
                    component: Component::Motion(Motion {
                        linear_velocity: [1., 0., 0.],
                        angular_velocity_degrees: [0., 90., 0.],
                        input_speed: 2.,
                    }),
                }],
                false,
            )
            .unwrap();
        engine.scene().clone()
    }
    #[test]
    fn isolated_pause_step_and_stop() {
        let source = source();
        let original = source.clone();
        let mut r = Runtime::default();
        let id = r.start(&source).unwrap();
        r.advance(1. / 60.).unwrap();
        r.pause(id).unwrap();
        let paused = r.scene().unwrap().clone();
        r.advance(20.).unwrap();
        assert_eq!(r.scene().unwrap(), &paused);
        r.step(id, 59).unwrap();
        assert!(
            (r.scene().unwrap().entities[&STARTER_CUBE]
                .transform
                .position[0]
                - 1.)
                .abs()
                < 0.00001
        );
        assert_eq!(source, original);
        assert_eq!(r.status().tick, 60);
        r.stop(id).unwrap();
        assert!(!r.active());
        assert!(r.scene().is_err());
    }
    #[test]
    fn same_ticks_match_across_frame_rates() {
        let s = source();
        let (mut a, mut b) = (Runtime::default(), Runtime::default());
        a.start(&s).unwrap();
        b.start(&s).unwrap();
        for _ in 0..30 {
            a.advance(1. / 30.).unwrap();
        }
        for _ in 0..120 {
            b.advance(1. / 120.).unwrap();
        }
        assert_eq!(a.status().tick, 60);
        assert_eq!(a.scene().unwrap(), b.scene().unwrap());
    }
    #[test]
    fn session_and_state_guards_reject_stale_requests() {
        let mut r = Runtime::default();
        let s = source();
        let id = r.start(&s).unwrap();
        assert!(r.start(&s).is_err());
        assert!(r.step(id, 1).is_err());
        assert!(r.pause(Uuid::new_v4()).is_err());
        r.stop(id).unwrap();
        let new = r.start(&s).unwrap();
        assert_ne!(new, id);
        assert!(r.stop(id).is_err());
    }
    #[test]
    fn catch_up_is_bounded_and_reports_dropped_time() {
        let mut r = Runtime::default();
        r.start(&source()).unwrap();
        assert_eq!(r.advance(5.).unwrap(), 8);
        assert!(r.status().dropped_seconds > 4.8);
        assert!(r.advance(f64::NAN).is_err());
    }
    #[test]
    fn input_is_validated_combined_and_cleared() {
        let mut r = Runtime::default();
        let id = r.start(&source()).unwrap();
        assert!(
            r.set_input(
                id,
                InputState {
                    move_x: 2.,
                    ..Default::default()
                }
            )
            .is_err()
        );
        r.set_input(
            id,
            InputState {
                move_x: 1.,
                ..Default::default()
            },
        )
        .unwrap();
        r.advance(FIXED_SECONDS).unwrap();
        assert!(
            (r.scene().unwrap().entities[&STARTER_CUBE]
                .transform
                .position[0]
                - 0.05)
                .abs()
                < 1e-6
        );
        r.pause(id).unwrap();
        assert_eq!(r.status().input, InputState::default());
    }
    #[test]
    fn input_bindings_are_reassignable() {
        let mut m = InputMap::default();
        assert_eq!(m.evaluate(&BTreeSet::from([InputKey::W])).move_z, -1.);
        m.bindings = vec![Binding {
            key: InputKey::ArrowUp,
            axis: Axis::MoveZ,
            scale: -1.,
        }];
        m.validate().unwrap();
        assert_eq!(m.evaluate(&BTreeSet::from([InputKey::W])).move_z, 0.);
        assert_eq!(m.evaluate(&BTreeSet::from([InputKey::ArrowUp])).move_z, -1.);
        m.bindings.push(m.bindings[0].clone());
        assert!(m.validate().is_err());
    }
    #[test]
    fn invalid_tick_is_atomic_and_pauses() {
        let mut s = source();
        s.entities
            .get_mut(&STARTER_CUBE)
            .unwrap()
            .transform
            .position[0] = 1e6;
        s.entities
            .get_mut(&STARTER_CUBE)
            .unwrap()
            .motion
            .as_mut()
            .unwrap()
            .linear_velocity[0] = 100.;
        let mut r = Runtime::default();
        r.start(&s).unwrap();
        assert!(r.advance(0.25).is_err());
        assert_eq!(r.scene().unwrap(), &s);
        assert_eq!(r.status().tick, 0);
        assert_eq!(r.state(), State::Paused);
        assert!(r.status().last_error.is_some());
    }
}
