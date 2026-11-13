//! Bounded, deterministic gameplay scripts. No filesystem, network or dynamic module access.
use anyhow::{Context, Result, ensure};
use rhai::{AST, Dynamic, Engine, Scope};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use torutgen_assets::AssetLibrary;
use uuid::Uuid;
#[derive(Debug, serde::Serialize)]
pub struct ScriptDiagnostic {
    pub code: &'static str,
    pub script: Option<Uuid>,
    pub entity: Option<Uuid>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub message: String,
}
impl std::fmt::Display for ScriptDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for ScriptDiagnostic {}
fn diagnostic(
    code: &'static str,
    script: Option<Uuid>,
    entity: Option<Uuid>,
    position: rhai::Position,
    message: String,
) -> anyhow::Error {
    ScriptDiagnostic {
        code,
        script,
        entity,
        line: position.line(),
        column: position.position(),
        message,
    }
    .into()
}
pub fn engine() -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(30_000)
        .set_max_call_levels(24)
        .set_max_variables(128)
        .set_max_functions(64)
        .set_max_modules(1)
        .set_max_expr_depths(32, 32)
        .set_max_string_size(8192)
        .set_max_array_size(512)
        .set_max_map_size(128)
        .set_max_strings_interned(128)
        .set_fail_on_invalid_map_property(true);
    e.set_module_resolver(rhai::module_resolvers::DummyModuleResolver::new());
    for symbol in ["import", "export", "eval"] {
        e.disable_symbol(symbol);
    }
    e.on_print(|_| {});
    e.on_debug(|_, _, _| {});
    e
}
pub fn validate_script(source: &str) -> Result<()> {
    ensure!(source.len() <= 128 * 1024, "SCRIPT_LIMIT: source");
    let ast = engine()
        .compile(source)
        .map_err(|e| diagnostic("SCRIPT_COMPILE", None, None, e.position(), e.to_string()))?;
    ensure!(
        ast.iter_functions()
            .any(|f| f.name == "tick" && f.params.len() == 1),
        "SCRIPT_API: define fn tick(ctx)"
    );
    Ok(())
}
pub struct Scripts {
    engine: Engine,
    compiled: BTreeMap<Uuid, AST>,
}
impl Default for Scripts {
    fn default() -> Self {
        Self {
            engine: engine(),
            compiled: BTreeMap::new(),
        }
    }
}
impl Scripts {
    pub fn new(assets: &AssetLibrary) -> Result<Self> {
        let mut s = Self::default();
        for (id, source) in &assets.scripts {
            validate_script(source)?;
            let ast = s.engine.compile(source.as_str()).map_err(|e| {
                diagnostic(
                    "SCRIPT_COMPILE",
                    Some(*id),
                    None,
                    e.position(),
                    e.to_string(),
                )
            })?;
            s.compiled.insert(*id, ast);
        }
        Ok(s)
    }
    pub fn tick(&self, script: Uuid, context: &Value) -> Result<Output> {
        let ast = self.compiled.get(&script).context("SCRIPT_NOT_LOADED")?;
        ensure!(
            serde_json::to_vec(context)?.len() <= 256 * 1024,
            "SCRIPT_LIMIT: context exceeds 256 KiB; reduce tagged actor data"
        );
        let arg = rhai::serde::to_dynamic(context)?;
        let result = self
            .engine
            .call_fn::<Dynamic>(&mut Scope::new(), ast, "tick", (arg,))
            .map_err(|e| {
                diagnostic(
                    "SCRIPT_RUNTIME",
                    Some(script),
                    context["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()),
                    e.position(),
                    e.to_string(),
                )
            })?;
        let value: Value = rhai::serde::from_dynamic(&result)?;
        torutgen_core::validate_data(&value)?;
        let out: Output = serde_json::from_value(value)
            .context("SCRIPT_OUTPUT: expected {state?, actions:[]}")?;
        ensure!(out.actions.len() <= 128, "SCRIPT_LIMIT: action count");
        Ok(out)
    }
}
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub state: Option<Map<String, Value>>,
    pub actions: Vec<Action>,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    Move {
        delta: [f32; 3],
    },
    Position {
        value: [f32; 3],
    },
    Rotate {
        degrees: [f32; 3],
    },
    Velocity {
        value: [f32; 3],
    },
    Despawn {
        #[serde(default)]
        id: Option<Uuid>,
    },
    Game {
        values: Map<String, Value>,
    },
    Emit {
        topic: String,
        #[serde(default)]
        data: Value,
    },
    Sound {
        asset: Uuid,
    },
    Color {
        value: [f32; 3],
    },
    Visible {
        value: bool,
    },
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_loop_and_no_import_or_eval() {
        let mut a = AssetLibrary::default();
        let id = Uuid::new_v4();
        a.scripts
            .insert(id, std::sync::Arc::new("fn tick(ctx){loop{}}".into()));
        let s = Scripts::new(&a).unwrap();
        assert!(
            s.tick(id, &serde_json::json!({}))
                .unwrap_err()
                .to_string()
                .contains("operations")
        );
        assert!(validate_script("import \"outside\"; fn tick(ctx){#{}} ").is_err());
        assert!(validate_script("fn tick(ctx){eval(\"1\")}").is_err());
    }
    #[test]
    fn output_schema_rejects_unknown_actions() {
        let mut a = AssetLibrary::default();
        let id = Uuid::new_v4();
        a.scripts.insert(
            id,
            std::sync::Arc::new(
                "fn tick(ctx){#{actions:[#{op:\"shell\",command:\"bad\"}]}}".into(),
            ),
        );
        assert!(
            Scripts::new(&a)
                .unwrap()
                .tick(id, &serde_json::json!({}))
                .is_err()
        );
    }
}
