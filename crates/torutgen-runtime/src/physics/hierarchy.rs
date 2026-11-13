//! Shared staged/final world resolution. Independent of UUID and body insertion order.
use super::*;
pub(crate) struct Worlds<'a> {
    scene: &'a Scene,
    locals: &'a BTreeMap<Uuid, Transform>,
    cache: BTreeMap<Uuid, glam::Mat4>,
}
impl<'a> Worlds<'a> {
    pub fn new(
        scene: &'a Scene,
        locals: &'a BTreeMap<Uuid, Transform>,
        authoritative: BTreeMap<Uuid, glam::Mat4>,
    ) -> Self {
        Self {
            scene,
            locals,
            cache: authoritative,
        }
    }
    pub fn get(&mut self, id: Uuid) -> Result<glam::Mat4> {
        let mut path = Vec::new();
        let mut node = Some(id);
        let mut world = glam::Mat4::IDENTITY;
        while let Some(id) = node {
            if let Some(matrix) = self.cache.get(&id) {
                world = *matrix;
                break;
            }
            ensure!(path.len() < 128, "PHYSICS_HIERARCHY: depth/cycle");
            let entity = self
                .scene
                .entities
                .get(&id)
                .context("PHYSICS_HIERARCHY: missing entity")?;
            path.push(id);
            node = entity.parent;
        }
        for id in path.into_iter().rev() {
            world *= self
                .locals
                .get(&id)
                .unwrap_or(&self.scene.entities[&id].transform)
                .matrix();
            self.cache.insert(id, world);
        }
        Ok(world)
    }
}
pub(super) fn decompose(world: glam::Mat4) -> Result<(glam::Vec3, Pose)> {
    let (scale, q, position) = torutgen_core::physics_world_components(world)?;
    Ok((
        scale,
        Pose::from_parts(
            Vector::from_array(position.to_array()),
            Rotation::from_xyzw(q.x, q.y, q.z, q.w),
        ),
    ))
}
pub(super) fn matrix(pose: &Pose, scale: glam::Vec3) -> glam::Mat4 {
    let q = pose.rotation;
    glam::Mat4::from_scale_rotation_translation(
        scale,
        glam::Quat::from_xyzw(q.x, q.y, q.z, q.w),
        glam::Vec3::from_array(pose.translation.to_array()),
    )
}
pub(super) fn local(world: glam::Mat4, parent: glam::Mat4) -> Result<Transform> {
    let matrix = parent.inverse() * world;
    let (scale, pose) = decompose(matrix)?;
    let q = pose.rotation;
    let (x, y, z) = glam::Quat::from_xyzw(q.x, q.y, q.z, q.w).to_euler(glam::EulerRot::XYZ);
    let transform = Transform {
        position: pose.translation.to_array(),
        rotation_degrees: [x.to_degrees(), y.to_degrees(), z.to_degrees()],
        scale: scale.to_array(),
    };
    ensure!(
        matrix.abs_diff_eq(transform.matrix(), 0.001),
        "PHYSICS_HIERARCHY: local transform requires shear"
    );
    Ok(transform)
}
pub(super) fn owner(scene: &Scene, id: Uuid) -> Result<Uuid> {
    torutgen_core::physics_body_owner(scene, id)
}
pub(super) fn changed(scene: &Scene, id: Uuid, planned: &BTreeMap<Uuid, Transform>) -> bool {
    let mut next = Some(id);
    while let Some(id) = next {
        if planned.contains_key(&id) {
            return true;
        }
        next = scene.entities[&id].parent;
    }
    false
}
pub(super) fn collider_pose(owner: Pose, world: Pose, offset: [f32; 3], scale: glam::Vec3) -> Pose {
    if owner == world {
        return Pose::from_parts(
            Vector::from_array((glam::Vec3::from_array(offset) * scale).to_array()),
            Rotation::IDENTITY,
        );
    }
    let mut relative = owner.inverse() * world;
    relative.translation +=
        relative.rotation * Vector::from_array((glam::Vec3::from_array(offset) * scale).to_array());
    relative
}
