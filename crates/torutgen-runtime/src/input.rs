use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
/// Keep a quick press/release until at least one simulation tick samples it.
#[derive(Default)]
pub struct InputBuffer {
    held: BTreeSet<InputKey>,
    pending: BTreeSet<InputKey>,
}
impl InputBuffer {
    pub fn press(&mut self, key: InputKey) {
        self.held.insert(key);
        self.pending.insert(key);
    }
    pub fn release(&mut self, key: &InputKey) {
        self.held.remove(key);
    }
    pub fn sample(&self, map: &InputMap) -> InputState {
        let keys = self.held.union(&self.pending).copied().collect();
        map.evaluate(&keys)
    }
    pub fn consume_tick(&mut self) {
        self.pending.clear();
    }
    pub fn clear(&mut self) {
        self.held.clear();
        self.pending.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputKey {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Space,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ShiftLeft,
    ShiftRight,
    ControlLeft,
    ControlRight,
}
impl InputKey {
    pub fn from_physical_name(name: &str) -> Option<Self> {
        Some(match name {
            "KeyA" => Self::A,
            "KeyB" => Self::B,
            "KeyC" => Self::C,
            "KeyD" => Self::D,
            "KeyE" => Self::E,
            "KeyF" => Self::F,
            "KeyG" => Self::G,
            "KeyH" => Self::H,
            "KeyI" => Self::I,
            "KeyJ" => Self::J,
            "KeyK" => Self::K,
            "KeyL" => Self::L,
            "KeyM" => Self::M,
            "KeyN" => Self::N,
            "KeyO" => Self::O,
            "KeyP" => Self::P,
            "KeyQ" => Self::Q,
            "KeyR" => Self::R,
            "KeyS" => Self::S,
            "KeyT" => Self::T,
            "KeyU" => Self::U,
            "KeyV" => Self::V,
            "KeyW" => Self::W,
            "KeyX" => Self::X,
            "KeyY" => Self::Y,
            "KeyZ" => Self::Z,
            "Space" => Self::Space,
            "ArrowUp" => Self::ArrowUp,
            "ArrowDown" => Self::ArrowDown,
            "ArrowLeft" => Self::ArrowLeft,
            "ArrowRight" => Self::ArrowRight,
            "ShiftLeft" => Self::ShiftLeft,
            "ShiftRight" => Self::ShiftRight,
            "ControlLeft" => Self::ControlLeft,
            "ControlRight" => Self::ControlRight,
            _ => return None,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    MoveX,
    MoveY,
    MoveZ,
    Jump,
    Interact,
    Restart,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub key: InputKey,
    pub axis: Axis,
    pub scale: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputMap {
    pub bindings: Vec<Binding>,
}
impl Default for InputMap {
    fn default() -> Self {
        Self {
            bindings: vec![
                Binding {
                    key: InputKey::Space,
                    axis: Axis::Jump,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::F,
                    axis: Axis::Interact,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::R,
                    axis: Axis::Restart,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::D,
                    axis: Axis::MoveX,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::A,
                    axis: Axis::MoveX,
                    scale: -1.,
                },
                Binding {
                    key: InputKey::E,
                    axis: Axis::MoveY,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::Q,
                    axis: Axis::MoveY,
                    scale: -1.,
                },
                Binding {
                    key: InputKey::S,
                    axis: Axis::MoveZ,
                    scale: 1.,
                },
                Binding {
                    key: InputKey::W,
                    axis: Axis::MoveZ,
                    scale: -1.,
                },
            ],
        }
    }
}
impl InputMap {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.bindings.len() <= 64,
            "INVALID_INPUT: at most 64 bindings"
        );
        let mut seen = BTreeSet::new();
        for b in &self.bindings {
            ensure!(
                b.scale.is_finite() && b.scale.abs() <= 1.,
                "INVALID_INPUT: binding scale outside -1..1"
            );
            ensure!(
                seen.insert((b.key, format!("{:?}", b.axis))),
                "INVALID_INPUT: duplicate key/axis binding"
            );
        }
        Ok(())
    }
    pub fn evaluate(&self, pressed: &BTreeSet<InputKey>) -> InputState {
        let mut s = InputState::default();
        for b in &self.bindings {
            if pressed.contains(&b.key) {
                match b.axis {
                    Axis::MoveX => s.move_x += b.scale,
                    Axis::MoveY => s.move_y += b.scale,
                    Axis::MoveZ => s.move_z += b.scale,
                    Axis::Jump => s.jump = true,
                    Axis::Interact => s.interact = true,
                    Axis::Restart => s.restart = true,
                }
            }
        }
        s.clamped()
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct InputState {
    pub move_x: f32,
    pub move_y: f32,
    pub move_z: f32,
    pub jump: bool,
    pub interact: bool,
    pub restart: bool,
}
impl InputState {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            [self.move_x, self.move_y, self.move_z]
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 1.),
            "INVALID_INPUT: axes must be finite within -1..1"
        );
        Ok(())
    }
    pub fn clamped(self) -> Self {
        Self {
            move_x: self.move_x.clamp(-1., 1.),
            move_y: self.move_y.clamp(-1., 1.),
            move_z: self.move_z.clamp(-1., 1.),
            jump: self.jump,
            interact: self.interact,
            restart: self.restart,
        }
    }
    pub fn combined(self, other: Self) -> Self {
        Self {
            move_x: self.move_x + other.move_x,
            move_y: self.move_y + other.move_y,
            move_z: self.move_z + other.move_z,
            jump: self.jump || other.jump,
            interact: self.interact || other.interact,
            restart: self.restart || other.restart,
        }
        .clamped()
    }
}
