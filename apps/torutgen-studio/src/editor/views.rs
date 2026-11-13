//! Scene/Game presentation is view state; simulation/source mutation stays in Core.
use super::*;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    #[default]
    Scene,
    Game,
}
struct Play {
    scope: String,
    project: Uuid,
    source_revision: u64,
    selection: BTreeSet<Uuid>,
    primary: Option<Uuid>,
    return_mode: Mode,
    camera: Camera,
}
#[derive(Default)]
pub(super) struct State {
    pub mode: Mode,
    pub running: bool,
    play: Option<Play>,
    pub rendered_camera: Option<Camera>,
}
impl State {
    pub fn sync(
        &mut self,
        state: torutgen_runtime::State,
        source: &Scene,
        scope: &str,
        selection: &mut BTreeSet<Uuid>,
        primary: &mut Option<Uuid>,
    ) -> bool {
        let active = state != torutgen_runtime::State::Stopped;
        self.running = state == torutgen_runtime::State::Playing;
        if self
            .play
            .as_ref()
            .is_some_and(|p| p.scope != scope || p.project != source.project_id)
        {
            self.play = None;
            self.mode = Mode::Scene;
        }
        if active && self.play.is_none() {
            self.play = Some(Play {
                scope: scope.into(),
                project: source.project_id,
                source_revision: source.revision,
                selection: selection.clone(),
                primary: *primary,
                return_mode: self.mode,
                camera: source.camera.clone(),
            });
            self.mode = Mode::Game;
            true
        } else if !active && let Some(play) = self.play.take() {
            *selection = play
                .selection
                .into_iter()
                .filter(|id| source.entities.contains_key(id))
                .collect();
            *primary = play
                .primary
                .filter(|id| selection.contains(id))
                .or_else(|| selection.iter().next().copied());
            self.mode = play.return_mode;
            true
        } else {
            false
        }
    }
    pub fn tabs(&mut self, ui: &mut egui::Ui) -> [egui::Response; 2] {
        [
            ui.selectable_value(&mut self.mode, Mode::Scene, "Sahne"),
            ui.selectable_value(&mut self.mode, Mode::Game, "Oyun"),
        ]
    }
    pub fn scene_camera(&self, orbit: Option<&Orbit>) -> Option<Camera> {
        self.play.as_ref().map(|play| {
            orbit
                .filter(|o| o.base == play.source_revision)
                .map(|o| o.camera.clone())
                .unwrap_or_else(|| play.camera.clone())
        })
    }
    pub fn navigate(
        &mut self,
        orbit: &mut Option<Orbit>,
        scene: &Scene,
        input: navigation::Input,
    ) -> Result<Option<Camera>> {
        if self.mode != Mode::Scene {
            *orbit = None;
            return Ok(None);
        }
        if let Some(play) = &mut self.play {
            if let Some(camera) =
                navigation::update_camera(orbit, play.source_revision, &play.camera, input)?
            {
                play.camera = camera;
            }
            Ok(None)
        } else {
            navigation::update(orbit, scene, input)
        }
    }
    pub fn focus(&mut self, scene: &Scene, selection: &BTreeSet<Uuid>) -> Result<Camera> {
        anyhow::ensure!(
            self.mode == Mode::Scene,
            "VIEWPORT_MODE: open the Scene view before focusing a runtime entity"
        );
        let play = self.play.as_mut().context("RUNTIME_STOPPED")?;
        let ids: BTreeSet<_> = selection
            .iter()
            .flat_map(|id| scene.descendants(*id))
            .collect();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for id in ids {
            if let Ok((low, high)) = scene.world_bounds(id) {
                min = min.min(low);
                max = max.max(high);
            }
        }
        anyhow::ensure!(
            min.is_finite() && max.is_finite(),
            "Select a live entity first"
        );
        let mut camera = play.camera.clone();
        camera.target = ((min + max) * 0.5).to_array();
        camera.distance =
            ((max - min).length() * 0.5 / (camera.fov_degrees.to_radians() * 0.5).sin() * 1.25)
                .clamp(0.2, 100000.);
        play.camera = camera.clone();
        Ok(camera)
    }
    pub fn input_gate(&self, focused: bool, unobscured: bool) -> bool {
        self.running && self.mode == Mode::Game && focused && unobscured
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"mode":self.mode,"playing":self.play.is_some(),"running":self.running,"rendered_camera":self.rendered_camera,"scene_camera":self.play.as_ref().map(|p|&p.camera),"restores_selection_on_stop":self.play.is_some()})
    }
}
impl Editor {
    pub(crate) fn view_mode(&self) -> Mode {
        self.views.mode
    }
    pub fn scene_view_camera(&self) -> Option<Camera> {
        self.views.scene_camera(self.orbit.as_ref())
    }
    pub(crate) fn set_view_mode(&mut self, mode: Mode) {
        if self.views.mode != mode {
            self.views.mode = mode;
            self.orbit = None;
            self.gizmo = None;
        }
        self.game_focus = false;
    }
    pub fn sync_runtime(
        &mut self,
        state: torutgen_runtime::State,
        source: &Scene,
        path: &Path,
    ) -> bool {
        let changed = self.views.sync(
            state,
            source,
            &documents::scope(path),
            &mut self.selection,
            &mut self.primary,
        );
        if changed {
            if state != torutgen_runtime::State::Stopped {
                self.play_sidebar = Some(self.compact_sidebar);
                self.compact_sidebar = 2;
            } else if let Some(sidebar) = self.play_sidebar.take() {
                self.compact_sidebar = sidebar;
            }
            self.game_focus = false;
            self.reset_draft();
            self.hierarchy.reveal = true;
        }
        self.in_runtime = state != torutgen_runtime::State::Stopped;
        if !self.views.running {
            self.game_focus = false;
        }
        changed
    }
    pub fn focus_runtime_scene(&mut self, scene: &Scene) -> Result<Camera> {
        let camera = self.views.focus(scene, &self.selection)?;
        self.orbit = None;
        self.game_focus = false;
        Ok(camera)
    }
}

