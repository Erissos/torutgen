use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
pub fn tools() -> Value {
    let vector = json!({"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3});
    let id = json!({"type":"string","format":"uuid"});
    let transform = json!({"type":"object","additionalProperties":false,"properties":{"position":vector,"rotation_degrees":vector,"scale":vector}});
    let camera = json!({"type":"object","additionalProperties":false,"properties":{"yaw_degrees":{"type":"number"},"pitch_degrees":{"type":"number"},"distance":{"type":"number"},"target":vector,"fov_degrees":{"type":"number"}}});
    let mut commands = Vec::new();
    let component_variants:Vec<_>=torutgen_core::component_registry().as_array().unwrap().iter().map(|c|json!({"type":"object","additionalProperties":false,"properties":{"type":{"const":c["type"]},"data":c["schema"]},"required":["type","data"]})).collect();
    for (name, properties, required) in [
        (
            "spawn_cube",
            json!({"id":id,"name":{"type":"string"},"transform":transform,"color":vector}),
            vec!["op", "id", "name", "color"],
        ),
        (
            "spawn_entity",
            json!({"id":id,"name":{"type":"string"},"kind":{"enum":["empty","cube","sphere","plane"]},"parent":{"type":["string","null"],"format":"uuid"},"transform":transform,"color":vector}),
            vec!["op", "id", "name"],
        ),
        (
            "set_transform",
            json!({"id":id,"transform":transform}),
            vec!["op", "id", "transform"],
        ),
        (
            "set_color",
            json!({"id":id,"color":vector}),
            vec!["op", "id", "color"],
        ),
        (
            "rename",
            json!({"id":id,"name":{"type":"string"}}),
            vec!["op", "id", "name"],
        ),
        (
            "configure_physics",
            json!({"ids":{"type":"array","items":id,"minItems":1,"maxItems":1024},"preset":{"enum":["static","dynamic","character"]}}),
            vec!["op", "ids", "preset"],
        ),
        (
            "reparent",
            json!({"ids":{"type":"array","items":id,"minItems":1,"maxItems":1024},"parent":{"type":["string","null"],"format":"uuid"},"keep_world":{"type":"boolean"}}),
            vec!["op", "ids", "parent"],
        ),
        (
            "set_parent",
            json!({"id":id,"parent":{"type":["string","null"],"format":"uuid"}}),
            vec!["op", "id", "parent"],
        ),
        (
            "set_visible",
            json!({"id":id,"visible":{"type":"boolean"}}),
            vec!["op", "id", "visible"],
        ),
        (
            "duplicate",
            json!({"id":id,"new_id":id}),
            vec!["op", "id", "new_id"],
        ),
        ("delete", json!({"id":id}), vec!["op", "id"]),
        ("set_camera", json!({"camera":camera}), vec!["op", "camera"]),
        (
            "set_background",
            json!({"color":vector}),
            vec!["op", "color"],
        ),
        (
            "set_component",
            json!({"id":id,"component":{"oneOf":component_variants}}),
            vec!["op", "id", "component"],
        ),
        (
            "remove_component",
            json!({"id":id,"component_type":{"enum":["transform","mesh_renderer","camera","directional_light","motion","rigid_body","collider","character","behavior","user_data"]}}),
            vec!["op", "id", "component_type"],
        ),
    ] {
        let mut p = properties.as_object().unwrap().clone();
        p.insert("op".into(), json!({"const":name}));
        commands.push(json!({"type":"object","additionalProperties":false,"properties":p,"required":required}));
    }
    let empty = json!({"type":"object","properties":{},"additionalProperties":false});
    let project = json!({"type":"object","additionalProperties":false,"properties":{"project_id":id},"required":["project_id"]});
    let revision = json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0}},"required":["project_id","base_revision"]});
    let file = json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"filename":{"type":"string","maxLength":128}},"required":["project_id","filename"]});
    let session = json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"session_id":id},"required":["project_id","session_id"]});
    let mut entries = vec![
        (
            "script_create",
            "Compile and create a new project behavior under assets/*.rhai, then add its immutable asset record. Existing files are never replaced. Source is bounded UTF-8 Rhai with fn tick(ctx); scene_save persists the catalog.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"filename":{"type":"string","maxLength":512},"name":{"type":"string","maxLength":256},"source":{"type":"string","maxLength":131072},"license":{"type":"object","additionalProperties":false,"properties":{"identifier":{"type":"string","maxLength":128},"attribution":{"type":"string","maxLength":4096},"source_url":{"type":"string","maxLength":2048}},"required":["identifier","attribution","source_url"]}},"required":["project_id","base_revision","filename","name","source","license"]}),
        ),
        (
            "scene_context",
            "Read focused entity context: components, parents/children, world transform/bounds, referenced assets and component schemas. Bounded to 32 entities; inspect this revision before editing.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"ids":{"type":"array","minItems":1,"maxItems":32,"items":id}},"required":["project_id","ids"]}),
        ),
        (
            "runtime_replay",
            "Export bounded fixed-tick input recording, source hash and final game-state hash for reproducible tests.",
            session.clone(),
        ),
        (
            "runtime_verify_replay",
            "Replay recorded inputs in an isolated world. Reject source/hash mismatches and divergent outcomes; leaves current runtime/source unchanged.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"replay":{"type":"object"}},"required":["project_id","replay"]}),
        ),
        (
            "script_update",
            "Compile before saving a script source and reimporting it. Rejects external source changes using expected_source_sha256. Stop Play first; scene_save persists catalog. Undo restores the previous compiled behavior; it does not overwrite the edited source file.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"asset_id":id,"expected_source_sha256":{"type":"string","maxLength":64},"source":{"type":"string","maxLength":131072}},"required":["project_id","base_revision","asset_id","expected_source_sha256","source"]}),
        ),
        (
            "project_build",
            "Export an independent playable Windows game into a fresh directory: player, scene, compiled assets, SHA256 manifest and licenses. Requires matching revision and stopped runtime.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"name":{"type":"string","maxLength":64}},"required":["project_id","base_revision","name"]}),
        ),
        (
            "scene_diff",
            "Compare a retained source revision with the current scene. History is bounded to this live session.",
            revision.clone(),
        ),
        (
            "scene_query",
            "Page entities, optionally filtered by case-insensitive name substring and user-data tag. Use instead of transferring a full large scene.",
            json!({"type":"object","additionalProperties":false,"properties":{"offset":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":200},"name":{"type":"string","maxLength":256},"tag":{"type":"string","maxLength":64}}}),
        ),
        (
            "script_validate",
            "Compile a bounded Rhai behavior; errors include line/column. No source writes or runtime effects.",
            json!({"type":"object","additionalProperties":false,"properties":{"source":{"type":"string","maxLength":131072}},"required":["source"]}),
        ),
        (
            "asset_remove",
            "Remove an unused catalog entry in one undo transaction. Immutable artifacts remain for history; referenced models/scripts cannot be removed.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"asset_id":id},"required":["project_id","base_revision","asset_id"]}),
        ),
        (
            "runtime_restart",
            "Recreate the game world from the original source and return a new runtime session UUID.",
            session.clone(),
        ),
        (
            "asset_list",
            "List project asset IDs, immutable artifact hashes, dependencies, license and import statistics.",
            empty.clone(),
        ),
        (
            "asset_import",
            "Import project-relative glTF/GLB with textures and core PBR materials. External paths/network/unsupported required extensions are rejected. Source remains unchanged; scene_save persists the catalog.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"source":{"type":"string","maxLength":512},"kind":{"enum":["model","texture","script","audio"]},"name":{"type":"string","maxLength":128},"license":{"type":"object","additionalProperties":false,"properties":{"identifier":{"type":"string","maxLength":128},"attribution":{"type":"string","maxLength":4096},"source_url":{"type":"string","maxLength":2048}},"required":["identifier","attribution","source_url"]}},"required":["project_id","base_revision","source","name","license"]}),
        ),
        (
            "asset_reimport",
            "Reimport changed source/dependencies under the same asset UUID. Previous immutable artifact supports undo.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"asset_id":id},"required":["project_id","base_revision","asset_id"]}),
        ),
        (
            "asset_instantiate",
            "Create an entity referencing an imported model. Transform uses model units; inspect bounds in asset_list. This is one undo transaction.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"asset_id":id,"entity_id":id,"parent":{"type":["string","null"],"format":"uuid"},"name":{"type":"string","maxLength":128},"transform":transform},"required":["project_id","base_revision","asset_id","entity_id"]}),
        ),
        (
            "component_types",
            "Discover registered component schemas/defaults. Transform is required; other components can be added/removed with scene_apply.",
            empty.clone(),
        ),
        (
            "runtime_status",
            "Read isolated simulation state, session, tick, input and bindings.",
            empty.clone(),
        ),
        (
            "runtime_play",
            "Clone the source scene into an isolated 60 Hz game world. Source edits are blocked until Stop.",
            revision.clone(),
        ),
        (
            "runtime_pause",
            "Pause simulation; clear held input. Requires current runtime session UUID.",
            session.clone(),
        ),
        (
            "runtime_resume",
            "Resume paused simulation without accumulating paused wall time.",
            session.clone(),
        ),
        (
            "runtime_step",
            "Run exact ticks while paused. Mutations affect only the game world.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"session_id":id,"ticks":{"type":"integer","minimum":1,"maximum":600}},"required":["project_id","session_id"]}),
        ),
        (
            "runtime_stop",
            "Discard game world and return to unchanged source scene/history.",
            session.clone(),
        ),
        (
            "runtime_inspect",
            "Read the live isolated game world, including simulated transforms.",
            session.clone(),
        ),
        (
            "runtime_set_input",
            "Replace AI input axes (-1..1). Input persists until replaced/pause/stop. Keyboard is a separate clamped contribution.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"session_id":id,"actions":{"type":"object","additionalProperties":false,"properties":{"jump":{"type":"boolean"},"interact":{"type":"boolean"},"restart":{"type":"boolean"},"move_x":{"type":"number","minimum":-1,"maximum":1},"move_y":{"type":"number","minimum":-1,"maximum":1},"move_z":{"type":"number","minimum":-1,"maximum":1}}}},"required":["project_id","session_id","actions"]}),
        ),
        (
            "runtime_input_map",
            "Replace keyboard bindings; source scene is unchanged. Current session_id is required when running. Read defaults through runtime_status.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"session_id":id,"input_map":{"type":"object","additionalProperties":false,"properties":{"bindings":{"type":"array","maxItems":64,"items":{"type":"object","additionalProperties":false,"properties":{"key":{"type":"string"},"axis":{"enum":["move_x","move_y","move_z","jump","interact","restart"]},"scale":{"type":"number","minimum":-1,"maximum":1}},"required":["key","axis","scale"]}}},"required":["bindings"]}},"required":["project_id","input_map"]}),
        ),
        (
            "engine_status",
            "Read actual GPU, performance, project and connected clients.",
            empty.clone(),
        ),
        (
            "scene_inspect",
            "Read canonical schema-4 scene, stable project/entity/asset UUIDs and revision. Use scene_query/context to limit large responses.",
            empty.clone(),
        ),
        (
            "scene_apply",
            "Atomic shared editor/AI transaction. Inspect project_id/revision first. Parent changes retain LOCAL transforms; delete cascades; duplicate clones subtree. dry_run does not mutate. Optional idempotency_key remembers the last 256 committed requests in this live process. Explicit scene_save persists.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"commands":{"type":"array","items":{"oneOf":commands},"minItems":1,"maxItems":1024},"dry_run":{"type":"boolean"},"idempotency_key":{"type":"string","maxLength":128},"task_title":{"type":"string","maxLength":160}},"required":["project_id","base_revision","commands"]}),
        ),
        (
            "scene_undo",
            "Undo one shared transaction; requires current revision.",
            revision.clone(),
        ),
        ("scene_redo", "Redo one shared transaction.", revision),
        (
            "scene_save",
            "Explicitly save scene using staged replacement; rejects disk conflicts and preserves schema-1 backup.",
            project.clone(),
        ),
        (
            "scene_open",
            "Open an existing .scene.json filename in the current directory; checkpoint old edits first. Endpoint remains unchanged.",
            file.clone(),
        ),
        (
            "scene_save_as",
            "Save to a NEW .scene.json filename in the current directory. Existing files are rejected.",
            file,
        ),
        (
            "project_files",
            "List scene files in current project directory (maximum 1000).",
            empty.clone(),
        ),
        (
            "editor_inspect",
            "Read actual selection, undo/redo availability and AI sessions.",
            empty.clone(),
        ),
        (
            "editor_select",
            "Set shared entity selection.",
            json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"ids":{"type":"array","items":id,"maxItems":10000}},"required":["project_id","ids"]}),
        ),
        (
            "editor_focus",
            "Focus shared selection. Stopped: undoable source camera. During Play: view-only live Scene camera in native Studio; open show_scene first.",
            project.clone(),
        ),
        (
            "recovery_status",
            "Inspect compatible recovery and source-file dirty state.",
            empty.clone(),
        ),
        (
            "recovery_restore",
            "Explicitly restore compatible recovery into memory; original remains unchanged until save. Resets undo history.",
            project.clone(),
        ),
        (
            "scene_checkpoint",
            "Write recovery sidecar without replacing source scene.",
            project,
        ),
        (
            "viewport_capture",
            "Render actual GPU scene to PNG and return image.",
            json!({"type":"object","additionalProperties":false,"properties":{"name":{"type":"string"},"width":{"type":"integer","minimum":1,"maximum":4096},"height":{"type":"integer","minimum":1,"maximum":4096}}}),
        ),
        (
            "studio_capture",
            "Capture actual GPU-rendered Studio including panels and viewport.",
            json!({"type":"object","additionalProperties":false,"properties":{"name":{"type":"string"}}}),
        ),
        (
            "viewport_resize",
            "Resize native Studio; poll engine_status for resulting size.",
            json!({"type":"object","additionalProperties":false,"properties":{"width":{"type":"integer","minimum":1000,"maximum":4096},"height":{"type":"integer","minimum":680,"maximum":4096}},"required":["width","height"]}),
        ),
        (
            "engine_shutdown",
            "Explicitly close shared Studio for all clients after recovery checkpoint. No automatic source-file save.",
            empty,
        ),
    ];
    for (name, original, description) in [
        (
            "asset_import_async",
            "asset_import",
            "Queue bounded background import; poll job_status. Worker preparation never changes the scene. Commit requires the original project path/revision and Stopped runtime. Explicit scene_save persists.",
        ),
        (
            "asset_reimport_async",
            "asset_reimport",
            "Queue background reimport under the same asset UUID. Cancellation prevents scene commit; prepared immutable cache files are preserved.",
        ),
    ] {
        let schema = entries
            .iter()
            .find(|(existing, _, _)| *existing == original)
            .unwrap()
            .2
            .clone();
        entries.push((name, description, schema));
    }
    entries.push(("script_templates","Discover the same sandbox-validated behavior starters used by Studio, including source, required components and notes. Does not write project files.",json!({"type":"object","additionalProperties":false,"properties":{}})));
    entries.push(("asset_preview","Inspect an imported model/texture as a bounded PNG without creating entities or changing source camera/history. Model previews require native Studio GPU; texture previews support headless. Returns image content.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"asset_id":id},"required":["project_id","asset_id"]})));
    entries.push(("editor_preferences","Set native Studio scale (1.0..2.0), high-contrast and reduced UI motion. Preferences are local, scene/runtime data are unchanged.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"vsync":{"type":"boolean"},"max_fps":{"type":"integer","minimum":0,"maximum":1000},"ui_scale":{"type":"number","minimum":1,"maximum":2},"high_contrast":{"type":"boolean"},"reduced_motion":{"type":"boolean"}},"required":["project_id"]})));
    entries.push(("editor_command","Run a discoverable Studio view/workspace command; optional component opens its typed form, task_id focuses a retained task in show_agents/layout_ai. Does not change scene data.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"asset_id":id,"script_id":id,"task_id":id,"command":{"enum":["show_home","show_preferences","show_scene","show_game","show_assets","show_asset_preview","show_behavior","show_components","show_component_json","toggle_focus","show_agents","show_console","show_profiler","show_palette","layout_scene","layout_behavior","layout_ai","reset_layout"]},"component":{"enum":torutgen_core::component_registry().as_array().unwrap().iter().map(|entry|entry["type"].clone()).collect::<Vec<_>>()}},"required":["project_id","command"]})));
    entries.push(("project_create","Create an isolated Empty/Harvest Run/Island Relay project: filename MyGame.scene.json creates MyGame/game.scene.json under the current root. Existing files/directories are preserved. Project path/UUID change; inspect again after success.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"filename":{"type":"string","maxLength":128},"template":{"enum":["empty","harvest_run","island_relay"]}},"required":["project_id","base_revision","filename","template"]})));
    entries.push(("job_list","List bounded background jobs with actual stages, cancellation and separate scene-applied/saved states.",json!({"type":"object","additionalProperties":false})));
    for (name, description) in [
        (
            "job_status",
            "Read an import job's actual progress and commit outcome.",
        ),
        (
            "job_cancel",
            "Cancel queued work or request cancellation at a safe worker boundary. Already-applied changes remain applied; this never claims rollback.",
        ),
    ] {
        entries.push((name,description,json!({"type":"object","additionalProperties":false,"properties":{"job_id":id},"required":["job_id"]})));
    }
    entries.push(("task_list","List named scene edit tasks in this project/live session, with bounded readable field diffs and applied/reverted/saved states.",json!({"type":"object","additionalProperties":false,"properties":{}})));
    entries.push(("task_inspect","Read all semantic field changes for a retained scene task. Does not contain or reverse filesystem side effects.",json!({"type":"object","additionalProperties":false,"properties":{"task_id":id},"required":["task_id"]})));
    entries.push(("task_revert","Reverse only one scene task. Three-way checks preserve unrelated later edits; conflicts reject the entire reversal. dry_run previews conflicts. Source files are never overwritten.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"task_id":id,"dry_run":{"type":"boolean"}},"required":["project_id","base_revision","task_id"]})));
    entries.push(("task_propose","Prepare a reviewable scene proposal without applying or saving it. At most 64 semantic fields; dependencies and artifacts are checked. Uses the current project/revision and makes no claim of human approval.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"title":{"type":"string","maxLength":160},"commands":{"type":"array","items":{"oneOf":commands},"minItems":1,"maxItems":64}},"required":["project_id","base_revision","title","commands"]})));
    entries.push(("task_apply","Apply selected proposal field indices atomically after three-way conflict and dependency checks. Indices refer to task_inspect.proposed_changes, not command indices. Unselected fields are not applied; unrelated later edits survive. dry_run changes no source or task state.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"task_id":id,"selected_indices":{"type":"array","items":{"type":"integer","minimum":0,"maximum":63},"minItems":1,"maxItems":64},"dry_run":{"type":"boolean"}},"required":["project_id","base_revision","task_id","selected_indices"]})));
    entries.push(("task_cancel","Cancel a pending proposal without applying any scene field or reversing previous work. Applied tasks use task_revert.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"task_id":id},"required":["project_id","task_id"]})));
    let check_input = json!({"type":"object","additionalProperties":false,"properties":{"move_x":{"type":"number","minimum":-1,"maximum":1},"move_y":{"type":"number","minimum":-1,"maximum":1},"move_z":{"type":"number","minimum":-1,"maximum":1},"jump":{"type":"boolean"},"interact":{"type":"boolean"},"restart":{"type":"boolean"}}});
    let assertions = json!([{"type":"object","additionalProperties":false,"properties":{"kind":{"const":"game_value"},"key":{"type":"string","maxLength":64},"value":{}},"required":["kind","key","value"]},{"type":"object","additionalProperties":false,"properties":{"kind":{"const":"entity_exists"},"id":id,"exists":{"type":"boolean"}},"required":["kind","id","exists"]},{"type":"object","additionalProperties":false,"properties":{"kind":{"const":"transform_near"},"id":id,"field":{"enum":["position","rotation","scale"]},"value":vector,"tolerance":{"type":"number","minimum":0.000001,"maximum":1000}},"required":["kind","id","field","value","tolerance"]}]);
    entries.push(("task_validate","Start a bounded asynchronous CPU-runtime check for an applied task against the current source snapshot. Test steps/expectations are executed by the engine, not accepted as agent claims. Source, active Play, disk and undo stay unchanged. Up to 600 tick calls, 32 assertions, 64 behaviors and 1024 colliders; no GPU/audio-output coverage. Inspect progress and source currency with task_inspect/list.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"base_revision":{"type":"integer","minimum":0},"task_id":id,"spec":{"type":"object","additionalProperties":false,"properties":{"steps":{"type":"array","minItems":1,"maxItems":8,"items":{"type":"object","additionalProperties":false,"properties":{"ticks":{"type":"integer","minimum":1,"maximum":600},"input":check_input},"required":["ticks"]}},"assertions":{"type":"array","maxItems":32,"items":{"oneOf":assertions}}},"required":["steps"]}},"required":["project_id","base_revision","task_id","spec"]})));
    entries.push(("task_cancel_validation","Cancel the current task check at a safe tick boundary. Queued work is removed; no source changes or rollback occur. A cancelled or stale check never counts as current verification.",json!({"type":"object","additionalProperties":false,"properties":{"project_id":id,"task_id":id},"required":["project_id","task_id"]})));
    json!({"tools":entries.into_iter().map(|(name,description,schema)|json!({"name":name,"description":description,"inputSchema":schema,"annotations":{"readOnlyHint":read_only(name),"openWorldHint":false}})).collect::<Vec<_>>()})
}
pub fn read_only(name: &str) -> bool {
    [
        "engine_status",
        "task_list",
        "task_inspect",
        "runtime_replay",
        "runtime_verify_replay",
        "scene_query",
        "scene_context",
        "scene_diff",
        "script_validate",
        "script_templates",
        "scene_inspect",
        "project_files",
        "editor_inspect",
        "recovery_status",
        "viewport_capture",
        "studio_capture",
        "runtime_status",
        "runtime_inspect",
        "component_types",
        "asset_list",
        "asset_preview",
        "job_list",
        "job_status",
    ]
    .contains(&name)
}
pub fn validate(name: &str, args: &Value) -> Result<()> {
    let registry = tools();
    let tool = registry["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == name)
        .context("UNKNOWN_TOOL")?;
    validate_schema(args, &tool["inputSchema"], "arguments")
}
fn validate_schema(v: &Value, s: &Value, path: &str) -> Result<()> {
    if let Some(options) = s["oneOf"].as_array() {
        ensure!(
            options
                .iter()
                .filter(|s| validate_schema(v, s, path).is_ok())
                .count()
                == 1,
            "INVALID_ARGUMENT: {path} does not match a command schema"
        );
        return Ok(());
    }
    if let Some(c) = s.get("const") {
        ensure!(v == c, "INVALID_ARGUMENT: {path} incorrect constant");
    }
    if let Some(e) = s["enum"].as_array() {
        ensure!(e.contains(v), "INVALID_ARGUMENT: {path} unsupported value");
    }
    let valid_type = |t: &str| match t {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "integer" => v.as_i64().is_some() || v.as_u64().is_some(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ => false,
    };
    if let Some(t) = s["type"].as_str() {
        ensure!(valid_type(t), "INVALID_ARGUMENT: {path} must be {t}");
    } else if let Some(types) = s["type"].as_array() {
        ensure!(
            types.iter().any(|t| t.as_str().is_some_and(valid_type)),
            "INVALID_ARGUMENT: {path} type mismatch"
        );
    }
    if let Some(object) = v.as_object() {
        if let Some(required) = s["required"].as_array() {
            for key in required {
                ensure!(
                    object.contains_key(key.as_str().unwrap()),
                    "INVALID_ARGUMENT: {path} missing {key}"
                );
            }
        }
        for (k, value) in object {
            let property = s["properties"].get(k);
            ensure!(
                s["additionalProperties"] != false || property.is_some(),
                "INVALID_ARGUMENT: {path} unknown field {k}"
            );
            if let Some(schema) = property {
                validate_schema(value, schema, &format!("{path}.{k}"))?;
            }
        }
    }
    if let Some(items) = v.as_array() {
        ensure!(
            items.len() >= s["minItems"].as_u64().unwrap_or(0) as usize
                && items.len() <= s["maxItems"].as_u64().unwrap_or(u64::MAX) as usize,
            "INVALID_ARGUMENT: {path} array length"
        );
        if let Some(schema) = s.get("items") {
            for item in items {
                validate_schema(item, schema, path)?;
            }
        }
    }
    if let Some(number) = v.as_f64() {
        ensure!(
            number >= s["minimum"].as_f64().unwrap_or(f64::NEG_INFINITY)
                && number <= s["maximum"].as_f64().unwrap_or(f64::INFINITY),
            "INVALID_ARGUMENT: {path} range"
        );
    }
    if let Some(text) = v.as_str() {
        ensure!(
            text.len() <= s["maxLength"].as_u64().unwrap_or(u64::MAX) as usize,
            "INVALID_ARGUMENT: {path} too long"
        );
        if s["format"] == "uuid" {
            uuid::Uuid::parse_str(text).context(format!("INVALID_ARGUMENT: {path} UUID"))?;
        }
    }
    Ok(())
}
pub fn success(id: Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
pub fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_schema_rejects_typos_and_bad_types() {
        let id = uuid::Uuid::new_v4();
        let valid = json!({"project_id":id,"base_revision":0,"commands":[{"op":"set_visible","id":id,"visible":false}]});
        validate("scene_apply", &valid).unwrap();
        let mut bad = valid.clone();
        bad["commands"][0]["typo"] = true.into();
        assert!(validate("scene_apply", &bad).is_err());
        bad = valid;
        bad["base_revision"] = 0.5.into();
        assert!(validate("scene_apply", &bad).is_err());
    }
}
