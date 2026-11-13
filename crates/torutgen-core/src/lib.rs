//! Canonical scene graph shared by Studio, headless clients and MCP.
//! No GUI, GPU, transport or model-provider dependencies.
mod parenting;
mod physics_presets;
use anyhow::{Result, bail, ensure};
use glam::{EulerRot, Mat4, Quat, Vec3};
pub use parenting::{
    physics_body_owner, physics_world_components, reparent as plan_reparent,
    validate_physics_parent,
};
pub use physics_presets::{PhysicsPreset, fitted_collider, physics_preset_entity};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub use torutgen_assets::{AssetKind, AssetRecord};
use uuid::Uuid;
mod changes;
pub use changes::{Change, scene_changes};
mod components;
mod game_components;
pub use components::{
    Component, ComponentType, Components, DirectionalLight, MeshRenderer, Motion, SceneCamera,
    registry as component_registry,
};
pub use game_components::{
    Behavior, BodyMode, Character, Collider, ColliderShape, RigidBody, UserData, validate_data,
};

pub const STARTER_CUBE: Uuid = Uuid::from_u128(1);
pub const SCHEMA_VERSION: u32 = 4;
const HISTORY_LIMIT: usize = 128;
fn yes() -> bool {
    true
}
fn default_color() -> [f32; 3] {
    [0.12, 0.62, 0.72]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Transform {
    pub position: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub scale: [f32; 3],
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation_degrees: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}
impl Transform {
    pub fn matrix(&self) -> Mat4 {
        let r = self.rotation_degrees;
        Mat4::from_scale_rotation_translation(
            Vec3::from_array(self.scale),
            Quat::from_euler(
                EulerRot::XYZ,
                r[0].to_radians(),
                r[1].to_radians(),
                r[2].to_radians(),
            ),
            Vec3::from_array(self.position),
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Empty,
    #[default]
    Cube,
    Sphere,
    Plane,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entity {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub parent: Option<Uuid>,
    #[serde(default = "yes")]
    pub visible: bool,
    pub components: Components,
}
impl std::ops::Deref for Entity {
    type Target = Components;
    fn deref(&self) -> &Components {
        &self.components
    }
}
impl std::ops::DerefMut for Entity {
    fn deref_mut(&mut self) -> &mut Components {
        &mut self.components
    }
}
impl Entity {
    pub fn kind(&self) -> EntityKind {
        self.mesh_renderer
            .as_ref()
            .map(|m| m.primitive)
            .unwrap_or(EntityKind::Empty)
    }
    pub fn color(&self) -> [f32; 3] {
        self.mesh_renderer
            .as_ref()
            .map(|m| m.color)
            .unwrap_or(default_color())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    pub yaw_degrees: f32,
    pub pitch_degrees: f32,
    pub distance: f32,
    pub target: [f32; 3],
    pub fov_degrees: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw_degrees: 35.0,
            pitch_degrees: 23.0,
            distance: 9.0,
            target: [0.0; 3],
            fov_degrees: 45.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub schema_version: u32,
    #[serde(default)]
    pub project_id: Uuid,
    pub revision: u64,
    #[serde(alias = "cubes")]
    pub entities: BTreeMap<Uuid, Entity>,
    pub camera: Camera,
    pub background: [f32; 3],
    #[serde(default)]
    pub assets: BTreeMap<Uuid, AssetRecord>,
}
impl Default for Scene {
    fn default() -> Self {
        let entity = Entity {
            id: STARTER_CUBE,
            name: "Cube".into(),
            parent: None,
            visible: true,
            components: Components::from_primitive(
                EntityKind::Cube,
                Transform::default(),
                default_color(),
            ),
        };
        Self {
            schema_version: SCHEMA_VERSION,
            project_id: Uuid::new_v4(),
            revision: 0,
            entities: BTreeMap::from([(entity.id, entity)]),
            camera: Camera::default(),
            background: [0.018, 0.025, 0.042],
            assets: BTreeMap::new(),
        }
    }
}
impl Scene {
    /// Read legacy schemas without modifying the source. Explicit save writes schema 3.
    pub fn from_json(bytes: &[u8]) -> Result<(Self, bool)> {
        let mut value: serde_json::Value = serde_json::from_slice(bytes)?;
        let version = value["schema_version"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("UNSUPPORTED_VERSION: missing schema_version"))?;
        ensure!(
            (1..=SCHEMA_VERSION as u64).contains(&version),
            "UNSUPPORTED_VERSION: expected schema 1..{SCHEMA_VERSION}"
        );
        let migrated = version < SCHEMA_VERSION as u64;
        if migrated {
            let root = value
                .as_object_mut()
                .ok_or_else(|| anyhow::anyhow!("INVALID_ARGUMENT: scene must be an object"))?;
            if root.contains_key("cubes") {
                ensure!(
                    !root.contains_key("entities"),
                    "INVALID_ARGUMENT: duplicate cubes/entities"
                );
                let cubes = root.remove("cubes").unwrap();
                root.insert("entities".into(), cubes);
            }
            if version == 1
                && root.get("project_id").is_none_or(|v| {
                    v.is_null() || v.as_str() == Some("00000000-0000-0000-0000-000000000000")
                })
            {
                root.insert(
                    "project_id".into(),
                    serde_json::to_value(Uuid::new_v5(&Uuid::NAMESPACE_OID, bytes))?,
                );
            }
            if version <= 2 {
                let entities = root
                    .get_mut("entities")
                    .and_then(serde_json::Value::as_object_mut)
                    .ok_or_else(|| anyhow::anyhow!("INVALID_ARGUMENT: entities must be a map"))?;
                for entity in entities.values_mut() {
                    let e = entity.as_object_mut().ok_or_else(|| {
                        anyhow::anyhow!("INVALID_ARGUMENT: entity must be an object")
                    })?;
                    ensure!(
                        !e.contains_key("components"),
                        "INVALID_ARGUMENT: legacy entity contains schema-3 components"
                    );
                    let transform: Transform =
                        serde_json::from_value(e.remove("transform").ok_or_else(|| {
                            anyhow::anyhow!("INVALID_ARGUMENT: missing transform")
                        })?)?;
                    let color: [f32; 3] = serde_json::from_value(
                        e.remove("color")
                            .ok_or_else(|| anyhow::anyhow!("INVALID_ARGUMENT: missing color"))?,
                    )?;
                    validate_color(color)?;
                    let kind: EntityKind = serde_json::from_value(
                        e.remove("kind").unwrap_or(serde_json::json!("cube")),
                    )?;
                    e.insert(
                        "components".into(),
                        serde_json::to_value(Components::from_primitive(kind, transform, color))?,
                    );
                }
            }
            root.insert("schema_version".into(), SCHEMA_VERSION.into());
        }
        let scene: Self = serde_json::from_value(value)?;
        scene.validate()?;
        Ok((scene, migrated))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == SCHEMA_VERSION,
            "UNSUPPORTED_VERSION: expected scene schema {SCHEMA_VERSION}"
        );
        ensure!(
            !self.project_id.is_nil(),
            "INVALID_ARGUMENT: project_id must be a UUID"
        );
        ensure!(
            self.entities.len() <= 10_000,
            "RESOURCE_LIMIT: maximum 10000 entities"
        );
        validate_color(self.background)?;
        ensure!(
            self.assets.len() <= 4096,
            "RESOURCE_LIMIT: maximum 4096 assets"
        );
        for (id, asset) in &self.assets {
            ensure!(*id == asset.id, "ASSET_ID: record key mismatch");
            asset.validate()?;
        }
        ensure!(
            self.entities
                .values()
                .filter(|e| e.directional_light.is_some())
                .count()
                <= 8,
            "RESOURCE_LIMIT: at most eight directional lights"
        );
        ensure!(
            self.entities
                .values()
                .filter(|e| e.camera.as_ref().is_some_and(|c| c.primary))
                .count()
                <= 1,
            "INVALID_COMPONENT: at most one primary camera"
        );
        for (id, entity) in &self.entities {
            ensure!(
                *id == entity.id && !id.is_nil(),
                "INVALID_ARGUMENT: entity identity mismatch"
            );
            ensure!(
                !entity.name.trim().is_empty() && entity.name.len() <= 256,
                "INVALID_ARGUMENT: name must contain 1..256 bytes"
            );
            for value in entity
                .transform
                .position
                .iter()
                .chain(&entity.transform.rotation_degrees)
                .chain(&entity.transform.scale)
            {
                ensure!(
                    value.is_finite() && value.abs() <= 1_000_000.0,
                    "INVALID_ARGUMENT: transform must be finite and bounded"
                );
            }
            ensure!(
                entity.transform.scale.iter().all(|v| *v >= 0.0001),
                "INVALID_ARGUMENT: scale must be positive"
            );
            entity.components.validate()?;
            if entity.collider.is_some() || entity.rigid_body.is_some() {
                parenting::validate_collider_world(entity, self.world_matrix(entity.id)?)?;
            }
            if let Some(b) = &entity.behavior {
                ensure!(
                    self.assets
                        .get(&b.script)
                        .is_some_and(|a| a.kind == AssetKind::Script),
                    "ASSET_NOT_FOUND: behavior script {}",
                    b.script
                );
            }
            if let Some(parent) = entity.parent {
                validate_physics_parent(entity, self.world_matrix(parent)?)?;
            }
            if entity
                .collider
                .as_ref()
                .is_some_and(|c| c.shape == ColliderShape::Mesh)
            {
                let owner = physics_body_owner(self, entity.id)?;
                ensure!(
                    self.entities[&owner]
                        .rigid_body
                        .as_ref()
                        .is_none_or(|body| body.mode == BodyMode::Fixed),
                    "PHYSICS_MESH: compound mesh requires fixed owner"
                );
                ensure!(
                    entity
                        .mesh_renderer
                        .as_ref()
                        .and_then(|m| m.asset)
                        .is_some(),
                    "PHYSICS_MESH: requires imported model"
                );
            }
            if let Some(asset) = entity.mesh_renderer.as_ref().and_then(|m| m.asset) {
                ensure!(
                    self.assets
                        .get(&asset)
                        .is_some_and(|a| a.kind == AssetKind::Model),
                    "ASSET_NOT_FOUND: mesh model {asset}"
                );
            }
            let world = self.world_matrix(*id)?;
            ensure!(
                world.is_finite()
                    && world.determinant().is_finite()
                    && world.determinant().abs() > 1e-30,
                "INVALID_ARGUMENT: hierarchy transform is not finite/invertible"
            );
        }
        let c = &self.camera;
        ensure!(
            c.target
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 1_000_000.0),
            "INVALID_ARGUMENT: invalid camera target"
        );
        ensure!(
            c.yaw_degrees.is_finite()
                && c.pitch_degrees.is_finite()
                && c.distance.is_finite()
                && c.fov_degrees.is_finite(),
            "INVALID_ARGUMENT: camera must be finite"
        );
        ensure!(
            (-89.0..=89.0).contains(&c.pitch_degrees)
                && (0.1..=100_000.0).contains(&c.distance)
                && (1.0..=175.0).contains(&c.fov_degrees),
            "INVALID_ARGUMENT: camera outside supported range"
        );
        Ok(())
    }
    pub fn world_matrix(&self, id: Uuid) -> Result<Mat4> {
        let mut next = Some(id);
        let mut visited = BTreeSet::new();
        let mut result = Mat4::IDENTITY;
        while let Some(id) = next {
            ensure!(visited.insert(id), "HIERARCHY_CYCLE: {id}");
            ensure!(
                visited.len() <= 128,
                "RESOURCE_LIMIT: hierarchy depth exceeds 128"
            );
            let entity = self
                .entities
                .get(&id)
                .ok_or_else(|| anyhow::anyhow!("ENTITY_NOT_FOUND: {id}"))?;
            result = entity.transform.matrix() * result;
            next = entity.parent;
        }
        Ok(result)
    }
    pub fn local_bounds(&self, id: Uuid) -> Result<(Vec3, Vec3)> {
        let e = self
            .entities
            .get(&id)
            .ok_or_else(|| anyhow::anyhow!("ENTITY_NOT_FOUND: {id}"))?;
        if let Some(asset) = e.mesh_renderer.as_ref().and_then(|m| m.asset) {
            let a = self
                .assets
                .get(&asset)
                .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_FOUND: {asset}"))?;
            return Ok((
                Vec3::from_array(a.metadata.bounds_min),
                Vec3::from_array(a.metadata.bounds_max),
            ));
        }
        Ok(match e.kind() {
            EntityKind::Empty => (Vec3::ZERO, Vec3::ZERO),
            EntityKind::Plane => (Vec3::new(-1., 0., -1.), Vec3::new(1., 0., 1.)),
            _ => (Vec3::splat(-1.), Vec3::ONE),
        })
    }
    pub fn world_bounds(&self, id: Uuid) -> Result<(Vec3, Vec3)> {
        let (min, max) = self.local_bounds(id)?;
        let matrix = self.world_matrix(id)?;
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        for i in 0..8 {
            let p = matrix.transform_point3(Vec3::new(
                if i & 1 == 0 { min.x } else { max.x },
                if i & 2 == 0 { min.y } else { max.y },
                if i & 4 == 0 { min.z } else { max.z },
            ));
            low = low.min(p);
            high = high.max(p);
        }
        Ok((low, high))
    }
    pub fn is_visible(&self, id: Uuid) -> bool {
        let mut next = Some(id);
        for _ in 0..128 {
            let Some(id) = next else { return true };
            let Some(entity) = self.entities.get(&id) else {
                return false;
            };
            if !entity.visible {
                return false;
            }
            next = entity.parent;
        }
        false
    }
    pub fn descendants(&self, id: Uuid) -> BTreeSet<Uuid> {
        let mut found = BTreeSet::from([id]);
        loop {
            let count = found.len();
            for e in self.entities.values() {
                if e.parent.is_some_and(|parent| found.contains(&parent)) {
                    found.insert(e.id);
                }
            }
            if found.len() == count {
                break;
            }
        }
        found
    }
    /// Editor camera remains unchanged; player/Play may select a primary component camera.
    pub fn game_view(&self) -> Result<Self> {
        let mut view = self.clone();
        view.camera = self.game_camera()?;
        Ok(view)
    }
    pub fn game_camera(&self) -> Result<Camera> {
        let mut camera = self.camera.clone();
        if let Some(entity) = self
            .entities
            .values()
            .find(|e| e.camera.as_ref().is_some_and(|c| c.primary) && self.is_visible(e.id))
        {
            let world = self.world_matrix(entity.id)?;
            let eye = world.transform_point3(Vec3::ZERO);
            let forward = world.transform_vector3(-Vec3::Z).normalize();
            let offset = -forward;
            camera = Camera {
                yaw_degrees: offset.x.atan2(offset.z).to_degrees(),
                pitch_degrees: offset.y.clamp(-1., 1.).asin().to_degrees().clamp(-89., 89.),
                distance: 10.,
                target: (eye + forward * 10.).to_array(),
                fov_degrees: entity.camera.as_ref().unwrap().fov_degrees,
            };
        }
        Ok(camera)
    }
}
fn validate_color(color: [f32; 3]) -> Result<()> {
    ensure!(
        color
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
        "INVALID_ARGUMENT: color must be finite linear RGB in [0,1]"
    );
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    SpawnCube {
        id: Uuid,
        name: String,
        #[serde(default)]
        transform: Transform,
        color: [f32; 3],
    },
    SpawnEntity {
        id: Uuid,
        name: String,
        #[serde(default)]
        kind: EntityKind,
        #[serde(default)]
        parent: Option<Uuid>,
        #[serde(default)]
        transform: Transform,
        #[serde(default = "default_color")]
        color: [f32; 3],
    },
    SetTransform {
        id: Uuid,
        transform: Transform,
    },
    SetColor {
        id: Uuid,
        color: [f32; 3],
    },
    Rename {
        id: Uuid,
        name: String,
    },
    ConfigurePhysics {
        ids: Vec<Uuid>,
        preset: PhysicsPreset,
    },
    Reparent {
        ids: Vec<Uuid>,
        parent: Option<Uuid>,
        #[serde(default = "yes")]
        keep_world: bool,
    },
    SetParent {
        id: Uuid,
        parent: Option<Uuid>,
    },
    SetVisible {
        id: Uuid,
        visible: bool,
    },
    Duplicate {
        id: Uuid,
        new_id: Uuid,
    },
    Delete {
        id: Uuid,
    },
    SetCamera {
        camera: Camera,
    },
    SetBackground {
        color: [f32; 3],
    },
    SetComponent {
        id: Uuid,
        component: Component,
    },
    RemoveComponent {
        id: Uuid,
        component_type: ComponentType,
    },
    UpsertAsset {
        asset: Box<AssetRecord>,
    },
    RemoveAsset {
        id: Uuid,
    },
}

#[derive(Clone, Default)]
pub struct Engine {
    scene: Scene,
    undo: VecDeque<Scene>,
    redo: Vec<Scene>,
}
impl Engine {
    pub fn new(scene: Scene) -> Result<Self> {
        scene.validate()?;
        Ok(Self {
            scene,
            undo: VecDeque::new(),
            redo: Vec::new(),
        })
    }
    pub fn scene(&self) -> &Scene {
        &self.scene
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn history_scene(&self, redo: bool) -> Option<&Scene> {
        if redo {
            self.redo.last()
        } else {
            self.undo.back()
        }
    }
    pub fn diff(&self, base: u64) -> Result<serde_json::Value> {
        let old = std::iter::once(&self.scene)
            .chain(self.undo.iter())
            .chain(self.redo.iter())
            .find(|s| s.revision == base)
            .ok_or_else(|| {
                anyhow::anyhow!("HISTORY_UNAVAILABLE: revision {base}; inspect the current scene")
            })?;
        let added: Vec<_> = self
            .scene
            .entities
            .values()
            .filter(|e| !old.entities.contains_key(&e.id))
            .collect();
        let changed: Vec<_> = self
            .scene
            .entities
            .values()
            .filter(|e| old.entities.get(&e.id).is_some_and(|v| v != *e))
            .collect();
        let removed: Vec<_> = old
            .entities
            .keys()
            .filter(|id| !self.scene.entities.contains_key(id))
            .collect();
        Ok(
            serde_json::json!({"base_revision":base,"revision":self.scene.revision,"added":added,"changed":changed,"removed":removed,"assets_changed":old.assets!=self.scene.assets,"camera_changed":old.camera!=self.scene.camera,"background_changed":old.background!=self.scene.background}),
        )
    }
    pub fn apply(
        &mut self,
        base_revision: u64,
        commands: &[Command],
        dry_run: bool,
    ) -> Result<Scene> {
        self.check_revision(base_revision)?;
        ensure!(
            !commands.is_empty() && commands.len() <= 1024,
            "INVALID_ARGUMENT: batch must contain 1..1024 commands"
        );
        let mut next = self.scene.clone();
        for command in commands {
            match command {
                Command::ConfigurePhysics { ids, preset } => {
                    ensure!(
                        !ids.is_empty() && ids.len() <= 1024,
                        "PHYSICS_PRESET_LIMIT: 1..1024 objects"
                    );
                    let unique = ids.iter().copied().collect::<BTreeSet<_>>();
                    ensure!(
                        unique.len() == ids.len(),
                        "PHYSICS_PRESET_SELECTION: duplicate object"
                    );
                    for id in ids {
                        let entity = next
                            .entities
                            .get(id)
                            .ok_or_else(|| anyhow::anyhow!("ENTITY_NOT_FOUND: {id}"))?;
                        let configured = physics_preset_entity(&next, entity, *preset)?;
                        next.entities.insert(*id, configured);
                    }
                }

                Command::UpsertAsset { asset } => {
                    asset.validate()?;
                    next.assets.insert(asset.id, *asset.clone());
                }
                Command::RemoveAsset { id } => {
                    ensure!(next.assets.remove(id).is_some(), "ASSET_NOT_FOUND: {id}");
                }
                Command::SpawnCube {
                    id,
                    name,
                    transform,
                    color,
                } => {
                    insert(
                        &mut next,
                        Entity {
                            id: *id,
                            name: name.clone(),
                            parent: None,
                            visible: true,
                            components: Components::from_primitive(
                                EntityKind::Cube,
                                transform.clone(),
                                *color,
                            ),
                        },
                    )?;
                }
                Command::SpawnEntity {
                    id,
                    name,
                    kind,
                    parent,
                    transform,
                    color,
                } => {
                    insert(
                        &mut next,
                        Entity {
                            id: *id,
                            name: name.clone(),
                            parent: *parent,
                            visible: true,
                            components: Components::from_primitive(
                                *kind,
                                transform.clone(),
                                *color,
                            ),
                        },
                    )?;
                }
                Command::SetTransform { id, transform } => {
                    entity_mut(&mut next, *id)?.transform = transform.clone()
                }
                Command::SetColor { id, color } => {
                    entity_mut(&mut next, *id)?
                        .mesh_renderer
                        .as_mut()
                        .ok_or_else(|| anyhow::anyhow!("COMPONENT_NOT_FOUND: mesh_renderer"))?
                        .color = *color;
                }
                Command::SetComponent { id, component } => entity_mut(&mut next, *id)?
                    .components
                    .set(component.clone()),
                Command::RemoveComponent { id, component_type } => entity_mut(&mut next, *id)?
                    .components
                    .remove(*component_type)?,
                Command::Rename { id, name } => entity_mut(&mut next, *id)?.name = name.clone(),
                Command::Reparent {
                    ids,
                    parent,
                    keep_world,
                } => {
                    for (id, transform) in parenting::reparent(&next, ids, *parent, *keep_world)? {
                        let entity = entity_mut(&mut next, id)?;
                        entity.parent = *parent;
                        entity.transform = transform;
                    }
                }
                Command::SetParent { id, parent } => entity_mut(&mut next, *id)?.parent = *parent,
                Command::SetVisible { id, visible } => {
                    entity_mut(&mut next, *id)?.visible = *visible
                }
                Command::Delete { id } => {
                    ensure!(next.entities.contains_key(id), "ENTITY_NOT_FOUND: {id}");
                    let descendants = next.descendants(*id);
                    next.entities.retain(|id, _| !descendants.contains(id));
                }
                Command::Duplicate { id, new_id } => {
                    ensure!(next.entities.contains_key(id), "ENTITY_NOT_FOUND: {id}");
                    let originals: Vec<_> = next
                        .descendants(*id)
                        .iter()
                        .filter_map(|id| next.entities.get(id).cloned())
                        .collect();
                    let mapping: BTreeMap<_, _> = originals
                        .iter()
                        .map(|e| {
                            (
                                e.id,
                                if e.id == *id {
                                    *new_id
                                } else {
                                    Uuid::new_v5(new_id, e.id.as_bytes())
                                },
                            )
                        })
                        .collect();
                    for mut entity in originals {
                        let root = entity.id == *id;
                        entity.id = mapping[&entity.id];
                        if let Some(parent) = entity.parent.and_then(|p| mapping.get(&p)) {
                            entity.parent = Some(*parent);
                        }
                        if root {
                            entity.name.push_str(" Copy");
                            entity.transform.position[0] += 0.6;
                        }
                        insert(&mut next, entity)?;
                    }
                }
                Command::SetCamera { camera } => next.camera = camera.clone(),
                Command::SetBackground { color } => next.background = *color,
            }
        }
        next.validate()?;
        if next == self.scene {
            return Ok(next);
        }
        next.revision = self.next_revision()?;
        if !dry_run {
            self.remember();
            self.scene = next.clone();
            self.redo.clear();
        }
        Ok(next)
    }
    pub fn undo(&mut self, base: u64) -> Result<&Scene> {
        self.check_revision(base)?;
        let revision = self.next_revision()?;
        let mut previous = self
            .undo
            .pop_back()
            .ok_or_else(|| anyhow::anyhow!("NOTHING_TO_UNDO"))?;
        previous.revision = revision;
        self.redo.push(self.scene.clone());
        self.scene = previous;
        Ok(&self.scene)
    }
    pub fn redo(&mut self, base: u64) -> Result<&Scene> {
        self.check_revision(base)?;
        let revision = self.next_revision()?;
        let mut next = self
            .redo
            .pop()
            .ok_or_else(|| anyhow::anyhow!("NOTHING_TO_REDO"))?;
        next.revision = revision;
        self.remember();
        self.scene = next;
        Ok(&self.scene)
    }
    fn remember(&mut self) {
        self.undo.push_back(self.scene.clone());
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
    }
    fn next_revision(&self) -> Result<u64> {
        self.scene
            .revision
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("RESOURCE_LIMIT: revision overflow"))
    }
    fn check_revision(&self, base: u64) -> Result<()> {
        if base != self.scene.revision {
            bail!(
                "REVISION_CONFLICT: expected {base}, current {}",
                self.scene.revision
            );
        }
        Ok(())
    }
}
fn insert(scene: &mut Scene, entity: Entity) -> Result<()> {
    ensure!(
        !scene.entities.contains_key(&entity.id),
        "INVALID_ARGUMENT: duplicate entity ID"
    );
    scene.entities.insert(entity.id, entity);
    Ok(())
}
fn entity_mut(scene: &mut Scene, id: Uuid) -> Result<&mut Entity> {
    scene
        .entities
        .get_mut(&id)
        .ok_or_else(|| anyhow::anyhow!("ENTITY_NOT_FOUND: {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f32_json(v: &serde_json::Value) -> serde_json::Value {
        match v {
            serde_json::Value::Number(n) => serde_json::json!(n.as_f64().unwrap() as f32),
            serde_json::Value::Array(a) => {
                serde_json::Value::Array(a.iter().map(f32_json).collect())
            }
            serde_json::Value::Object(o) => {
                serde_json::Value::Object(o.iter().map(|(k, v)| (k.clone(), f32_json(v))).collect())
            }
            _ => v.clone(),
        }
    }
    #[test]
    fn schema3_golden_preserves_typed_components_and_source_bytes() {
        let bytes = include_bytes!("../../../examples/runtime-playground.scene.json");
        let original: serde_json::Value = serde_json::from_slice(bytes).unwrap();
        let (scene, migrated) = Scene::from_json(bytes).unwrap();
        assert!(migrated);
        assert_eq!(scene.schema_version, SCHEMA_VERSION);
        assert_eq!(
            scene.project_id.to_string(),
            original["project_id"].as_str().unwrap()
        );
        assert_eq!(
            scene.entities.len(),
            original["entities"].as_object().unwrap().len()
        );
        let canonical = serde_json::to_value(&scene).unwrap();
        for (id, entity) in original["entities"].as_object().unwrap() {
            assert_eq!(canonical["entities"][id]["name"], entity["name"]);
            for (component, data) in entity["components"].as_object().unwrap() {
                for (key, value) in data.as_object().unwrap() {
                    assert_eq!(
                        f32_json(&canonical["entities"][id]["components"][component][key]),
                        f32_json(value)
                    );
                }
            }
        }
        assert_eq!(
            Scene::from_json(&serde_json::to_vec(&scene).unwrap())
                .unwrap()
                .0,
            scene
        );
    }
    fn recolor(color: [f32; 3]) -> Command {
        Command::SetColor {
            id: STARTER_CUBE,
            color,
        }
    }
    fn spawn(id: Uuid, parent: Option<Uuid>) -> Command {
        Command::SpawnEntity {
            id,
            name: "Child".into(),
            kind: EntityKind::Sphere,
            parent,
            transform: Transform::default(),
            color: default_color(),
        }
    }
    #[test]
    fn invalid_batch_is_atomic() {
        let mut e = Engine::default();
        let initial = e.scene().clone();
        assert!(
            e.apply(
                0,
                &[recolor([1., 0., 0.]), Command::Delete { id: Uuid::nil() }],
                false
            )
            .is_err()
        );
        assert_eq!(e.scene(), &initial);
        assert!(!e.can_undo());
    }
    #[test]
    fn dry_run_and_stale_writes_do_not_mutate() {
        let mut e = Engine::default();
        let initial = e.scene().clone();
        assert_eq!(
            e.apply(0, &[recolor([1., 0., 0.])], true).unwrap().revision,
            1
        );
        assert_eq!(e.scene(), &initial);
        assert!(e.apply(99, &[recolor([1., 0., 0.])], false).is_err());
    }
    #[test]
    fn undo_redo_preserve_identity() {
        let mut e = Engine::default();
        let original = e.scene().entities.clone();
        e.apply(0, &[recolor([1., 0., 0.])], false).unwrap();
        assert_eq!(e.undo(1).unwrap().revision, 2);
        assert_eq!(e.scene().entities, original);
        assert_eq!(e.redo(2).unwrap().revision, 3);
    }
    #[test]
    fn invalid_fields_and_floats_fail() {
        assert!(
            serde_json::from_str::<Command>(
                r#"{"op":"delete","id":"00000000-0000-0000-0000-000000000001","extra":true}"#
            )
            .is_err()
        );
        let mut e = Engine::default();
        assert!(e.apply(0, &[recolor([f32::NAN, 0., 0.])], false).is_err());
        assert!(
            e.apply(
                0,
                &[Command::SetCamera {
                    camera: Camera {
                        pitch_degrees: 90.,
                        ..Camera::default()
                    }
                }],
                false
            )
            .is_err()
        );
    }
    #[test]
    fn serialization_and_replay_are_semantic() {
        let mut a = Engine::default();
        let mut b = Engine::new(
            Scene::from_json(&serde_json::to_vec(a.scene()).unwrap())
                .unwrap()
                .0,
        )
        .unwrap();
        let c = recolor([0.2, 0.3, 0.4]);
        a.apply(0, std::slice::from_ref(&c), false).unwrap();
        b.apply(0, &[c], false).unwrap();
        assert_eq!(a.scene(), b.scene());
    }
    #[test]
    fn hierarchy_cycles_and_missing_parents_are_atomic() {
        let mut e = Engine::default();
        let child = Uuid::from_u128(2);
        e.apply(0, &[spawn(child, Some(STARTER_CUBE))], false)
            .unwrap();
        let before = e.scene().clone();
        assert!(
            e.apply(
                1,
                &[Command::SetParent {
                    id: STARTER_CUBE,
                    parent: Some(child)
                }],
                false
            )
            .is_err()
        );
        assert!(
            e.apply(
                1,
                &[Command::SetParent {
                    id: child,
                    parent: Some(Uuid::nil())
                }],
                false
            )
            .is_err()
        );
        assert_eq!(e.scene(), &before);
    }
    #[test]
    fn parent_world_transform_and_visibility_are_inherited() {
        let mut e = Engine::default();
        let child = Uuid::from_u128(2);
        e.apply(
            0,
            &[
                spawn(child, Some(STARTER_CUBE)),
                Command::SetTransform {
                    id: STARTER_CUBE,
                    transform: Transform {
                        position: [3., 2., 1.],
                        ..Transform::default()
                    },
                },
            ],
            false,
        )
        .unwrap();
        assert_eq!(
            e.scene()
                .world_matrix(child)
                .unwrap()
                .transform_point3(Vec3::ZERO),
            Vec3::new(3., 2., 1.)
        );
        e.apply(
            1,
            &[Command::SetVisible {
                id: STARTER_CUBE,
                visible: false,
            }],
            false,
        )
        .unwrap();
        assert!(!e.scene().is_visible(child));
    }
    #[test]
    fn subtree_duplicate_dry_run_is_stable_and_delete_is_reversible() {
        let mut e = Engine::default();
        let child = Uuid::from_u128(2);
        let copy = Uuid::from_u128(3);
        e.apply(0, &[spawn(child, Some(STARTER_CUBE))], false)
            .unwrap();
        let cmd = Command::Duplicate {
            id: STARTER_CUBE,
            new_id: copy,
        };
        let preview = e.apply(1, std::slice::from_ref(&cmd), true).unwrap();
        let actual = e.apply(1, &[cmd], false).unwrap();
        assert_eq!(preview, actual);
        assert_eq!(actual.entities.len(), 4);
        e.apply(2, &[Command::Delete { id: STARTER_CUBE }], false)
            .unwrap();
        assert_eq!(e.scene().entities.len(), 2);
        e.undo(3).unwrap();
        assert_eq!(e.scene().entities.len(), 4);
    }
    #[test]
    fn legacy_schema_migrates_without_changing_input() {
        let scene = Scene::default();
        let mut value = serde_json::to_value(&scene).unwrap();
        value["schema_version"] = 1.into();
        value.as_object_mut().unwrap().remove("project_id");
        let entities = value.as_object_mut().unwrap().remove("entities").unwrap();
        value["cubes"] = entities;
        for entity in value["cubes"].as_object_mut().unwrap().values_mut() {
            let c = entity
                .as_object_mut()
                .unwrap()
                .remove("components")
                .unwrap();
            entity["transform"] = c["transform"].clone();
            entity["color"] = c["mesh_renderer"]["color"].clone();
            for key in ["kind", "parent", "visible"] {
                entity.as_object_mut().unwrap().remove(key);
            }
        }
        let bytes = serde_json::to_vec(&value).unwrap();
        let (a, migrated) = Scene::from_json(&bytes).unwrap();
        let (b, _) = Scene::from_json(&bytes).unwrap();
        assert!(migrated);
        assert_eq!(a.schema_version, SCHEMA_VERSION);
        assert_eq!(a, b);
        assert!(Scene::from_json(br#"{"schema_version":999}"#).is_err());
    }
    #[test]
    fn identity_and_deep_hierarchy_are_validated() {
        let mut scene = Scene::default();
        scene.entities.get_mut(&STARTER_CUBE).unwrap().id = Uuid::nil();
        assert!(scene.validate().is_err());
        let mut e = Engine::default();
        let mut cmds = Vec::new();
        let mut parent = STARTER_CUBE;
        for i in 2..=130 {
            let id = Uuid::from_u128(i);
            cmds.push(spawn(id, Some(parent)));
            parent = id;
        }
        assert!(e.apply(0, &cmds, false).is_err());
        assert_eq!(e.scene().entities.len(), 1);
    }
    #[test]
    fn components_are_typed_atomic_and_undoable() {
        let mut e = Engine::default();
        e.apply(
            0,
            &[Command::SetComponent {
                id: STARTER_CUBE,
                component: Component::Motion(Motion {
                    input_speed: 4.,
                    ..Default::default()
                }),
            }],
            false,
        )
        .unwrap();
        assert!(e.scene().entities[&STARTER_CUBE].motion.is_some());
        let before = e.scene().clone();
        assert!(
            e.apply(
                1,
                &[
                    Command::RemoveComponent {
                        id: STARTER_CUBE,
                        component_type: ComponentType::Motion
                    },
                    Command::RemoveComponent {
                        id: STARTER_CUBE,
                        component_type: ComponentType::Transform
                    }
                ],
                false
            )
            .is_err()
        );
        assert_eq!(e.scene(), &before);
        e.undo(1).unwrap();
        assert!(e.scene().entities[&STARTER_CUBE].motion.is_none());
    }
    #[test]
    fn component_validation_and_schema2_migration() {
        let old = include_bytes!("../../../examples/primitive-study.scene.json");
        let (s, m) = Scene::from_json(old).unwrap();
        assert!(m);
        assert!(s.entities[&STARTER_CUBE].mesh_renderer.is_some());
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        let mut e = Engine::new(s).unwrap();
        assert!(
            e.apply(
                0,
                &[Command::SetComponent {
                    id: STARTER_CUBE,
                    component: Component::Motion(Motion {
                        input_speed: -1.,
                        ..Default::default()
                    })
                }],
                false
            )
            .is_err()
        );
        assert_eq!(component_registry().as_array().unwrap().len(), 10);
    }
    #[test]
    fn primary_camera_uses_world_transform() {
        let mut s = Scene::default();
        let e = s.entities.get_mut(&STARTER_CUBE).unwrap();
        e.transform.position = [2., 3., 9.];
        e.camera = Some(SceneCamera {
            primary: true,
            fov_degrees: 60.,
        });
        let view = s.game_view().unwrap();
        assert_eq!(view.camera.target, [2., 3., -1.]);
        assert_eq!(view.camera.fov_degrees, 60.);
        assert_ne!(s.camera, view.camera);
    }
}
