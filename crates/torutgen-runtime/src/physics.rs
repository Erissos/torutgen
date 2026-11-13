//! Persistent Rapier world. Visual transforms do not rebuild physics shapes each tick.
use anyhow::{Context, Result, ensure};
use rapier3d::{
    control::{CharacterAutostep, CharacterLength, KinematicCharacterController},
    math::{Pose, Rotation, Vector},
    prelude::*,
};
use std::collections::{BTreeMap, BTreeSet};
use torutgen_assets::AssetLibrary;
use torutgen_core::{BodyMode, ColliderShape, Scene, Transform};
use uuid::Uuid;
pub(crate) mod hierarchy;
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Contact {
    pub entity: Uuid,
    pub other: Uuid,
    pub body: Uuid,
    pub other_body: Uuid,
    pub entered: bool,
    pub exited: bool,
    pub sensor: bool,
}
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct PhysicsStats {
    pub rigid_bodies: usize,
    pub colliders: usize,
    pub compound_colliders: usize,
}
struct Link {
    collider: ColliderHandle,
    owner: Uuid,
    scale: glam::Vec3,
}
struct BodyLink {
    handle: RigidBodyHandle,
    mode: BodyMode,
    scale: glam::Vec3,
}
#[derive(Default)]
struct CharacterState {
    vertical: f32,
    grounded: bool,
    jump_held: bool,
}
#[derive(Default)]
pub struct Physics {
    faulted: bool,
    world: PhysicsWorld,
    links: BTreeMap<Uuid, Link>,
    bodies: BTreeMap<Uuid, BodyLink>,
    characters: BTreeMap<Uuid, CharacterState>,
    pairs: BTreeMap<(Uuid, Uuid, bool), (Uuid, Uuid)>,
    pub events: Vec<Contact>,
}
impl Physics {
    pub fn stats(&self) -> PhysicsStats {
        PhysicsStats {
            rigid_bodies: self.world.bodies.len(),
            colliders: self.world.colliders.len(),
            compound_colliders: self
                .links
                .iter()
                .filter(|(id, link)| **id != link.owner)
                .count(),
        }
    }
    pub fn can_resume(&self) -> bool {
        !self.faulted
    }
    pub fn new(scene: &Scene, assets: &AssetLibrary) -> Result<Self> {
        let mut physics = Self::default();
        physics.world.integration_parameters.dt = super::FIXED_SECONDS as f32;
        ensure!(
            scene
                .entities
                .values()
                .filter(|e| e.collider.is_some())
                .count()
                <= 10000,
            "PHYSICS_LIMIT: 10000 colliders"
        );
        let empty = BTreeMap::new();
        let mut worlds = hierarchy::Worlds::new(scene, &empty, BTreeMap::new());
        let mut owners = scene
            .entities
            .values()
            .filter(|e| e.rigid_body.is_some())
            .map(|e| e.id)
            .collect::<BTreeSet<_>>();
        for entity in scene.entities.values().filter(|e| e.collider.is_some()) {
            owners.insert(hierarchy::owner(scene, entity.id)?);
        }
        ensure!(owners.len() <= 10000, "PHYSICS_LIMIT: 10000 bodies");
        for id in owners {
            let e = &scene.entities[&id];
            let (scale, position) = hierarchy::decompose(worlds.get(id)?)?;
            let mode = e
                .rigid_body
                .as_ref()
                .map(|b| b.mode)
                .unwrap_or(BodyMode::Fixed);
            let mut body = match mode {
                BodyMode::Fixed => RigidBodyBuilder::fixed(),
                BodyMode::Dynamic => RigidBodyBuilder::dynamic(),
                BodyMode::Kinematic => RigidBodyBuilder::kinematic_position_based(),
            }
            .pose(position)
            .user_data(id.as_u128());
            if let Some(b) = &e.rigid_body {
                body = body.gravity_scale(b.gravity_scale).ccd_enabled(b.ccd);
                if b.lock_rotation {
                    body = body.lock_rotations();
                }
            }
            let handle = physics.world.insert_body(body);
            physics.bodies.insert(
                id,
                BodyLink {
                    handle,
                    mode,
                    scale,
                },
            );
            if e.character.is_some() {
                physics.characters.insert(id, CharacterState::default());
            }
        }
        for e in scene.entities.values() {
            let Some(c) = &e.collider else { continue };
            let (scale, position) = hierarchy::decompose(worlds.get(e.id)?)?;
            let owner = hierarchy::owner(scene, e.id)?;
            let body = &physics.bodies[&owner];
            ensure!(
                c.shape != ColliderShape::Mesh || body.mode == BodyMode::Fixed,
                "PHYSICS_MESH: compound mesh requires fixed owner"
            );
            let (_, owner_pose) = hierarchy::decompose(worlds.get(owner)?)?;
            let shape = match c.shape {
                ColliderShape::Box => ColliderBuilder::cuboid(
                    c.half_extents[0] * scale.x,
                    c.half_extents[1] * scale.y,
                    c.half_extents[2] * scale.z,
                ),
                ColliderShape::Sphere => {
                    ensure!(
                        (scale.max_element() - scale.min_element()).abs() < 0.001,
                        "PHYSICS_SCALE: sphere requires uniform scale"
                    );
                    ColliderBuilder::ball(c.radius * scale.x)
                }
                ColliderShape::Capsule => {
                    ensure!(
                        (scale.x - scale.z).abs() < 0.001,
                        "PHYSICS_SCALE: capsule requires equal X/Z scale"
                    );
                    ColliderBuilder::capsule_y(c.half_height * scale.y, c.radius * scale.x)
                }
                ColliderShape::Mesh => {
                    let id = e
                        .mesh_renderer
                        .as_ref()
                        .and_then(|m| m.asset)
                        .context("PHYSICS_MESH: missing model")?;
                    let m = &assets
                        .models
                        .get(&id)
                        .context("PHYSICS_MESH: model not loaded")?
                        .model;
                    let points = m
                        .vertices
                        .iter()
                        .map(|v| {
                            Vector::from_array(
                                (glam::Vec3::from_array(v.position) * scale).to_array(),
                            )
                        })
                        .collect();
                    let triangles = m.indices.as_chunks::<3>().0.to_vec();
                    ColliderBuilder::trimesh(points, triangles)
                        .map_err(|e| anyhow::anyhow!("PHYSICS_MESH: {e}"))?
                }
            }
            .position(hierarchy::collider_pose(
                owner_pose, position, c.offset, scale,
            ))
            .sensor(c.sensor)
            .friction(c.friction)
            .restitution(c.restitution)
            .collision_groups(InteractionGroups::new(
                Group::from_bits_retain(c.layer),
                Group::from_bits_retain(c.mask),
                InteractionTestMode::And,
            ))
            .active_collision_types(ActiveCollisionTypes::all())
            .user_data(e.id.as_u128());
            let collider = physics.world.insert_collider(shape, Some(body.handle));
            physics.links.insert(
                e.id,
                Link {
                    collider,
                    owner,
                    scale,
                },
            );
        }
        physics.world.detect_collisions(&(), &());
        // Collision-only initialization consumes body change flags without integrating islands.
        // Re-mark moving bodies so the first simulation step activates them.
        for body in physics
            .bodies
            .values()
            .filter(|b| b.mode != BodyMode::Fixed)
        {
            let position = *physics.world.bodies[body.handle].position();
            physics.world.bodies[body.handle].set_position(position, true);
        }
        Ok(physics)
    }
    pub fn grounded(&self, id: Uuid) -> bool {
        self.characters.get(&id).is_some_and(|c| c.grounded)
    }
    pub fn remove(&mut self, id: Uuid) {
        if let Some(body) = self.bodies.remove(&id) {
            self.world.remove_body(body.handle);
            self.links.retain(|_, link| link.owner != id);
        } else if let Some(link) = self.links.remove(&id) {
            self.world.remove_collider(link.collider);
        }
        self.characters.remove(&id);
    }
    pub fn step(
        &mut self,
        scene: &Scene,
        planned: &BTreeMap<Uuid, Transform>,
        velocities: &BTreeMap<Uuid, [f32; 3]>,
        input: super::InputState,
    ) -> Result<Vec<(Uuid, Transform)>> {
        self.faulted = true;
        self.events.clear();
        let dt = super::FIXED_SECONDS as f32;
        // Unedited bodies keep Rapier's exact pose. Rebuilding it from rounded local Euler
        // values every tick introduces artificial character motion under rotated parents.
        let authoritative = self
            .bodies
            .iter()
            .filter(|(id, _)| !hierarchy::changed(scene, **id, planned))
            .map(|(id, body)| {
                (
                    *id,
                    hierarchy::matrix(self.world.bodies[body.handle].position(), body.scale),
                )
            })
            .collect();
        let mut worlds = hierarchy::Worlds::new(scene, planned, authoritative);
        let mut targets = BTreeMap::new();
        let mut collider_targets = BTreeMap::new();
        // Validate every pose before touching Rapier; child locals and parent edits share one world.
        for (id, body) in &self.bodies {
            let world = worlds.get(*id)?;
            let (scale, position) = hierarchy::decompose(world)?;
            ensure!(
                scale.abs_diff_eq(body.scale, 0.001),
                "PHYSICS_SCALE: runtime scale change unsupported"
            );
            if let Some(parent) = scene.entities[id].parent {
                torutgen_core::validate_physics_parent(&scene.entities[id], worlds.get(parent)?)?;
            }
            targets.insert(*id, position);
        }
        for (id, link) in &self.links {
            let (scale, position) = hierarchy::decompose(worlds.get(*id)?)?;
            ensure!(
                scale.abs_diff_eq(link.scale, 0.001),
                "PHYSICS_SCALE: runtime collider scale change unsupported"
            );
            collider_targets.insert(
                *id,
                hierarchy::collider_pose(
                    targets[&link.owner],
                    if *id == link.owner {
                        targets[id]
                    } else {
                        position
                    },
                    scene.entities[id].collider.as_ref().unwrap().offset,
                    scale,
                ),
            );
        }
        let mut queries_changed = false;
        for (id, body) in &self.bodies {
            if self.characters.contains_key(id) {
                continue;
            }
            let target = targets[id];
            let actual = &mut self.world.bodies[body.handle];
            if body.mode != BodyMode::Kinematic
                && (body.mode == BodyMode::Fixed || hierarchy::changed(scene, *id, planned))
                && actual.position() != &target
            {
                actual.set_position(target, true);
                queries_changed = true;
            }
        }
        for (id, link) in &self.links {
            let collider = &mut self.world.colliders[link.collider];
            let target = collider_targets[id];
            if collider.position_wrt_parent() != Some(&target) {
                collider.set_position_wrt_parent(target);
                queries_changed = true;
            }
        }
        // Character queries see changed fixed geometry/compound offsets in this same tick.
        if queries_changed && !self.characters.is_empty() {
            self.world.detect_collisions(&(), &());
            for body in self.bodies.values().filter(|b| b.mode != BodyMode::Fixed) {
                let position = *self.world.bodies[body.handle].position();
                self.world.bodies[body.handle].set_position(position, true);
            }
        }
        // detect_collisions consumes change flags. Re-marking positions resets next poses,
        // so kinematic targets must be assigned after query synchronization.
        for (id, body) in &self.bodies {
            if body.mode == BodyMode::Kinematic && !self.characters.contains_key(id) {
                self.world.bodies[body.handle].set_next_kinematic_position(targets[id]);
            }
        }
        for (id, state) in &mut self.characters {
            let character = scene.entities[id].character.as_ref().unwrap();
            let body = &self.bodies[id];
            let link = &self.links[id];
            if input.jump && !state.jump_held && state.grounded {
                state.vertical = character.jump_speed;
                state.grounded = false;
            }
            state.jump_held = input.jump;
            state.vertical = (state.vertical - character.gravity * dt).max(-100.);
            let horizontal = Vector::new(input.move_x, 0., input.move_z).clamp_length_max(1.)
                * character.speed
                * dt;
            let movement =
                horizontal + Vector::new(0., state.vertical * dt, 0.) + targets[id].translation
                    - self.world.bodies[body.handle].translation();
            let controller = KinematicCharacterController {
                max_slope_climb_angle: character.max_slope_degrees.to_radians(),
                min_slope_slide_angle: character.max_slope_degrees.to_radians(),
                autostep: (character.step_height > 0.).then_some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(character.step_height),
                    min_width: CharacterLength::Absolute(0.15),
                    include_dynamic_bodies: false,
                }),
                ..Default::default()
            };
            let collider = &self.world.colliders[link.collider];
            let queries = self.world.query_pipeline_with_filter(
                QueryFilter::default()
                    .exclude_rigid_body(body.handle)
                    .exclude_sensors(),
            );
            let result = controller.move_shape(
                dt,
                &queries,
                collider.shape(),
                collider.position(),
                movement,
                |_| {},
            );
            state.grounded = result.grounded;
            if state.grounded && state.vertical < 0. {
                state.vertical = 0.;
            }
            let mut next = targets[id];
            next.translation = self.world.bodies[body.handle].translation() + result.translation;
            self.world.bodies[body.handle].set_next_kinematic_position(next);
        }
        for (id, velocity) in velocities {
            let body = self
                .bodies
                .get(id)
                .context("PHYSICS_ACTION: body missing")?;
            ensure!(
                body.mode == BodyMode::Dynamic,
                "PHYSICS_ACTION: velocity requires dynamic body"
            );
            self.world.bodies[body.handle].set_linvel(Vector::from_array(*velocity), true);
        }
        self.world.step();
        let authoritative = self
            .bodies
            .iter()
            .map(|(id, body)| {
                (
                    *id,
                    hierarchy::matrix(self.world.bodies[body.handle].position(), body.scale),
                )
            })
            .collect();
        let mut finals = hierarchy::Worlds::new(scene, planned, authoritative);
        let mut updates = Vec::new();
        for (id, body) in &self.bodies {
            if body.mode == BodyMode::Fixed {
                continue;
            }
            let parent = scene.entities[id]
                .parent
                .map(|parent| finals.get(parent))
                .transpose()?
                .unwrap_or(glam::Mat4::IDENTITY);
            let transform = hierarchy::local(finals.get(*id)?, parent)?;
            updates.push((*id, transform));
        }
        let mut pairs = BTreeMap::new();
        let mut add = |a: ColliderHandle, b: ColliderHandle, sensor: bool| {
            let a = Uuid::from_u128(self.world.colliders[a].user_data);
            let b = Uuid::from_u128(self.world.colliders[b].user_data);
            let (a, b) = (a.min(b), a.max(b));
            pairs.insert((a, b, sensor), (self.links[&a].owner, self.links[&b].owner));
        };
        for (a, b, intersecting) in self.world.narrow_phase.intersection_pairs() {
            if intersecting {
                add(a, b, true);
            }
        }
        for pair in self.world.narrow_phase.contact_pairs() {
            if pair.has_any_active_contact() {
                add(pair.collider1, pair.collider2, false);
            }
        }
        ensure!(
            pairs.len() <= 20000,
            "PHYSICS_LIMIT: too many touching pairs"
        );
        let mut push =
            |key: &(Uuid, Uuid, bool), owners: &(Uuid, Uuid), entered: bool, exited: bool| {
                let (a, b, sensor) = *key;
                let (ba, bb) = *owners;
                for (entity, other, body, other_body) in [(a, b, ba, bb), (b, a, bb, ba)] {
                    self.events.push(Contact {
                        entity,
                        other,
                        body,
                        other_body,
                        entered,
                        exited,
                        sensor,
                    });
                }
            };
        for (key, owners) in &pairs {
            push(key, owners, !self.pairs.contains_key(key), false);
        }
        for (key, owners) in &self.pairs {
            if !pairs.contains_key(key) {
                push(key, owners, false, true);
            }
        }
        self.pairs = pairs;
        self.faulted = false;
        Ok(updates)
    }
}
