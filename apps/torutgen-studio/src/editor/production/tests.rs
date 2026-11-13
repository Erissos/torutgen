//! Headless egui interaction tests. These send no Windows input and require no native window.
use super::*;
use torutgen_assets::{AssetKind, AssetLibrary, AssetLicense, AssetMetadata, AssetRecord};
#[test]
fn asset_search_covers_visible_types_english_aliases_and_turkish_names_and_paths() {
    let (scene, _, _) = fixture();
    let mut asset = scene.assets.values().next().unwrap().clone();
    asset.name = "İĞDIR KÜPÜ".into();
    asset.source_path = "assets/ÇÖL/DOSYA.bin".into();
    for (kind, queries) in [
        (AssetKind::Model, vec!["MODEL", "mesh"]),
        (AssetKind::Texture, vec!["DOKU", "texture", "image"]),
        (
            AssetKind::Script,
            vec!["DAVRANIŞ", "davranis", "Script", "behaviour"],
        ),
        (AssetKind::Audio, vec!["SES", "Audio", "sound"]),
    ] {
        asset.kind = kind;
        for query in queries {
            assert!(
                search::matches(&asset, &search::key(query)),
                "{kind:?}: {query}"
            );
        }
        for query in ["  İĞDIR  ", "igdir kupu", "çöl/dosya", "COL/DOSYA", " "] {
            assert!(search::matches(&asset, &search::key(query)), "{query}");
        }
        assert!(!search::matches(&asset, &search::key("missing asset")));
    }
}
#[test]
fn typing_the_visible_turkish_asset_type_filters_the_actual_browser_rows() {
    let (scene, library, selection) = fixture();
    let before = scene.clone();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let context = egui::Context::default();
    let mut state = State::default();
    assert!(click(&context, &mut state, &panel, true, "asset-search").is_empty());
    state.controls.clear();
    assert!(
        frame(
            &context,
            &mut state,
            &panel,
            true,
            vec![egui::Event::Text("DAVRANIŞ".into())]
        )
        .is_empty()
    );
    assert!(
        state
            .controls
            .contains_key(&format!("reimport:{}", Uuid::from_u128(100))),
        "the displayed Davranış type must be searchable"
    );
    assert!(
        !state
            .controls
            .contains_key(&format!("reimport:{}", Uuid::from_u128(101)))
    );
    assert_eq!(scene, before);
}
fn fixture() -> (Scene, AssetLibrary, BTreeSet<Uuid>) {
    let mut scene = Scene::default();
    let mut library = AssetLibrary::default();
    for (id, kind, name) in [
        (Uuid::from_u128(100), AssetKind::Script, "rules.rhai"),
        (Uuid::from_u128(101), AssetKind::Model, "model.glb"),
    ] {
        scene.assets.insert(
            id,
            AssetRecord {
                id,
                name: name.into(),
                kind,
                source_path: format!("assets/{name}"),
                source_sha256: "0".repeat(64),
                artifact_path: format!(
                    ".torutgen/assets/{id}/{}.{}",
                    "1".repeat(64),
                    if kind == AssetKind::Script {
                        "rhai"
                    } else {
                        "model.json"
                    }
                ),
                artifact_sha256: "1".repeat(64),
                dependencies: Vec::new(),
                license: AssetLicense {
                    identifier: "LicenseRef-Test".into(),
                    attribution: String::new(),
                    source_url: String::new(),
                },
                revision: 1,
                metadata: AssetMetadata {
                    bounds_min: [-0.05; 3],
                    bounds_max: [0.05; 3],
                    ..Default::default()
                },
            },
        );
        if kind == AssetKind::Script {
            library.scripts.insert(
                id,
                std::sync::Arc::new("fn tick(ctx){#{actions:[]}}".into()),
            );
        }
    }
    (
        scene,
        library,
        BTreeSet::from([torutgen_core::STARTER_CUBE]),
    )
}
fn frame(
    context: &egui::Context,
    state: &mut State,
    panel: &PanelContext<'_>,
    assets: bool,
    events: Vec<egui::Event>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let _ = context.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(2000., 1000.))),
            events,
            ..Default::default()
        },
        |ui| {
            if assets {
                state.assets_ui(ui, panel, &mut actions);
            } else {
                state.behavior_ui(ui, panel, &mut actions);
            }
        },
    );
    actions
}
fn click(
    context: &egui::Context,
    state: &mut State,
    panel: &PanelContext<'_>,
    assets: bool,
    name: &str,
) -> Vec<Action> {
    if !assets {
        state.mode = if ["compile", "save-script", "create-script"].contains(&name) {
            1
        } else if name == "transform" {
            2
        } else {
            0
        };
    }
    frame(context, state, panel, assets, vec![]);
    frame(context, state, panel, assets, vec![]);
    if assets && name == "import" && !state.controls.contains_key(name) {
        assert!(click(context, state, panel, true, "import-settings").is_empty());
        for _ in 0..16 {
            frame(context, state, panel, true, vec![]);
        }
    }
    let rect = state.controls[name];
    let pos = rect.center();
    assert!(
        Rect::from_min_size(Pos2::ZERO, Vec2::new(2000., 1000.)).contains(pos),
        "{name} is unreachable: {rect:?}"
    );
    let mut actions = frame(
        context,
        state,
        panel,
        assets,
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ],
    );
    actions.extend(frame(
        context,
        state,
        panel,
        assets,
        vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
    ));
    actions
}
#[test]
fn content_buttons_dispatch_valid_shared_tools() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let context = egui::Context::default();
    let mut state = State {
        source: "assets/model.glb".into(),
        name: "Model".into(),
        license: "LicenseRef-Test".into(),
        ..Default::default()
    };
    for (button, expected) in [
        ("build", "project_build"),
        ("import", "asset_import_async"),
        (
            "instantiate:00000000-0000-0000-0000-000000000065",
            "asset_instantiate",
        ),
        (
            "reimport:00000000-0000-0000-0000-000000000065",
            "asset_reimport_async",
        ),
    ] {
        let actions = click(&context, &mut state, &panel, true, button);
        assert_eq!(actions.len(), 1, "{button}");
        let Action::Tool { name, args } = &actions[0] else {
            panic!("expected tool")
        };
        assert_eq!(name, expected);
        crate::protocol::validate(name, args).unwrap();
    }
}
#[test]
fn behavior_compile_and_save_keep_the_loaded_source_guard() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let context = egui::Context::default();
    let mut state = State {
        script_id: Some(Uuid::from_u128(100)),
        script_source_hash: "a".repeat(64),
        script: "fn tick(ctx){".into(),
        ..Default::default()
    };
    assert!(click(&context, &mut state, &panel, false, "compile").is_empty());
    assert!(state.message.contains("SCRIPT_COMPILE"));
    state.script = "fn tick(ctx){#{actions:[]}}".into();
    let actions = click(&context, &mut state, &panel, false, "save-script");
    let Action::Tool { name, args } = &actions[0] else {
        panic!("expected tool")
    };
    assert_eq!(name, "script_update");
    assert_eq!(args["expected_source_sha256"], "a".repeat(64));
    crate::protocol::validate(name, args).unwrap();
}
#[test]
fn transform_and_character_presets_apply_atomically_and_undo() {
    let (scene, library, selection) = fixture();
    let mut engine = torutgen_core::Engine::new(scene).unwrap();
    let context = egui::Context::default();
    let mut state = State {
        delta: [0.3, 0., 0.],
        rotation: [0., 90., 0.],
        scale: 2.,
        snap: 0.5,
        ..Default::default()
    };
    let panel = PanelContext {
        scene: engine.scene(),
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: Some(torutgen_core::STARTER_CUBE),
    };
    let actions = click(&context, &mut state, &panel, false, "transform");
    let Action::Commands { base, commands } = &actions[0] else {
        panic!("expected commands")
    };
    engine.apply(*base, commands, false).unwrap();
    let t = &engine.scene().entities[&torutgen_core::STARTER_CUBE].transform;
    assert_eq!(t.position, [0.5, 0., 0.]);
    assert_eq!(t.scale, [2.; 3]);
    assert_eq!(t.rotation_degrees, [0., 90., 0.]);
    engine.undo(1).unwrap();
    let panel = PanelContext {
        scene: engine.scene(),
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: Some(torutgen_core::STARTER_CUBE),
    };
    let actions = click(&context, &mut state, &panel, false, "character");
    let Action::Commands { base, commands } = &actions[0] else {
        panic!("expected commands")
    };
    assert_eq!(commands.len(), 3);
    engine.apply(*base, commands, false).unwrap();
    assert!(
        engine.scene().entities[&torutgen_core::STARTER_CUBE]
            .character
            .is_some()
    );
    engine.undo(3).unwrap();
    assert!(
        engine.scene().entities[&torutgen_core::STARTER_CUBE]
            .character
            .is_none()
    );
}
#[test]
fn play_mode_disables_source_edits_and_project_switch_clears_stale_assets() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: true,
        selection: &selection,
        primary: Some(torutgen_core::STARTER_CUBE),
    };
    let context = egui::Context::default();
    let mut state = State {
        script_id: Some(Uuid::from_u128(100)),
        ..Default::default()
    };
    for button in ["build", "import"] {
        assert!(click(&context, &mut state, &panel, true, button).is_empty());
    }
    for button in ["save-script", "character", "transform"] {
        assert!(click(&context, &mut state, &panel, false, button).is_empty());
    }
    let empty = Scene::default();
    state.sync(&PanelContext {
        scene: &empty,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    });
    assert!(state.script_id.is_none());
}
#[test]
fn new_script_button_dispatches_the_same_bounded_create_contract() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let context = egui::Context::default();
    let mut state = State {
        new_script_filename: "assets/new.rhai".into(),
        script: "fn tick(ctx){#{actions:[]}}".into(),
        ..Default::default()
    };
    let actions = click(&context, &mut state, &panel, false, "create-script");
    assert_eq!(actions.len(), 1);
    let Action::Tool { name, args } = &actions[0] else {
        panic!("expected tool")
    };
    assert_eq!(name, "script_create");
    crate::protocol::validate(name, args).unwrap();
}

