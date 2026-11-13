//! Registered, typed scene components. No duplicated legacy kind/color state.
use super::{EntityKind, Transform, default_color, validate_color};
use crate::{Behavior, Character, Collider, RigidBody, UserData};
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentType {
    Transform,
    MeshRenderer,
    Camera,
    DirectionalLight,
    Motion,
    RigidBody,
    Collider,
    Character,
    Behavior,
    UserData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MeshRenderer {
    pub primitive: EntityKind,
    pub color: [f32; 3],
    pub asset: Option<uuid::Uuid>,
    pub metallic: Option<f32>,
    pub roughness: Option<f32>,
}
impl Default for MeshRenderer {
    fn default() -> Self {
        Self {
            primitive: EntityKind::Cube,
            color: default_color(),
            asset: None,
            metallic: None,
            roughness: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SceneCamera {
    pub primary: bool,
    pub fov_degrees: f32,
}
impl Default for SceneCamera {
    fn default() -> Self {
        Self {
            primary: false,
            fov_degrees: 45.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DirectionalLight {
    pub direction: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
}
impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            direction: [-0.4, 0.9, 0.6],
            color: [1.; 3],
            intensity: 1.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub linear_velocity: [f32; 3],
    pub angular_velocity_degrees: [f32; 3],
    pub input_speed: f32,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            linear_velocity: [0.; 3],
            angular_velocity_degrees: [0.; 3],
            input_speed: 0.,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[derive(Default)]
pub struct Components {
    pub transform: Transform,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh_renderer: Option<MeshRenderer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<SceneCamera>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directional_light: Option<DirectionalLight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rigid_body: Option<RigidBody>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider: Option<Collider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<Character>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behavior: Option<Behavior>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_data: Option<UserData>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Component {
    Transform(Transform),
    MeshRenderer(MeshRenderer),
    Camera(SceneCamera),
    DirectionalLight(DirectionalLight),
    Motion(Motion),
    RigidBody(RigidBody),
    Collider(Collider),
    Character(Character),
    Behavior(Behavior),
    UserData(UserData),
}
impl Components {
    pub fn from_primitive(primitive: EntityKind, transform: Transform, color: [f32; 3]) -> Self {
        Self {
            transform,
            mesh_renderer: (primitive != EntityKind::Empty).then_some(MeshRenderer {
                primitive,
                color,
                asset: None,
                metallic: None,
                roughness: None,
            }),
            ..Default::default()
        }
    }
    pub fn has(&self, kind: ComponentType) -> bool {
        match kind {
            ComponentType::Transform => true,
            ComponentType::MeshRenderer => self.mesh_renderer.is_some(),
            ComponentType::Camera => self.camera.is_some(),
            ComponentType::DirectionalLight => self.directional_light.is_some(),
            ComponentType::RigidBody => self.rigid_body.is_some(),
            ComponentType::Collider => self.collider.is_some(),
            ComponentType::Character => self.character.is_some(),
            ComponentType::Behavior => self.behavior.is_some(),
            ComponentType::UserData => self.user_data.is_some(),
            ComponentType::Motion => self.motion.is_some(),
        }
    }
    pub fn set(&mut self, component: Component) {
        match component {
            Component::Transform(v) => self.transform = v,
            Component::MeshRenderer(v) => self.mesh_renderer = Some(v),
            Component::Camera(v) => self.camera = Some(v),
            Component::DirectionalLight(v) => self.directional_light = Some(v),
            Component::RigidBody(v) => self.rigid_body = Some(v),
            Component::Collider(v) => self.collider = Some(v),
            Component::Character(v) => self.character = Some(v),
            Component::Behavior(v) => self.behavior = Some(v),
            Component::UserData(v) => self.user_data = Some(v),
            Component::Motion(v) => self.motion = Some(v),
        }
    }
    pub fn remove(&mut self, kind: ComponentType) -> Result<()> {
        ensure!(self.has(kind), "COMPONENT_NOT_FOUND: {kind:?}");
        match kind {
            ComponentType::Transform => bail!("REQUIRED_COMPONENT: transform cannot be removed"),
            ComponentType::MeshRenderer => self.mesh_renderer = None,
            ComponentType::Camera => self.camera = None,
            ComponentType::DirectionalLight => self.directional_light = None,
            ComponentType::RigidBody => self.rigid_body = None,
            ComponentType::Collider => self.collider = None,
            ComponentType::Character => self.character = None,
            ComponentType::Behavior => self.behavior = None,
            ComponentType::UserData => self.user_data = None,
            ComponentType::Motion => self.motion = None,
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        crate::game_components::validate(
            self.rigid_body.as_ref(),
            self.collider.as_ref(),
            self.character.as_ref(),
            self.behavior.as_ref(),
            self.user_data.as_ref(),
        )?;
        if let Some(mesh) = &self.mesh_renderer {
            ensure!(
                [mesh.metallic, mesh.roughness]
                    .into_iter()
                    .flatten()
                    .all(|v| v.is_finite() && (0.0..=1.).contains(&v)),
                "INVALID_COMPONENT: metallic/roughness outside 0..1"
            );
            ensure!(
                mesh.primitive != EntityKind::Empty,
                "INVALID_COMPONENT: mesh_renderer cannot use empty primitive"
            );
            validate_color(mesh.color)?;
        }
        if let Some(camera) = &self.camera {
            ensure!(
                camera.fov_degrees.is_finite() && (1.0..=175.).contains(&camera.fov_degrees),
                "INVALID_COMPONENT: camera fov outside 1..175"
            );
        }
        if let Some(light) = &self.directional_light {
            validate_color(light.color)?;
            let d = glam::Vec3::from_array(light.direction);
            ensure!(
                d.is_finite() && d.abs().max_element() <= 1e6 && d.length_squared() > 0.000001,
                "INVALID_COMPONENT: light direction must be bounded, finite and nonzero"
            );
            ensure!(
                light.intensity.is_finite() && (0.0..=100.).contains(&light.intensity),
                "INVALID_COMPONENT: intensity outside 0..100"
            );
        }
        if let Some(motion) = &self.motion {
            ensure!(
                motion
                    .linear_velocity
                    .iter()
                    .chain(&motion.angular_velocity_degrees)
                    .all(|v| v.is_finite() && v.abs() <= 10_000.),
                "INVALID_COMPONENT: motion velocity must be finite within +/-10000"
            );
            ensure!(
                motion.input_speed.is_finite() && (0.0..=1000.).contains(&motion.input_speed),
                "INVALID_COMPONENT: input_speed outside 0..1000"
            );
        }
        Ok(())
    }
}

/// Also used directly by the command-tool schema, so discovery and mutation agree.
pub fn registry() -> Value {
    let vector = |lo: f32, hi: f32| json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"number","minimum":lo,"maximum":hi}});
    let object = |p: Value| json!({"type":"object","additionalProperties":false,"properties":p});
    let mut entries = json!([
        {"type":"transform","required":true,"default":Transform::default(),"schema":object(json!({"position":vector(-1e6,1e6),"rotation_degrees":vector(-1e6,1e6),"scale":vector(0.0001,1e6)}))},
        {"type":"mesh_renderer","required":false,"default":MeshRenderer::default(),"schema":object(json!({"primitive":{"enum":["cube","sphere","plane"]},"color":vector(0.,1.),"metallic":{"type":["number","null"],"minimum":0,"maximum":1},"roughness":{"type":["number","null"],"minimum":0,"maximum":1},"asset":{"type":["string","null"],"format":"uuid"}}))},
        {"type":"camera","required":false,"default":SceneCamera::default(),"schema":object(json!({"primary":{"type":"boolean"},"fov_degrees":{"type":"number","minimum":1,"maximum":175}}))},
        {"type":"directional_light","required":false,"default":DirectionalLight::default(),"schema":object(json!({"direction":vector(-1e6,1e6),"color":vector(0.,1.),"intensity":{"type":"number","minimum":0,"maximum":100}}))},
        {"type":"motion","required":false,"default":Motion::default(),"schema":object(json!({"linear_velocity":vector(-10000.,10000.),"angular_velocity_degrees":vector(-10000.,10000.),"input_speed":{"type":"number","minimum":0,"maximum":1000}}))}
    ]);
    entries
        .as_array_mut()
        .unwrap()
        .extend(crate::game_components::registry());
    entries
}
