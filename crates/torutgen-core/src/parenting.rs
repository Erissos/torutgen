//! Checked hierarchy edits shared by Studio drag/drop and external clients.
use super::*;
/// Collider without a Rigidbody shares the nearest ancestor Rigidbody; otherwise it is fixed.
pub fn physics_body_owner(scene: &Scene, id: Uuid) -> Result<Uuid> {
    let mut next = Some(id);
    let mut depth = 0;
    while let Some(ancestor) = next {
        depth += 1;
        ensure!(depth <= 128, "PHYSICS_HIERARCHY: depth/cycle");
        let entity = scene
            .entities
            .get(&ancestor)
            .ok_or_else(|| anyhow::anyhow!("PHYSICS_HIERARCHY: missing owner"))?;
        if entity.rigid_body.is_some() {
            return Ok(ancestor);
        }
        next = entity.parent;
    }
    Ok(id)
}
/// Validated SRT used by source preflight and the Rapier adapter.
pub fn physics_world_components(world: Mat4) -> Result<(Vec3, Quat, Vec3)> {
    let (scale, q, position) = world.to_scale_rotation_translation();
    ensure!(
        world.is_finite()
            && world.abs_diff_eq(
                Mat4::from_scale_rotation_translation(scale, q, position),
                0.001
            )
            && scale.min_element() > 0.,
        "PHYSICS_SCALE: shear/negative scale unsupported"
    );
    ensure!(
        position.is_finite() && position.abs().max_element() <= 1e6,
        "PHYSICS_BOUNDS: world position"
    );
    Ok((scale, q, position))
}
pub(crate) fn validate_collider_world(entity: &Entity, world: Mat4) -> Result<()> {
    let (scale, _, _) = physics_world_components(world)?;
    if let Some(collider) = &entity.collider {
        match collider.shape {
            ColliderShape::Sphere => ensure!(
                (scale.max_element() - scale.min_element()).abs() < 0.001,
                "PHYSICS_SCALE: sphere requires uniform world scale"
            ),
            ColliderShape::Capsule => ensure!(
                (scale.x - scale.z).abs() < 0.001,
                "PHYSICS_SCALE: capsule requires equal world X/Z scale"
            ),
            _ => (),
        }
    }
    Ok(())
}
/// Physics poses are world rigid transforms. A moving body's parent must not introduce shear.
pub fn validate_physics_parent(entity: &Entity, world: Mat4) -> Result<()> {
    if entity.character.is_none()
        && !entity
            .rigid_body
            .as_ref()
            .is_some_and(|b| b.mode != BodyMode::Fixed)
    {
        return Ok(());
    }
    let (scale, rotation, position) = world.to_scale_rotation_translation();
    let rebuilt = Mat4::from_scale_rotation_translation(scale, rotation, position);
    let tolerance = 0.0001 * scale.abs().max_element().max(1.);
    ensure!(
        world.is_finite()
            && world.abs_diff_eq(rebuilt, 0.001)
            && scale.min_element() > 0.
            && (scale.max_element() - scale.min_element()).abs() <= tolerance,
        "PHYSICS_PARENT_SCALE: moving bodies need a positive uniformly scaled parent without shear"
    );
    Ok(())
}
pub fn reparent(
    scene: &Scene,
    ids: &[Uuid],
    parent: Option<Uuid>,
    keep_world: bool,
) -> Result<Vec<(Uuid, Transform)>> {
    ensure!(
        !ids.is_empty() && ids.len() <= 1024,
        "REPARENT_LIMIT: select 1..1024 objects"
    );
    let selected: BTreeSet<_> = ids.iter().copied().collect();
    ensure!(
        selected.len() == ids.len(),
        "REPARENT_SELECTION: duplicate objects"
    );
    for id in &selected {
        ensure!(scene.entities.contains_key(id), "ENTITY_NOT_FOUND: {id}");
    }
    if let Some(parent) = parent {
        ensure!(
            scene.entities.contains_key(&parent),
            "ENTITY_NOT_FOUND: parent"
        );
        let mut node = Some(parent);
        while let Some(id) = node {
            ensure!(
                !selected.contains(&id),
                "PARENT_CYCLE: cannot drop onto the selection or its descendants"
            );
            node = scene.entities[&id].parent;
        }
    }
    let roots = selected
        .iter()
        .copied()
        .filter(|id| {
            let mut node = scene.entities[id].parent;
            while let Some(id) = node {
                if selected.contains(&id) {
                    return false;
                }
                node = scene.entities[&id].parent;
            }
            true
        })
        .collect::<Vec<_>>();
    let parent_world = parent
        .map(|id| scene.world_matrix(id))
        .transpose()?
        .unwrap_or(Mat4::IDENTITY);
    ensure!(
        parent_world.is_finite() && parent_world.determinant().abs() > 1e-12,
        "PARENT_SINGULAR: parent transform cannot be inverted"
    );
    roots.into_iter().filter(|id|scene.entities[id].parent!=parent).map(|id|{
        validate_physics_parent(&scene.entities[&id],parent_world)?;
        if !keep_world{return Ok((id,scene.entities[&id].transform.clone()));}
        let local=parent_world.inverse()*scene.world_matrix(id)?;
        let(scale,rotation,position)=local.to_scale_rotation_translation();
        let(x,y,z)=rotation.to_euler(EulerRot::XYZ);
        let transform=Transform{position:position.to_array(),rotation_degrees:[x.to_degrees(),y.to_degrees(),z.to_degrees()],scale:scale.to_array()};
        let rebuilt=transform.matrix();let a=local.to_cols_array();let b=rebuilt.to_cols_array();
        ensure!(local.is_finite()&&rebuilt.is_finite()&&a.iter().zip(b).all(|(a,b)|(*a-b).abs()<=1e-4*(1.+a.abs())),"PARENT_SHEAR: world transform cannot be preserved as TRS; use a uniformly scaled parent");
        Ok((id,transform))
    }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_world_collider_shape_is_rejected_before_source_or_undo_changes() {
        let mut scene = Scene::default();
        let id = STARTER_CUBE;
        scene.entities.get_mut(&id).unwrap().collider = Some(Collider {
            shape: ColliderShape::Sphere,
            ..Default::default()
        });
        let mut engine = Engine::new(scene).unwrap();
        let before = engine.scene().clone();
        assert!(
            engine
                .apply(
                    0,
                    &[Command::SetTransform {
                        id,
                        transform: Transform {
                            scale: [2., 1., 1.],
                            ..Default::default()
                        }
                    }],
                    false
                )
                .unwrap_err()
                .to_string()
                .contains("PHYSICS_SCALE")
        );
        assert_eq!(engine.scene(), &before);
        assert!(!engine.can_undo());
    }
    #[test]
    fn moving_body_reparent_accepts_uniform_parent_and_rejects_nonuniform_atomically() {
        let mut scene = Scene::default();
        let child = STARTER_CUBE;
        let parent = Uuid::from_u128(2);
        let mut group = scene.entities[&child].clone();
        group.id = parent;
        group.mesh_renderer = None;
        group.transform.scale = [2., 1., 1.];
        scene.entities.insert(parent, group);
        scene.entities.get_mut(&child).unwrap().rigid_body = Some(RigidBody {
            mode: BodyMode::Dynamic,
            ..Default::default()
        });
        let mut engine = Engine::new(scene).unwrap();
        let before = engine.scene().clone();
        let command = Command::Reparent {
            ids: vec![child],
            parent: Some(parent),
            keep_world: true,
        };
        assert!(
            engine
                .apply(0, std::slice::from_ref(&command), false)
                .unwrap_err()
                .to_string()
                .contains("PHYSICS_PARENT_SCALE")
        );
        assert_eq!(engine.scene(), &before);
        engine
            .apply(
                0,
                &[Command::SetTransform {
                    id: parent,
                    transform: Transform {
                        position: [3., 0., 0.],
                        scale: [2.; 3],
                        ..Default::default()
                    },
                }],
                false,
            )
            .unwrap();
        let world = engine.scene().world_matrix(child).unwrap();
        engine
            .apply(engine.scene().revision, &[command], false)
            .unwrap();
        assert_eq!(engine.scene().entities[&child].parent, Some(parent));
        assert!(
            engine
                .scene()
                .world_matrix(child)
                .unwrap()
                .abs_diff_eq(world, 0.0001)
        );
        engine.undo(engine.scene().revision).unwrap();
        assert!(engine.scene().entities[&child].parent.is_none());
    }
    #[test]
    fn reparent_preserves_world_nested_selection_and_one_undo() {
        let mut scene = Scene::default();
        let child = STARTER_CUBE;
        let parent = Uuid::from_u128(2);
        let nested = Uuid::from_u128(3);
        let mut p = scene.entities[&child].clone();
        p.id = parent;
        p.transform.position = [4., 2., -3.];
        p.transform.rotation_degrees = [0., 35., 0.];
        p.transform.scale = [2.; 3];
        scene.entities.insert(parent, p);
        let mut n = scene.entities[&child].clone();
        n.id = nested;
        n.parent = Some(child);
        n.transform.position = [2., 0., 0.];
        scene.entities.insert(nested, n);
        let before = scene.clone();
        let world = scene.world_matrix(nested).unwrap();
        let mut engine = Engine::new(scene).unwrap();
        engine
            .apply(
                0,
                &[Command::Reparent {
                    ids: vec![child, nested],
                    parent: Some(parent),
                    keep_world: true,
                }],
                false,
            )
            .unwrap();
        assert_eq!(engine.scene().entities[&nested].parent, Some(child));
        assert!(
            engine
                .scene()
                .world_matrix(nested)
                .unwrap()
                .abs_diff_eq(world, 0.0001)
        );
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities, before.entities);
    }
    #[test]
    fn cycles_and_shear_reject_without_partial_edit() {
        let mut scene = Scene::default();
        let child = STARTER_CUBE;
        let parent = Uuid::from_u128(2);
        let mut p = scene.entities[&child].clone();
        p.id = parent;
        p.transform.rotation_degrees = [0., 45., 0.];
        p.transform.scale = [2., 1., 1.];
        scene.entities.insert(parent, p);
        let mut engine = Engine::new(scene).unwrap();
        let before = engine.scene().clone();
        assert!(
            engine
                .apply(
                    0,
                    &[Command::Reparent {
                        ids: vec![child],
                        parent: Some(parent),
                        keep_world: true
                    }],
                    false
                )
                .unwrap_err()
                .to_string()
                .contains("PARENT_SHEAR")
        );
        assert_eq!(engine.scene(), &before);
        engine
            .apply(
                0,
                &[Command::Reparent {
                    ids: vec![child],
                    parent: Some(parent),
                    keep_world: false,
                }],
                false,
            )
            .unwrap();
        let before = engine.scene().clone();
        assert!(
            engine
                .apply(
                    before.revision,
                    &[Command::Reparent {
                        ids: vec![parent],
                        parent: Some(child),
                        keep_world: true
                    }],
                    false
                )
                .unwrap_err()
                .to_string()
                .contains("PARENT_CYCLE")
        );
        assert_eq!(engine.scene(), &before);
    }
}