#[test]
fn script_selection_preserves_unsaved_text_and_original_hash() {
    let (mut scene, mut library, selection) = fixture();
    let first = Uuid::from_u128(100);
    let other = Uuid::from_u128(102);
    let mut record = scene.assets[&first].clone();
    record.id = other;
    record.name = "other.rhai".into();
    record.source_path = "assets/other.rhai".into();
    scene.assets.insert(other, record);
    library.scripts.insert(
        other,
        std::sync::Arc::new("fn tick(ctx){#{actions:[]}}".into()),
    );
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let mut state = State::default();
    state.change_project(Path::new("draft-project.scene.json"), scene.project_id);
    state.select_script(&panel, first);
    state.script = "fn tick(ctx){#{actions:[#{op:\"visible\",value:false}]}}".into();
    let original_hash = state.script_source_hash.clone();
    let edited = state.script.clone();
    state.select_script(&panel, other);
    state.select_script(&panel, first);
    assert_eq!(state.script, edited);
    assert_eq!(state.script_source_hash, original_hash);
}
#[test]
fn source_reimport_never_silently_rebases_a_modified_script_buffer() {
    let (mut scene, mut library, selection) = fixture();
    let first = Uuid::from_u128(100);
    let mut state = State::default();
    state.change_project(Path::new("conflict-project.scene.json"), scene.project_id);
    state.select_script(
        &PanelContext {
            scene: &scene,
            assets: &library,
            jobs: &[],
            active: false,
            selection: &selection,
            primary: None,
        },
        first,
    );
    state.script = "// local edit\nfn tick(ctx){#{actions:[]}}".into();
    state.remember().unwrap();
    let original = state.script_source_hash.clone();
    scene.assets.get_mut(&first).unwrap().source_sha256 = "b".repeat(64);
    library.scripts.insert(
        first,
        std::sync::Arc::new("// external edit\nfn tick(ctx){#{actions:[]}}".into()),
    );
    state.sync(&PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    });
    assert_eq!(state.script_source_hash, original);
    assert!(state.script.starts_with("// local edit"));
}
#[test]
fn component_drafts_survive_selection_and_preserve_an_interleaved_human_rename() {
    let (scene, library, selection) = fixture();
    let mut engine = torutgen_core::Engine::new(scene).unwrap();
    let id = torutgen_core::STARTER_CUBE;
    let mut state = State::default();
    state.change_project(
        Path::new("component-drafts.scene.json"),
        engine.scene().project_id,
    );
    let registry = torutgen_core::component_registry();
    state.component_type = registry
        .as_array()
        .unwrap()
        .iter()
        .position(|entry| entry["type"] == "collider")
        .unwrap();
    state.bind_component(
        &PanelContext {
            scene: engine.scene(),
            assets: &library,
            jobs: &[],
            active: false,
            selection: &selection,
            primary: Some(id),
        },
        id,
    );
    let mut value: serde_json::Value = serde_json::from_str(&state.component_json).unwrap();
    value["data"]["sensor"] = json!(true);
    state.component_json = serde_json::to_string_pretty(&value).unwrap();
    state.remember().unwrap();
    engine
        .apply(
            engine.scene().revision,
            &[Command::Rename {
                id,
                name: "Human edit".into(),
            }],
            false,
        )
        .unwrap();
    let actions = state.collect_actions(engine.scene()).unwrap();
    let Action::Commands { base, commands } = &actions[0] else {
        panic!("expected atomic components")
    };
    engine.apply(*base, commands, false).unwrap();
    state.accept_components(engine.scene());
    assert!(
        engine.scene().entities[&id]
            .collider
            .as_ref()
            .unwrap()
            .sensor
    );
    assert_eq!(engine.scene().entities[&id].name, "Human edit");
    assert!(
        state
            .documents
            .dirty(&state.scope, state.project_id)
            .is_empty()
    );
}
#[test]
fn component_conflict_preserves_the_draft_instead_of_overwriting_the_new_value() {
    let (scene, library, selection) = fixture();
    let mut engine = torutgen_core::Engine::new(scene).unwrap();
    let id = torutgen_core::STARTER_CUBE;
    let mut state = State::default();
    state.change_project(
        Path::new("component-conflict.scene.json"),
        engine.scene().project_id,
    );
    let registry = torutgen_core::component_registry();
    state.component_type = registry
        .as_array()
        .unwrap()
        .iter()
        .position(|entry| entry["type"] == "collider")
        .unwrap();
    state.bind_component(
        &PanelContext {
            scene: engine.scene(),
            assets: &library,
            jobs: &[],
            active: false,
            selection: &selection,
            primary: Some(id),
        },
        id,
    );
    let mut value: serde_json::Value = serde_json::from_str(&state.component_json).unwrap();
    value["data"]["sensor"] = json!(true);
    state.component_json = serde_json::to_string_pretty(&value).unwrap();
    state.remember().unwrap();
    engine
        .apply(
            engine.scene().revision,
            &[Command::SetComponent {
                id,
                component: Component::Collider(torutgen_core::Collider {
                    friction: 0.2,
                    ..Default::default()
                }),
            }],
            false,
        )
        .unwrap();
    assert!(
        format!("{:#}", state.collect_actions(engine.scene()).err().unwrap())
            .contains("COMPONENT_CONFLICT")
    );
    assert_eq!(
        engine.scene().entities[&id]
            .collider
            .as_ref()
            .unwrap()
            .friction,
        0.2
    );
    assert_eq!(
        state.documents.dirty(&state.scope, state.project_id).len(),
        1
    );
}

