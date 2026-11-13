use super::*;
use serde_json::json;
use std::{fs, path::PathBuf};
use uuid::Uuid;
struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!("torutgen-assets-{}", Uuid::new_v4()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let root = std::env::temp_dir().canonicalize().unwrap();
        if let Ok(p) = self.0.canonicalize() {
            assert!(
                p.parent() == Some(root.as_path())
                    && p.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("torutgen-assets-")
            );
            let _ = fs::remove_dir_all(p);
        }
    }
}
fn fixture(dir: &Directory) -> serde_json::Value {
    let mut bin = Vec::new();
    for f in [
        0f32, 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0., 0., 1., 0.,
        0., 1.,
    ] {
        bin.extend(f.to_le_bytes());
    }
    for i in [0u16, 1, 2] {
        bin.extend(i.to_le_bytes());
    }
    assert_eq!(bin.len(), 102);
    fs::write(dir.0.join("triangle.bin"), bin).unwrap();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 100, 0, 255]))
        .save(dir.0.join("texture.png"))
        .unwrap();
    let model = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0,"name":"Triangle","translation":[2,0,0]}],"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2},"indices":3,"material":0}]}],"buffers":[{"uri":"triangle.bin","byteLength":102}],"bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":36},{"buffer":0,"byteOffset":72,"byteLength":24},{"buffer":0,"byteOffset":96,"byteLength":6}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},{"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":2,"componentType":5126,"count":3,"type":"VEC2"},{"bufferView":3,"componentType":5123,"count":3,"type":"SCALAR"}],"images":[{"uri":"texture.png"}],"textures":[{"source":0}],"materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0},"metallicFactor":0.2,"roughnessFactor":0.7}}]});
    fs::write(
        dir.0.join("triangle.gltf"),
        serde_json::to_vec(&model).unwrap(),
    )
    .unwrap();
    model
}
fn license() -> AssetLicense {
    AssetLicense {
        identifier: "LicenseRef-Project-Authored".into(),
        attribution: "Test fixture authored in repository".into(),
        source_url: String::new(),
    }
}
#[test]
fn import_preserves_source_and_loads_compiled_model() {
    let d = Directory::new();
    fixture(&d);
    let original = fs::read(d.0.join("triangle.gltf")).unwrap();
    let id = Uuid::new_v4();
    let r = import_model(
        &d.0,
        "triangle.gltf",
        id,
        "Triangle".into(),
        license(),
        &ImportOptions::default(),
        1,
    )
    .unwrap();
    let m = load_model(&d.0, &r).unwrap();
    assert_eq!(m.vertices.len(), 3);
    assert_eq!(m.indices.len(), 3);
    assert_eq!(m.textures[0].width, 2);
    assert_eq!(m.bounds_min, [2., 0., 0.]);
    assert_eq!(m.bounds_max, [3., 1., 0.]);
    assert_eq!(r.dependencies.len(), 3);
    assert_eq!(fs::read(d.0.join("triangle.gltf")).unwrap(), original);
}
#[test]
fn reimport_keeps_id_and_immutable_prior_artifact() {
    let d = Directory::new();
    fixture(&d);
    let id = Uuid::new_v4();
    let a = import_model(
        &d.0,
        "triangle.gltf",
        id,
        "A".into(),
        license(),
        &ImportOptions::default(),
        1,
    )
    .unwrap();
    let same = import_model(
        &d.0,
        "triangle.gltf",
        id,
        "A".into(),
        license(),
        &ImportOptions::default(),
        2,
    )
    .unwrap();
    assert_eq!(a.artifact_sha256, same.artifact_sha256);
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255]))
        .save(d.0.join("texture.png"))
        .unwrap();
    let b = import_model(
        &d.0,
        "triangle.gltf",
        id,
        "A".into(),
        license(),
        &ImportOptions::default(),
        3,
    )
    .unwrap();
    assert_eq!(a.id, b.id);
    assert_ne!(a.source_sha256, b.source_sha256);
    assert_ne!(a.artifact_sha256, b.artifact_sha256);
    assert!(d.0.join(a.artifact_path).exists());
}
#[test]
fn tampered_artifact_is_rejected() {
    let d = Directory::new();
    fixture(&d);
    let r = import_model(
        &d.0,
        "triangle.gltf",
        Uuid::new_v4(),
        "A".into(),
        license(),
        &ImportOptions::default(),
        1,
    )
    .unwrap();
    fs::write(d.0.join(&r.artifact_path), b"broken").unwrap();
    assert!(
        load_model(&d.0, &r)
            .unwrap_err()
            .to_string()
            .contains("HASH_MISMATCH")
    );
}
#[test]
fn invalid_indices_and_hierarchy_are_rejected() {
    let d = Directory::new();
    let mut f = fixture(&d);
    let mut bytes = fs::read(d.0.join("triangle.bin")).unwrap();
    bytes[100..102].copy_from_slice(&99u16.to_le_bytes());
    fs::write(d.0.join("triangle.bin"), bytes).unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
    fixture(&d);
    f["nodes"][0]["children"] = json!([0]);
    fs::write(d.0.join("triangle.gltf"), serde_json::to_vec(&f).unwrap()).unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
}
#[test]
fn uri_escape_and_network_are_rejected() {
    let d = Directory::new();
    let mut f = fixture(&d);
    for uri in [
        "../outside.bin",
        "https://example.invalid/buffer.bin",
        "file:///C:/secret.bin",
        "%2e%2e/outside.bin",
    ] {
        f["buffers"][0]["uri"] = uri.into();
        fs::write(d.0.join("triangle.gltf"), serde_json::to_vec(&f).unwrap()).unwrap();
        assert!(
            decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err(),
            "{uri}"
        );
    }
    for path in ["../scene.glb", "C:/scene.glb", "/scene.glb", "a\\b.glb"] {
        assert!(scoped_path(&d.0, path).is_err());
    }
}
#[test]
fn invalid_license_is_rejected_without_cache_writes() {
    let d = Directory::new();
    fixture(&d);
    let mut l = license();
    l.identifier.clear();
    assert!(
        import_model(
            &d.0,
            "triangle.gltf",
            Uuid::new_v4(),
            "A".into(),
            l,
            &ImportOptions::default(),
            1
        )
        .is_err()
    );
    assert!(!d.0.join(".torutgen").exists());
}
#[test]
fn real_cc0_glb_with_pbr_textures_imports() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/source-assets/avocado");
    let provenance: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("provenance.json")).unwrap()).unwrap();
    let bytes = fs::read(root.join("Avocado.glb")).unwrap();
    assert_eq!(hash(&bytes), provenance["sha256"].as_str().unwrap());
    let (m, deps) = decode_gltf(
        &root,
        "Avocado.glb",
        &ImportOptions {
            max_texture_size: 256,
        },
    )
    .unwrap();
    assert!(m.vertices.len() > 100 && m.indices.len() > 300);
    assert!(!m.textures.is_empty());
    assert!(m.materials.iter().any(|m| m.base_color_texture.is_some()));
    assert_eq!(deps, vec!["Avocado.glb"]);
}
#[test]
fn compiled_texture_checks_actual_dimensions_before_allocating() {
    use base64::Engine as _;
    let d = Directory::new();
    fixture(&d);
    let bytes = fs::read(d.0.join("texture.png")).unwrap();
    let mut texture = ModelTexture {
        name: "fixture".into(),
        width: 1,
        height: 1,
        png_base64: base64::engine::general_purpose::STANDARD.encode(bytes),
    };
    assert!(texture.decode().is_err());
    texture.width = 2;
    texture.height = 2;
    assert_eq!(texture.decode().unwrap().dimensions(), (2, 2));
    texture.width = 4097;
    assert!(texture.decode().is_err());
}
#[test]
fn malformed_external_images_and_required_extensions_are_rejected() {
    let d = Directory::new();
    let mut doc = fixture(&d);
    fs::write(d.0.join("texture.png"), b"not an image").unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
    fixture(&d);
    doc["extensionsRequired"] = json!(["KHR_draco_mesh_compression"]);
    fs::write(d.0.join("triangle.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
}
#[test]
fn scripts_have_immutable_revisions_and_reject_invalid_utf8() {
    let d = Directory::new();
    fs::write(d.0.join("game.rhai"), b"fn tick(ctx){#{actions:[]}}").unwrap();
    let old = import_file(
        &d.0,
        "game.rhai",
        Uuid::new_v4(),
        "Rules".into(),
        AssetKind::Script,
        license(),
        1,
    )
    .unwrap();
    let next = stage_script(
        &d.0,
        &old,
        "fn tick(ctx){#{actions:[#{op:\"move\",delta:[1,0,0]}]}}",
    )
    .unwrap();
    assert_eq!(old.id, next.id);
    assert_ne!(old.artifact_sha256, next.artifact_sha256);
    assert_eq!(
        load_bytes(&d.0, &old).unwrap(),
        fs::read(d.0.join("game.rhai")).unwrap()
    );
    fs::write(d.0.join("invalid.rhai"), [0xff, 0xfe]).unwrap();
    assert!(
        import_file(
            &d.0,
            "invalid.rhai",
            Uuid::new_v4(),
            "Bad".into(),
            AssetKind::Script,
            license(),
            1
        )
        .is_err()
    );
}
#[test]
fn standalone_texture_is_canonical_png_and_reloads() {
    let d = Directory::new();
    fixture(&d);
    let record = import_file(
        &d.0,
        "texture.png",
        Uuid::new_v4(),
        "Texture".into(),
        AssetKind::Texture,
        license(),
        1,
    )
    .unwrap();
    assert_eq!([record.metadata.width, record.metadata.height], [2, 2]);
    let bytes = load_bytes(&d.0, &record).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
}
fn wav() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend(b"RIFF");
    b.extend(40u32.to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(22050u32.to_le_bytes());
    b.extend(44100u32.to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(4u32.to_le_bytes());
    b.extend([0u8; 4]);
    b
}
#[test]
fn audio_validation_rejects_truncation_and_unsupported_encoding() {
    let mut b = wav();
    assert!(validate_wav(&b).unwrap() > 0.);
    for end in 0..b.len() {
        assert!(validate_wav(&b[..end]).is_err());
    }
    b[20] = 3;
    assert!(validate_wav(&b).is_err());
}
#[test]
fn resident_library_verifies_all_artifacts_and_shares_unchanged_models() {
    let d = Directory::new();
    fixture(&d);
    let r = import_model(
        &d.0,
        "triangle.gltf",
        Uuid::new_v4(),
        "A".into(),
        license(),
        &ImportOptions::default(),
        1,
    )
    .unwrap();
    let records = std::collections::BTreeMap::from([(r.id, r.clone())]);
    let a = AssetLibrary::load(&d.0, &records, None).unwrap();
    let b = AssetLibrary::load(&d.0, &records, Some(&a)).unwrap();
    assert!(std::sync::Arc::ptr_eq(
        &a.models[&r.id].model,
        &b.models[&r.id].model
    ));
    fs::write(d.0.join(&r.artifact_path), b"tampered").unwrap();
    assert!(AssetLibrary::load(&d.0, &records, None).is_err());
}
#[test]
fn artifact_identity_cannot_overwrite_an_export_executable() {
    let d = Directory::new();
    fs::write(d.0.join("rules.rhai"), "fn tick(ctx){#{actions:[]}}").unwrap();
    let mut r = import_file(
        &d.0,
        "rules.rhai",
        Uuid::new_v4(),
        "Rules".into(),
        AssetKind::Script,
        license(),
        1,
    )
    .unwrap();
    r.artifact_path = "torutgen-player.exe".into();
    assert!(r.validate().is_err());
}
#[test]
fn project_copy_preserves_sources_and_rejects_destination_conflicts() {
    let d = Directory::new();
    fixture(&d);
    let r = import_model(
        &d.0,
        "triangle.gltf",
        Uuid::new_v4(),
        "A".into(),
        license(),
        &ImportOptions::default(),
        1,
    )
    .unwrap();
    let records = std::collections::BTreeMap::from([(r.id, r.clone())]);
    let destination = Directory::new();
    assert_eq!(
        copy_project_files(&d.0, &destination.0, &records, "copy.scene.json").unwrap(),
        4
    );
    assert!(load_model(&destination.0, &r).is_ok());
    assert_eq!(
        fs::read(d.0.join("triangle.gltf")).unwrap(),
        fs::read(destination.0.join("triangle.gltf")).unwrap()
    );
    fs::write(destination.0.join("texture.png"), b"user-owned content").unwrap();
    assert!(copy_project_files(&d.0, &destination.0, &records, "copy.scene.json").is_err());
    assert_eq!(
        fs::read(destination.0.join("texture.png")).unwrap(),
        b"user-owned content"
    );
}
#[test]
fn accessor_and_name_bombs_are_rejected_before_collecting_geometry() {
    let d = Directory::new();
    let mut doc = fixture(&d);
    doc["accessors"][0]["count"] = json!(MAX_VERTICES + 1);
    fs::write(d.0.join("triangle.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
    let mut doc = fixture(&d);
    doc["nodes"][0]["name"] = json!("x".repeat(257));
    fs::write(d.0.join("triangle.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(decode_gltf(&d.0, "triangle.gltf", &ImportOptions::default()).is_err());
}
#[test]
fn streaming_preflight_bounds_nested_json_and_canonical_vectors() {
    let json = format!(
        "{{\"asset\":{{\"version\":\"2.0\"}},\"extras\":[{}0]}}",
        "0,".repeat(20000)
    );
    assert!(crate::preflight::gltf(json.as_bytes()).is_err());
    let model = format!("{{\"vertices\":[{}null]}}", "null,".repeat(MAX_VERTICES));
    assert!(crate::preflight::model(model.as_bytes()).is_err());
}
