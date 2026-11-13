//! Orbit and wheel belong to one transaction. A wheel event cannot invalidate its own orbit.
use super::*;
#[derive(Default)]
pub(super) struct Input {
    pub start: bool,
    pub dragging: bool,
    pub finish: bool,
    pub hovered: bool,
    pub delta: Vec2,
    pub wheel: f32,
}
impl Input {
    pub fn from_response(response: &egui::Response, ui: &egui::Ui) -> Self {
        Self {
            start: response.drag_started_by(egui::PointerButton::Secondary),
            dragging: response.dragged_by(egui::PointerButton::Secondary),
            finish: response.drag_stopped_by(egui::PointerButton::Secondary),
            hovered: response.hovered(),
            delta: response.drag_motion(),
            wheel: ui.input(|i| i.smooth_scroll_delta.y),
        }
    }
}
pub(super) fn update(
    orbit: &mut Option<Orbit>,
    scene: &Scene,
    input: Input,
) -> Result<Option<Camera>> {
    update_camera(orbit, scene.revision, &scene.camera, input)
}
pub(super) fn update_camera(
    orbit: &mut Option<Orbit>,
    base: u64,
    camera: &Camera,
    input: Input,
) -> Result<Option<Camera>> {
    if orbit.as_ref().is_some_and(|o| o.base != base) {
        *orbit = None;
        anyhow::bail!(
            "NAVIGATION_CONFLICT: scene changed during camera navigation; gesture cancelled"
        );
    }
    if input.start {
        *orbit = Some(Orbit {
            base,
            camera: camera.clone(),
        });
    }
    if let Some(gesture) = orbit {
        if input.dragging {
            gesture.camera.yaw_degrees =
                (gesture.camera.yaw_degrees - input.delta.x * 0.3).rem_euclid(360.);
            gesture.camera.pitch_degrees =
                (gesture.camera.pitch_degrees + input.delta.y * 0.3).clamp(-85., 85.);
        }
        zoom(&mut gesture.camera, input.wheel);
        if input.finish {
            return Ok(orbit.take().map(|o| o.camera).filter(|c| c != camera));
        }
        return Ok(None);
    }
    if input.hovered && input.wheel.abs() > 0.01 {
        let mut camera = camera.clone();
        zoom(&mut camera, input.wheel);
        return Ok(Some(camera));
    }
    Ok(None)
}
fn zoom(camera: &mut Camera, wheel: f32) {
    if wheel.is_finite() {
        camera.distance =
            (camera.distance * (-wheel.clamp(-2000., 2000.) * 0.002).exp()).clamp(0.2, 1000.);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_secondary_pointer_and_wheel_events_commit_one_camera_transaction() {
        let scene = Scene::default();
        let ctx = egui::Context::default();
        let mut orbit = None;
        let mut time = 0.;
        let mut frame = |events| {
            time += 1. / 60.;
            let mut commit = None;
            let _ = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600., 400.))),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let (_, response) =
                        ui.allocate_exact_size(Vec2::new(500., 300.), Sense::click_and_drag());
                    commit =
                        update(&mut orbit, &scene, Input::from_response(&response, ui)).unwrap();
                },
            );
            commit
        };
        frame(vec![]);
        frame(vec![]);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        };
        let from = Pos2::new(80., 80.);
        let to = Pos2::new(130., 100.);
        assert!(frame(vec![egui::Event::PointerMoved(from), button(from, true)]).is_none());
        assert!(frame(vec![egui::Event::PointerMoved(to)]).is_none());
        assert!(
            frame(vec![egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                delta: Vec2::new(0., 120.),
                modifiers: Default::default()
            }])
            .is_none()
        );
        assert!(frame(vec![egui::Event::PointerMoved(to + Vec2::new(10., 5.))]).is_none());
        let camera = frame(vec![button(to, false)]).expect("RMB release commits camera");
        assert_ne!(camera.yaw_degrees, scene.camera.yaw_degrees);
        assert!(camera.distance < scene.camera.distance);
        assert!(camera.distance.is_finite());
        assert!(orbit.is_none());
        assert_eq!(scene.revision, 0);
    }
    #[test]
    fn wheel_during_orbit_keeps_rotation_and_commits_once() {
        let scene = Scene::default();
        let mut orbit = None;
        assert!(
            update(
                &mut orbit,
                &scene,
                Input {
                    start: true,
                    dragging: true,
                    delta: Vec2::new(20., 10.),
                    ..Default::default()
                }
            )
            .unwrap()
            .is_none()
        );
        assert!(
            update(
                &mut orbit,
                &scene,
                Input {
                    dragging: true,
                    delta: Vec2::new(10., -2.),
                    wheel: 120.,
                    ..Default::default()
                }
            )
            .unwrap()
            .is_none()
        );
        let camera = update(
            &mut orbit,
            &scene,
            Input {
                finish: true,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        assert!((camera.yaw_degrees - (scene.camera.yaw_degrees - 9.)).abs() < 0.001);
        assert!(camera.distance < scene.camera.distance);
        assert!(orbit.is_none());
    }
    #[test]
    fn external_edit_cancels_a_stale_camera_gesture() {
        let mut scene = Scene::default();
        let mut orbit = None;
        update(
            &mut orbit,
            &scene,
            Input {
                start: true,
                ..Default::default()
            },
        )
        .unwrap();
        scene.revision += 1;
        assert!(
            update(
                &mut orbit,
                &scene,
                Input {
                    wheel: 120.,
                    finish: true,
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(orbit.is_none());
    }
}