/// The image is the only surface that can acquire game input. All other exits release it.
pub(super) fn update_focus(
    focus: &mut bool,
    response: &egui::Response,
    ui: &egui::Ui,
    eligible: bool,
) {
    if !eligible {
        *focus = false;
        return;
    }
    if response.clicked() {
        *focus = true;
    }
    if ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !response.rect.contains(p))
    }) {
        *focus = false;
    }
    if *focus && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        *focus = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn raw(events: Vec<egui::Event>, time: f64) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600., 400.))),
            time: Some(time),
            events,
            ..Default::default()
        }
    }
    fn button(pos: Pos2, pressed: bool, button: egui::PointerButton) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        }
    }
    #[test]
    fn real_tab_click_changes_view_and_game_rejects_scene_navigation() {
        let source = Scene::default();
        let original = source.clone();
        let ctx = egui::Context::default();
        let mut state = State::default();
        let mut rects = [Rect::NOTHING; 2];
        let mut time = 0.;
        let mut frame = |events| {
            time += 1. / 60.;
            let _ = ctx.run_ui(raw(events, time), |ui| {
                ui.horizontal(|ui| {
                    rects = state.tabs(ui).map(|r| r.rect);
                });
            });
            (state.mode, rects)
        };
        frame(vec![]);
        let (_, rects) = frame(vec![]);
        let pos = rects[1].center();
        frame(vec![
            egui::Event::PointerMoved(pos),
            button(pos, true, egui::PointerButton::Primary),
        ]);
        assert_eq!(
            frame(vec![button(pos, false, egui::PointerButton::Primary)]).0,
            Mode::Game
        );
        let mut orbit = None;
        assert!(
            state
                .navigate(
                    &mut orbit,
                    &source,
                    navigation::Input {
                        hovered: true,
                        wheel: 120.,
                        start: true,
                        ..Default::default()
                    }
                )
                .unwrap()
                .is_none()
        );
        assert!(orbit.is_none());
        assert_eq!(source, original);
    }
    #[test]
    fn live_world_revisions_do_not_cancel_real_scene_orbit_or_change_replay() {
        let source = Scene::default();
        let mut runtime = torutgen_runtime::Runtime::default();
        let session = runtime.start(&source).unwrap();
        runtime.pause(session).unwrap();
        let mut state = State::default();
        state.sync(
            torutgen_runtime::State::Paused,
            &source,
            "A",
            &mut BTreeSet::new(),
            &mut None,
        );
        state.mode = Mode::Scene;
        let ctx = egui::Context::default();
        let mut time = 0.;
        let mut orbit = None;
        let mut frame = |events| {
            runtime.step(session, 1).unwrap();
            let before = runtime.state_hash().unwrap();
            time += 1. / 60.;
            let _ = ctx.run_ui(raw(events, time), |ui| {
                let (_, r) = ui.allocate_exact_size(Vec2::new(500., 300.), Sense::click_and_drag());
                assert!(
                    state
                        .navigate(
                            &mut orbit,
                            runtime.scene().unwrap(),
                            navigation::Input::from_response(&r, ui)
                        )
                        .unwrap()
                        .is_none()
                );
            });
            assert_eq!(runtime.state_hash().unwrap(), before);
        };
        frame(vec![]);
        frame(vec![]);
        let a = Pos2::new(60., 60.);
        let b = Pos2::new(130., 100.);
        frame(vec![
            egui::Event::PointerMoved(a),
            button(a, true, egui::PointerButton::Secondary),
        ]);
        frame(vec![egui::Event::PointerMoved(b)]);
        frame(vec![egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            delta: Vec2::new(0., 120.),
            modifiers: Default::default(),
        }]);
        frame(vec![button(b, false, egui::PointerButton::Secondary)]);
        let camera = state.scene_camera(orbit.as_ref()).unwrap();
        assert_ne!(camera.yaw_degrees, source.camera.yaw_degrees);
        assert!(camera.distance < source.camera.distance);
        assert!(orbit.is_none());
        let replay = runtime.replay_record().unwrap();
        assert!(
            torutgen_runtime::Runtime::verify_replay(&source, Default::default(), &replay).is_ok()
        );
        assert_eq!(source.camera, Scene::default().camera);
    }
    #[test]
    fn stop_restores_primary_and_despawned_selection_but_not_to_another_document() {
        let mut source = Scene::default();
        let first = *source.entities.keys().next().unwrap();
        let second = Uuid::new_v4();
        let mut entity = source.entities[&first].clone();
        entity.id = second;
        source.entities.insert(second, entity);
        let mut selection = BTreeSet::from([first, second]);
        let mut primary = Some(second);
        let mut state = State::default();
        assert!(state.sync(
            torutgen_runtime::State::Playing,
            &source,
            "A",
            &mut selection,
            &mut primary
        ));
        assert_eq!(state.mode, Mode::Game);
        selection.remove(&second);
        primary = Some(first);
        state.mode = Mode::Scene;
        state.focus(&source, &selection).unwrap();
        assert!(state.sync(
            torutgen_runtime::State::Stopped,
            &source,
            "A",
            &mut selection,
            &mut primary
        ));
        assert_eq!(selection, BTreeSet::from([first, second]));
        assert_eq!(primary, Some(second));
        assert_eq!(state.mode, Mode::Scene);
        assert!(state.scene_camera(None).is_none());
        state.sync(
            torutgen_runtime::State::Playing,
            &source,
            "A",
            &mut selection,
            &mut primary,
        );
        selection.clear();
        primary = None;
        state.sync(
            torutgen_runtime::State::Stopped,
            &source,
            "B",
            &mut selection,
            &mut primary,
        );
        assert!(selection.is_empty());
        assert!(primary.is_none());
    }
    #[test]
    fn real_game_click_escape_outside_and_pause_require_explicit_reacquisition() {
        let ctx = egui::Context::default();
        let mut focus = false;
        let mut time = 0.;
        let mut frame = |events, eligible| {
            time += 1. / 60.;
            let _ = ctx.run_ui(raw(events, time), |ui| {
                let (_, r) = ui.allocate_exact_size(Vec2::new(400., 240.), Sense::click());
                update_focus(&mut focus, &r, ui, eligible);
            });
            focus
        };
        assert!(!frame(vec![], true));
        frame(vec![], true);
        let pos = Pos2::new(60., 60.);
        frame(
            vec![
                egui::Event::PointerMoved(pos),
                button(pos, true, egui::PointerButton::Primary),
            ],
            true,
        );
        assert!(frame(
            vec![button(pos, false, egui::PointerButton::Primary)],
            true
        ));
        assert!(!frame(
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default()
            }],
            true
        ));
        assert!(!frame(vec![], true));
        frame(vec![button(pos, true, egui::PointerButton::Primary)], true);
        assert!(frame(
            vec![button(pos, false, egui::PointerButton::Primary)],
            true
        ));
        assert!(!frame(vec![], false));
        assert!(!frame(vec![], true));
        frame(vec![button(pos, true, egui::PointerButton::Primary)], true);
        assert!(frame(
            vec![button(pos, false, egui::PointerButton::Primary)],
            true
        ));
        let outside = Pos2::new(520., 300.);
        assert!(!frame(
            vec![
                egui::Event::PointerMoved(outside),
                button(outside, true, egui::PointerButton::Primary)
            ],
            true
        ));
        let source = Scene::default();
        let mut state = State::default();
        state.sync(
            torutgen_runtime::State::Playing,
            &source,
            "A",
            &mut BTreeSet::new(),
            &mut None,
        );
        assert!(state.input_gate(true, true));
        assert!(!state.input_gate(true, false));
        state.mode = Mode::Scene;
        assert!(!state.input_gate(true, true));
        state.mode = Mode::Game;
        state.sync(
            torutgen_runtime::State::Paused,
            &source,
            "A",
            &mut BTreeSet::new(),
            &mut None,
        );
        assert!(!state.input_gate(true, true));
    }
}
