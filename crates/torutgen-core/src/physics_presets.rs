//! Model-fitted physics recipes shared by Studio and model-independent scene commands.
use super::*;
use anyhow::Context;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicsPreset {
    Static,
    Dynamic,
    Character,
}
pub fn fitted_collider(scene: &Scene, entity: &Entity, capsule: bool) -> Result<Collider> {
    let (min, max) = if let Some(mesh) = &entity.mesh_renderer {
        if let Some(id) = mesh.asset {
            let model = scene.assets.get(&id).context("ASSET_NOT_FOUND")?;
            (
                Vec3::from_array(model.metadata.bounds_min),
                Vec3::from_array(model.metadata.bounds_max),
            )
        } else if mesh.primitive == EntityKind::Plane {
            (Vec3::new(-1., -0.1, -1.), Vec3::new(1., 0., 1.))
        } else {
            (-Vec3::ONE, Vec3::ONE)
        }
    } else {
        (-Vec3::splat(0.5), Vec3::splat(0.5))
    };
    let half = (max - min) * 0.5;
    let center = (max + min) * 0.5;
    ensure!(
        half.is_finite()
            && center.is_finite()
            && half.max_element() <= 10000.
            && center.abs().max_element() <= 10000.,
        "COLLIDER_BOUNDS: model sınırları desteklenen aralığın dışında"
    );
    let radius = half.x.max(half.z).max(0.001);
    Ok(Collider {
        shape: if capsule {
            ColliderShape::Capsule
        } else {
            ColliderShape::Box
        },
        half_extents: half.max(Vec3::splat(0.001)).to_array(),
        offset: center.to_array(),
        radius,
        half_height: (half.y - radius).max(0.001),
        ..Default::default()
    })
}
pub fn physics_preset_entity(
    scene: &Scene,
    entity: &Entity,
    preset: PhysicsPreset,
) -> Result<Entity> {
    let mut next = entity.clone();
    let old = next.collider.clone().unwrap_or_default();
    let mut collider = fitted_collider(scene, &next, matches!(preset, PhysicsPreset::Character))?;
    collider.friction = old.friction;
    collider.restitution = old.restitution;
    collider.layer = old.layer;
    collider.mask = old.mask;
    next.collider = Some(collider);
    let mut body = next.rigid_body.clone().unwrap_or_default();
    body.mode = match preset {
        PhysicsPreset::Static => BodyMode::Fixed,
        PhysicsPreset::Dynamic => BodyMode::Dynamic,
        PhysicsPreset::Character => BodyMode::Kinematic,
    };
    next.rigid_body = Some(body);
    if matches!(preset, PhysicsPreset::Character) {
        next.character = Some(next.character.clone().unwrap_or_default());
        if let Some(motion) = &mut next.motion {
            motion.input_speed = 0.;
        }
    } else {
        next.character = None;
    }
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physics_recipe_installs_dependencies_atomically_and_undoes() {
        let mut scene = Scene::default();
        let id = STARTER_CUBE;
        scene.entities.get_mut(&id).unwrap().transform.position = [0., 2., 0.];
        let before = scene.clone();
        let mut engine = Engine::new(scene).unwrap();
        engine
            .apply(
                0,
                &[Command::ConfigurePhysics {
                    ids: vec![id],
                    preset: PhysicsPreset::Character,
                }],
                false,
            )
            .unwrap();
        let entity = &engine.scene().entities[&id];
        assert!(entity.character.is_some());
        assert_eq!(
            entity.rigid_body.as_ref().unwrap().mode,
            BodyMode::Kinematic
        );
        assert_eq!(
            entity.collider.as_ref().unwrap().shape,
            ColliderShape::Capsule
        );
        assert_eq!(entity.transform, before.entities[&id].transform);
        engine.undo(engine.scene().revision).unwrap();
        assert_eq!(engine.scene().entities, before.entities);
    }
    #[test]
    fn mixed_invalid_character_recipe_does_not_partially_install_bodies() {
        let mut scene = Scene::default();
        let id = STARTER_CUBE;
        let other = Uuid::from_u128(2);
        let mut second = scene.entities[&id].clone();
        second.id = other;
        second.transform.scale = [2., 1., 1.];
        scene.entities.insert(other, second);
        let before = scene.clone();
        let mut engine = Engine::new(scene).unwrap();
        assert!(
            engine
                .apply(
                    0,
                    &[Command::ConfigurePhysics {
                        ids: vec![id, other],
                        preset: PhysicsPreset::Character
                    }],
                    false
                )
                .is_err()
        );
        assert_eq!(engine.scene(), &before);
        assert!(!engine.can_undo());
        assert!(
            engine
                .apply(
                    0,
                    &[Command::ConfigurePhysics {
                        ids: vec![id, id],
                        preset: PhysicsPreset::Dynamic
                    }],
                    false
                )
                .is_err()
        );
        assert_eq!(engine.scene(), &before);
    }
}
