//! Portable player export. No source tree, Studio, Python or Rust installation is needed to run it.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use torutgen_assets::{AssetLibrary, MAX_ARTIFACT_BYTES, hash, read_bounded, scoped_path};
use torutgen_core::Scene;
pub fn export(scene: &Scene, root: &Path, output: &Path, name: &str) -> Result<Value> {
    ensure!(
        !name.is_empty()
            && name.len() <= 64
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
        "BUILD_NAME: ASCII letters/numbers, - or _"
    );
    scene.validate()?;
    let library = AssetLibrary::load(root, &scene.assets, None)?;
    for source in library.scripts.values() {
        torutgen_runtime::validate_script(source)?;
    }
    let executable = std::env::current_exe()?
        .parent()
        .context("BUILD_PLAYER")?
        .join("torutgen-player.exe");
    ensure!(
        executable.is_file(),
        "BUILD_PLAYER: torutgen-player.exe must be next to Studio"
    );
    let mut command = std::process::Command::new(&executable);
    command.arg("--version");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let version = command
        .output()
        .context("BUILD_PLAYER: version probe failed")?;
    ensure!(
        version.status.success()
            && String::from_utf8_lossy(&version.stdout).trim()
                == format!("TÖRÜTGEN Player {}", env!("CARGO_PKG_VERSION")),
        "BUILD_VERSION: adjacent Player and Studio versions differ"
    );
    let player = read_bounded(&executable, 256 * 1024 * 1024)?;
    fs::create_dir_all(output)?;
    let output = output.canonicalize()?;
    let id = uuid::Uuid::new_v4();
    let staging = output.join(format!(".building-{id}"));
    fs::create_dir(&staging)?;
    let mut files = BTreeMap::new();
    let mut write = |relative: &str, bytes: &[u8]| -> Result<()> {
        torutgen_assets::validate_relative(relative)?;
        let path = staging.join(relative);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
        files.insert(relative.to_string(), hash(bytes));
        Ok(())
    };
    write("torutgen-player.exe", &player)?;
    write("game.scene.json", &serde_json::to_vec_pretty(scene)?)?;
    let mut licenses = String::from("TÖRÜTGEN game asset provenance\n\n");
    let mut total = player.len() as u64;
    for asset in scene.assets.values() {
        let bytes = read_bounded(
            &scoped_path(root, &asset.artifact_path)?,
            MAX_ARTIFACT_BYTES,
        )?;
        ensure!(
            hash(&bytes) == asset.artifact_sha256,
            "BUILD_HASH: {}",
            asset.name
        );
        total += bytes.len() as u64;
        ensure!(total <= 2 * 1024 * 1024 * 1024, "BUILD_LIMIT: 2 GiB");
        write(&asset.artifact_path, &bytes)?;
        licenses.push_str(&format!(
            "{} [{}]\nLicense: {}\n{}\n{}\nArtifact SHA256: {}\n\n",
            asset.name,
            asset.id,
            asset.license.identifier,
            asset.license.attribution,
            asset.license.source_url,
            asset.artifact_sha256
        ));
    }
    write("ASSET_LICENSES.txt", licenses.as_bytes())?;
    let notices = executable
        .parent()
        .unwrap()
        .join("THIRD_PARTY_LICENSES.txt");
    ensure!(
        notices.is_file(),
        "BUILD_NOTICES: create the versioned release or run quality/release.py --prepare-notices before exporting"
    );
    write(
        "THIRD_PARTY_LICENSES.txt",
        &read_bounded(&notices, 16 * 1024 * 1024)?,
    )?;
    write("Start-Game.cmd",b"@echo off\r\ncd /d \"%~dp0\"\r\n\"%~dp0torutgen-player.exe\" --project \"%~dp0game.scene.json\"\r\n")?;
    write("README.txt",b"Run Start-Game.cmd. WASD: move; Space: jump; F: interact; R: restart; Escape: close.\r\nNo Studio, Rust, Python or AI account is required. Only compiled project assets are loaded.\r\n")?;
    let manifest = json!({"product":"TÖRÜTGEN Game","engine_version":env!("CARGO_PKG_VERSION"),"target":"x86_64-pc-windows-msvc","project_id":scene.project_id,"source_revision":scene.revision,"input_scene_sha256":hash(&serde_json::to_vec_pretty(scene)?),"editor_source_assets_included":false,"script_format":"bounded Rhai source compiled at runtime load","source_git_commit":null,"source_state":"Uncommitted local development build; original Git bundle does not identify this executable","files":files,"asset_count":scene.assets.len(),"total_bytes":total});
    fs::write(
        staging.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let destination: PathBuf = output.join(format!("{name}-{id}"));
    fs::rename(&staging, &destination)?;
    Ok(
        json!({"directory":destination,"manifest":manifest,"executable":destination.join("torutgen-player.exe"),"project":destination.join("game.scene.json")}),
    )
}
