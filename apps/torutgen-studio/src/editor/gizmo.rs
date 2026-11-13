//! Transform handles share one checked path for preview and a single undoable commit.
use super::*;
use anyhow::ensure;
use glam::{EulerRot, Quat};
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
    Move,
    Rotate,
    Scale,
}
pub(super) struct Drag {
    pub base: u64,
    pub mode: Mode,
    pub local: bool,
    pub axis_index: usize,
    pub axis: Vec3,
    pub pivot: Vec3,
    pub start_pointer: Pos2,
    pub direction: Vec2,
    pub pixels_per_unit: f32,
    pub length: f32,
    pub start_vector: Option<Vec3>,
    pub amount: f32,
}
pub(super) fn commands(
    scene: &Scene,
    selection: &BTreeSet<Uuid>,
    drag: &Drag,
) -> Result<Vec<Command>> {
    if drag.amount.abs() < 1e-6 {
        return Ok(Vec::new());
    }
    ensure!(
        drag.base == scene.revision,
        "REVISION_CONFLICT: scene changed during transform; drag again"
    );
    if drag.mode == Mode::Move {
        return Ok(translation_commands(
            scene,
            selection,
            drag.axis * drag.amount,
        ));
    }
    let factor = (1. + drag.amount).max(0.01);
    let roots = selection_roots(scene, selection);
    ensure!(
        roots.len() <= 1024,
        "TRANSFORM_LIMIT: select at most 1024 independent roots"
    );
    let mut result = Vec::new();
    for id in roots {
        let entity = &scene.entities[&id];
        let mut transform = entity.transform.clone();
        let unit = [Vec3::X, Vec3::Y, Vec3::Z][drag.axis_index];
        if drag.local {
            if drag.mode == Mode::Scale {
                transform.scale[drag.axis_index] *= factor;
            } else {
                let r = transform.rotation_degrees.map(f32::to_radians);
                let rotation = Quat::from_euler(EulerRot::XYZ, r[0], r[1], r[2])
                    * Quat::from_axis_angle(unit, drag.amount);
                let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
                transform.rotation_degrees = [x.to_degrees(), y.to_degrees(), z.to_degrees()];
            }
        } else {
            let operation = if drag.mode == Mode::Rotate {
                Mat4::from_quat(Quat::from_axis_angle(drag.axis, drag.amount))
            } else {
                let axis = drag.axis;
                let k = factor - 1.;
                Mat4::from_cols(
                    (Vec3::X + axis * axis.x * k).extend(0.),
                    (Vec3::Y + axis * axis.y * k).extend(0.),
                    (Vec3::Z + axis * axis.z * k).extend(0.),
                    Vec4::W,
                )
            };
            let world = Mat4::from_translation(drag.pivot)
                * operation
                * Mat4::from_translation(-drag.pivot)
                * scene.world_matrix(id)?;
            let local = if let Some(parent) = entity.parent {
                scene.world_matrix(parent)?.inverse() * world
            } else {
                world
            };
            let (scale, rotation, position) = local.to_scale_rotation_translation();
            let restored = Mat4::from_scale_rotation_translation(scale, rotation, position);
            let error = local
                .to_cols_array()
                .iter()
                .zip(restored.to_cols_array())
                .map(|(a, b)| (a - b).abs())
                .fold(0f32, f32::max);
            ensure!(
                error < 0.001 && scale.is_finite() && rotation.is_finite() && position.is_finite(),
                "TRANSFORM_SHEAR: this world operation requires shear under a rotated/nonuniform hierarchy. Use local axes or a uniform parent scale; source preserved."
            );
            let (x, y, z) = rotation.to_euler(EulerRot::XYZ);
            transform = Transform {
                position: position.to_array(),
                scale: scale.to_array(),
                rotation_degrees: [x.to_degrees(), y.to_degrees(), z.to_degrees()],
            };
        }
        result.push(Command::SetTransform { id, transform });
    }
    Ok(result)
}
impl Editor {
    pub(super) fn transform_toolbar(&mut self, ui: &mut egui::Ui) {
        egui::ComboBox::from_id_salt("transform-mode")
            .selected_text(match self.transform_mode {
                Mode::Move => "Taşı · W",
                Mode::Rotate => "Döndür · E",
                Mode::Scale => "Ölçek · R",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.transform_mode, Mode::Move, "Taşı · W");
                ui.selectable_value(&mut self.transform_mode, Mode::Rotate, "Döndür · E");
                ui.selectable_value(&mut self.transform_mode, Mode::Scale, "Ölçek · R");
            });
        ui.checkbox(&mut self.transform_local,"Yerel eksenler").on_hover_text("Yerel: her seçili kökün kendi eksenleri ve merkezi. Dünya: etkin nesnenin merkezi çevresinde ortak dönüşüm.");
        ui.checkbox(&mut self.transform_snap, "Snap")
            .on_hover_text("Taşıma: 0,5 birim · Dönüş: 15° · Ölçek: %10");
    }
    pub(super) fn gizmo_ui(
        &mut self,
        ui: &egui::Ui,
        view: &Scene,
        canonical: &Scene,
        actions: &mut Vec<Action>,
    ) {
        let Some(id) = self.primary else { return };
        let Ok(world) = view.world_matrix(id) else {
            return;
        };
        let origin = world.transform_point3(Vec3::ZERO);
        let Some(center) = project(view, self.viewport, origin) else {
            return;
        };
        let length = (view.camera.distance * 0.13).max(0.3);
        let (_, rotation, _) = world.to_scale_rotation_translation();
        for (index, (unit, color)) in [
            (Vec3::X, Color32::from_rgb(239, 104, 103)),
            (Vec3::Y, Color32::from_rgb(117, 209, 128)),
            (Vec3::Z, Color32::from_rgb(104, 157, 246)),
        ]
        .into_iter()
        .enumerate()
        {
            let axis = if self.transform_local {
                (rotation * unit).normalize()
            } else {
                unit
            };
            let Some(end) = project(view, self.viewport, origin + axis * length) else {
                continue;
            };
            let vector = end - center;
            let pointer = ui.input(|i| i.pointer.hover_pos());
            let mut hovered = false;
            if self.transform_mode == Mode::Rotate {
                let tangent = axis.any_orthonormal_vector();
                let bitangent = axis.cross(tangent);
                let mut previous = None;
                for step in 0..=64 {
                    let angle = step as f32 * std::f32::consts::TAU / 64.;
                    let point = project(
                        view,
                        self.viewport,
                        origin + length * (tangent * angle.cos() + bitangent * angle.sin()),
                    );
                    if let (Some(a), Some(b)) = (previous, point) {
                        ui.painter()
                            .line_segment([a, b], egui::Stroke::new(2., color));
                        if let Some(p) = pointer {
                            hovered |= distance_segment(p, a, b) < 8.;
                        }
                    }
                    previous = point;
                }
            } else {
                if vector.length() < 2. {
                    continue;
                }
                ui.painter()
                    .arrow(center, vector, egui::Stroke::new(2.5, color));
                hovered = pointer.is_some_and(|p| p.distance(end) < 12.);
                if self.transform_mode == Mode::Scale {
                    ui.painter().rect_filled(
                        Rect::from_center_size(end, Vec2::splat(if hovered { 12. } else { 9. })),
                        1.,
                        color,
                    );
                } else {
                    ui.painter()
                        .circle_filled(end, if hovered { 6. } else { 4. }, color);
                }
            }
            if hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if self.gizmo.is_none()
                && hovered
                && ui.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary))
                && let Some(pointer) = ui.input(|i| i.pointer.press_origin())
            {
                let start_vector = plane_vector(view, self.viewport, pointer, origin, axis);
                if self.transform_mode != Mode::Rotate || start_vector.is_some() {
                    self.gizmo = Some(Drag {
                        base: canonical.revision,
                        mode: self.transform_mode,
                        local: self.transform_local,
                        axis_index: index,
                        axis,
                        pivot: origin,
                        start_pointer: pointer,
                        direction: if vector.length_sq() > 0.001 {
                            vector.normalized()
                        } else {
                            Vec2::ZERO
                        },
                        pixels_per_unit: vector.length() / length,
                        length,
                        start_vector,
                        amount: 0.,
                    });
                    self.draft = None;
                }
            }
        }
        if let Some(drag) = &mut self.gizmo
            && let Some(pointer) = ui.input(|i| i.pointer.interact_pos())
        {
            let movement = (pointer - drag.start_pointer).dot(drag.direction)
                / drag.pixels_per_unit.max(0.001);
            drag.amount = match drag.mode {
                Mode::Move => movement,
                Mode::Scale => movement / drag.length,
                Mode::Rotate => {
                    if let (Some(start), Some(current)) = (
                        drag.start_vector,
                        plane_vector(view, self.viewport, pointer, drag.pivot, drag.axis),
                    ) {
                        drag.axis
                            .dot(start.cross(current))
                            .atan2(start.dot(current))
                    } else {
                        drag.amount
                    }
                }
            };
            if self.transform_snap {
                let step = match drag.mode {
                    Mode::Move => 0.5,
                    Mode::Rotate => 15f32.to_radians(),
                    Mode::Scale => 0.1,
                };
                drag.amount = (drag.amount / step).round() * step;
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.gizmo = None;
            return;
        }
        if ui.input(|i| i.pointer.button_released(egui::PointerButton::Primary))
            && let Some(drag) = self.gizmo.take()
        {
            match commands(canonical, &self.selection, &drag) {
                Ok(commands) if !commands.is_empty() => actions.push(Action::Commands {
                    base: drag.base,
                    commands,
                }),
                Err(error) => self.transition_error = Some(format!("{error:#}")),
                _ => {}
            }
        }
    }
}
fn distance_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let segment = b - a;
    let t = ((p - a).dot(segment) / segment.length_sq().max(0.001)).clamp(0., 1.);
    p.distance(a + segment * t)
}
fn plane_vector(scene: &Scene, rect: Rect, p: Pos2, pivot: Vec3, normal: Vec3) -> Option<Vec3> {
    let ndc = Vec2::new(
        (p.x - rect.left()) / rect.width() * 2. - 1.,
        1. - (p.y - rect.top()) / rect.height() * 2.,
    );
    let inverse = view_projection(scene, rect.width() / rect.height()).inverse();
    let a = inverse * Vec4::new(ndc.x, ndc.y, 0., 1.);
    let b = inverse * Vec4::new(ndc.x, ndc.y, 0.99, 1.);
    let origin = a.truncate() / a.w;
    let direction = (b.truncate() / b.w - origin).normalize();
    let denominator = normal.dot(direction);
    if denominator.abs() < 0.0001 {
        return None;
    }
    let distance = normal.dot(pivot - origin) / denominator;
    if distance < 0. {
        return None;
    }
    (origin + direction * distance - pivot).try_normalize()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn drag(scene: &Scene, mode: Mode, local: bool, axis: usize, amount: f32) -> Drag {
        Drag {
            base: scene.revision,
            mode,
            local,
            axis_index: axis,
            axis: [Vec3::X, Vec3::Y, Vec3::Z][axis],
            pivot: Vec3::ZERO,
            start_pointer: Pos2::ZERO,
            direction: Vec2::X,
            pixels_per_unit: 1.,
            length: 1.,
            start_vector: None,
            amount,
        }
    }
    #[test]
    fn rotate_scale_and_nested_selection_commit_once_and_undo() {
        let mut engine = torutgen_core::Engine::new(Scene::default()).unwrap();
        let child = Uuid::new_v4();
        engine
            .apply(
                0,
                &[Command::SpawnEntity {
                    id: child,
                    name: "Child".into(),
                    kind: EntityKind::Cube,
                    parent: Some(torutgen_core::STARTER_CUBE),
                    transform: Transform {
                        position: [1., 0., 0.],
                        ..Default::default()
                    },
                    color: [1.; 3],
                }],
                false,
            )
            .unwrap();
        let selected = BTreeSet::from([torutgen_core::STARTER_CUBE, child]);
        let rotate = drag(
            engine.scene(),
            Mode::Rotate,
            false,
            1,
            std::f32::consts::FRAC_PI_2,
        );
        let batch = commands(engine.scene(), &selected, &rotate).unwrap();
        assert_eq!(batch.len(), 1);
        engine.apply(1, &batch, false).unwrap();
        let p = engine
            .scene()
            .world_matrix(child)
            .unwrap()
            .transform_point3(Vec3::ZERO);
        assert!((p - Vec3::new(0., 0., -1.)).length() < 0.001);
        let scale = drag(engine.scene(), Mode::Scale, true, 0, 1.);
        let batch = commands(engine.scene(), &selected, &scale).unwrap();
        engine.apply(2, &batch, false).unwrap();
        assert!(
            (Vec3::from_array(
                engine.scene().entities[&torutgen_core::STARTER_CUBE]
                    .transform
                    .scale
            ) - Vec3::new(2., 1., 1.))
            .length()
                < 0.001
        );
        assert_eq!(engine.scene().entities[&child].transform.scale, [1.; 3]);
        engine.undo(3).unwrap();
        assert!(
            (Vec3::from_array(
                engine.scene().entities[&torutgen_core::STARTER_CUBE]
                    .transform
                    .scale
            ) - Vec3::ONE)
                .length()
                < 0.001
        );
    }
    #[test]
    fn unsupported_world_shear_rejects_and_plane_hit_is_geometric() {
        let mut scene = Scene::default();
        scene
            .entities
            .get_mut(&torutgen_core::STARTER_CUBE)
            .unwrap()
            .transform
            .rotation_degrees[1] = 45.;
        let scale = drag(&scene, Mode::Scale, false, 0, 1.);
        assert!(
            commands(
                &scene,
                &BTreeSet::from([torutgen_core::STARTER_CUBE]),
                &scale
            )
            .unwrap_err()
            .to_string()
            .contains("TRANSFORM_SHEAR")
        );
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000., 700.));
        let point = Vec3::X;
        let p = project(&scene, rect, point).unwrap();
        let v = plane_vector(&scene, rect, p, Vec3::ZERO, Vec3::Y).unwrap();
        assert!((v - point).length() < 0.001);
    }
}
