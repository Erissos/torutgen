//! Serializable gameplay contracts, shared by the editor, AI and standalone player.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use uuid::Uuid;
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyMode {
    #[default]
    Fixed,
    Dynamic,
    Kinematic,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RigidBody {
    pub mode: BodyMode,
    pub gravity_scale: f32,
    pub lock_rotation: bool,
    pub ccd: bool,
}
impl Default for RigidBody {
    fn default() -> Self {
        Self {
            mode: BodyMode::Fixed,
            gravity_scale: 1.,
            lock_rotation: false,
            ccd: true,
        }
    }
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColliderShape {
    #[default]
    Box,
    Sphere,
    Capsule,
    Mesh,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Collider {
    pub shape: ColliderShape,
    pub half_extents: [f32; 3],
    pub radius: f32,
    pub half_height: f32,
    pub offset: [f32; 3],
    pub sensor: bool,
    pub friction: f32,
    pub restitution: f32,
    pub layer: u32,
    pub mask: u32,
}
impl Default for Collider {
    fn default() -> Self {
        Self {
            shape: ColliderShape::Box,
            half_extents: [1.; 3],
            radius: 0.5,
            half_height: 0.5,
            offset: [0.; 3],
            sensor: false,
            friction: 0.7,
            restitution: 0.,
            layer: 1,
            mask: u32::MAX,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Character {
    pub speed: f32,
    pub jump_speed: f32,
    pub gravity: f32,
    pub max_slope_degrees: f32,
    pub step_height: f32,
}
impl Default for Character {
    fn default() -> Self {
        Self {
            speed: 5.,
            jump_speed: 7.,
            gravity: 18.,
            max_slope_degrees: 45.,
            step_height: 0.25,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Behavior {
    pub script: Uuid,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub parameters: Map<String, Value>,
}
fn enabled() -> bool {
    true
}
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UserData {
    pub tags: Vec<String>,
    pub values: Map<String, Value>,
}
pub fn validate_data(value: &Value) -> Result<()> {
    fn visit(v: &Value, depth: usize, nodes: &mut usize) -> Result<()> {
        *nodes += 1;
        ensure!(depth <= 12 && *nodes <= 4096, "DATA_LIMIT: depth/nodes");
        match v {
            Value::String(s) => ensure!(s.len() <= 4096, "DATA_LIMIT: string"),
            Value::Array(a) => {
                ensure!(a.len() <= 256, "DATA_LIMIT: array");
                for v in a {
                    visit(v, depth + 1, nodes)?;
                }
            }
            Value::Object(o) => {
                ensure!(o.len() <= 128, "DATA_LIMIT: map");
                for (k, v) in o {
                    ensure!(k.len() <= 128, "DATA_LIMIT: key");
                    visit(v, depth + 1, nodes)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    visit(value, 0, &mut 0)?;
    ensure!(
        serde_json::to_vec(value)?.len() <= 64 * 1024,
        "DATA_LIMIT: serialized size"
    );
    Ok(())
}
pub fn validate(
    body: Option<&RigidBody>,
    collider: Option<&Collider>,
    character: Option<&Character>,
    behavior: Option<&Behavior>,
    data: Option<&UserData>,
) -> Result<()> {
    if let Some(b) = body {
        ensure!(
            b.gravity_scale.is_finite() && (-10.0..=10.).contains(&b.gravity_scale),
            "PHYSICS_COMPONENT: gravity_scale"
        );
    }
    if let Some(c) = collider {
        ensure!(
            c.half_extents
                .iter()
                .all(|v| v.is_finite() && (0.001..=10000.).contains(v))
                && c.radius.is_finite()
                && (0.001..=10000.).contains(&c.radius)
                && c.half_height.is_finite()
                && (0.001..=10000.).contains(&c.half_height)
                && c.offset.iter().all(|v| v.is_finite() && v.abs() <= 10000.),
            "PHYSICS_COMPONENT: dimensions"
        );
        ensure!(
            (0.0..=10.).contains(&c.friction)
                && (0.0..=1.).contains(&c.restitution)
                && c.layer != 0,
            "PHYSICS_COMPONENT: material/layer"
        );
        ensure!(
            c.shape != ColliderShape::Mesh || body.is_none_or(|b| b.mode == BodyMode::Fixed),
            "PHYSICS_COMPONENT: mesh collider must be fixed"
        );
    }
    if let Some(c) = character {
        ensure!(
            body.is_some_and(|b| b.mode == BodyMode::Kinematic)
                && collider.is_some_and(|c| !c.sensor && c.shape != ColliderShape::Mesh),
            "CHARACTER_COMPONENT: requires kinematic body and solid primitive collider"
        );
        ensure!(
            (0.0..=100.).contains(&c.speed)
                && (0.0..=100.).contains(&c.jump_speed)
                && (0.1..=100.).contains(&c.gravity)
                && (1.0..=85.).contains(&c.max_slope_degrees)
                && (0.0..=2.).contains(&c.step_height),
            "CHARACTER_COMPONENT: invalid parameter"
        );
    }
    if let Some(b) = behavior {
        ensure!(!b.script.is_nil(), "BEHAVIOR_COMPONENT: script UUID");
        validate_data(&Value::Object(b.parameters.clone()))?;
    }
    if let Some(d) = data {
        ensure!(
            d.tags.len() <= 32 && d.tags.iter().all(|s| !s.is_empty() && s.len() <= 64),
            "USER_DATA: tags"
        );
        validate_data(&Value::Object(d.values.clone()))?;
    }
    Ok(())
}
pub fn registry() -> Vec<Value> {
    use serde_json::json;
    let number = |min: f32, max: f32| json!({"type":"number","minimum":min,"maximum":max});
    let vector = |min: f32, max: f32| json!({"type":"array","minItems":3,"maxItems":3,"items":number(min,max)});
    let item = |name: &str, default: Value, properties: Value| json!({"type":name,"required":false,"default":default,"schema":{"type":"object","additionalProperties":false,"properties":properties}});
    vec![
        item(
            "rigid_body",
            json!(RigidBody::default()),
            json!({"mode":{"enum":["fixed","dynamic","kinematic"]},"gravity_scale":number(-10.,10.),"lock_rotation":{"type":"boolean"},"ccd":{"type":"boolean"}}),
        ),
        item(
            "collider",
            json!(Collider::default()),
            json!({"shape":{"enum":["box","sphere","capsule","mesh"]},"half_extents":vector(0.001,10000.),"radius":number(0.001,10000.),"half_height":number(0.001,10000.),"offset":vector(-10000.,10000.),"sensor":{"type":"boolean"},"friction":number(0.,10.),"restitution":number(0.,1.),"layer":{"type":"integer","minimum":1,"maximum":u32::MAX},"mask":{"type":"integer","minimum":0,"maximum":u32::MAX}}),
        ),
        item(
            "character",
            json!(Character::default()),
            json!({"speed":number(0.,100.),"jump_speed":number(0.,100.),"gravity":number(0.1,100.),"max_slope_degrees":number(1.,85.),"step_height":number(0.,2.)}),
        ),
        item(
            "behavior",
            json!({"script":Uuid::nil(),"enabled":true,"parameters":{}}),
            json!({"script":{"type":"string","format":"uuid"},"enabled":{"type":"boolean"},"parameters":{"type":"object"}}),
        ),
        item(
            "user_data",
            json!(UserData::default()),
            json!({"tags":{"type":"array","maxItems":32,"items":{"type":"string","maxLength":64}},"values":{"type":"object"}}),
        ),
    ]
}