#[test]
fn native_selected_file_uses_a_grant_instead_of_an_unscoped_public_tool() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: None,
    };
    let mut state = State {
        license: "LicenseRef-Test".into(),
        ..Default::default()
    };
    let path = std::env::temp_dir().join("external-ux-model.glb");
    state.set_selected_file(path.clone(), Path::new("C:/different-project"));
    let actions = click(
        &egui::Context::default(),
        &mut state,
        &panel,
        true,
        "import",
    );
    let Action::ImportSelected {
        path: selected,
        args,
    } = &actions[0]
    else {
        panic!("explicit native grant required")
    };
    assert_eq!(selected, &path);
    assert_eq!(args["source"], "external-ux-model.glb");
    crate::protocol::validate("asset_import_async", args).unwrap();
}
#[test]
fn starter_and_script_tabs_preserve_unsaved_text_and_restore_the_active_tab() {
    let (scene, library, selection) = fixture();
    let panel = PanelContext {
        scene: &scene,
        assets: &library,
        jobs: &[],
        active: false,
        selection: &selection,
        primary: Some(torutgen_core::STARTER_CUBE),
    };
    let mut state = State::default();
    let path = Path::new("script-tabs.scene.json");
    state.change_project(path, scene.project_id);
    state.select_script(&panel, Uuid::from_u128(100));
    state.script.push_str("\n// unsaved script");
    state.new_script_buffer(1, &panel).unwrap();
    assert_eq!(state.script, crate::script_templates::STARTERS[1].source);
    state.script.push_str("// custom spin");
    let pending = state.script.clone();
    state.select_script(&panel, Uuid::from_u128(100));
    assert!(state.script.ends_with("// unsaved script"));
    state.new_script_buffer(2, &panel).unwrap();
    assert_eq!(
        state.script, pending,
        "another starter cannot replace the existing new draft"
    );
    assert!(state.open_scripts.contains(&Some(Uuid::from_u128(100))));
    assert!(state.open_scripts.contains(&None));
    state.change_project(Path::new("another.scene.json"), Uuid::from_u128(999));
    state.change_project(path, scene.project_id);
    assert_eq!(state.script, pending);
    assert!(state.open_scripts.contains(&None));
    let mut actions = Vec::new();
    state.select_script(&panel, Uuid::from_u128(100));
    state.attach_script(&panel, torutgen_core::STARTER_CUBE, &mut actions);
    let Action::Commands { commands, .. } = &actions[0] else {
        panic!("expected behavior binding")
    };
    assert!(
        matches!(&commands[0], Command::SetComponent { component: Component::Behavior(behavior), .. } if behavior.script == Uuid::from_u128(100))
    );
}
