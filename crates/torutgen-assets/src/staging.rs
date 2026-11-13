//! Explicit native file-selection grant: copy a bounded dependency set, never overwrite sources.
use crate::*;
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, fs, io::Write, path::Path};

/// Only the native picker/drop path calls this. MCP import remains project-scoped.
/// `folder` must be a fresh destination; failed/cancelled work can leave this owned copy.
pub fn stage_selected_file(selected: &Path, root: &Path, folder: &str) -> Result<String> {
    validate_relative(folder)?;
    let selected = selected.canonicalize()?;
    let source_root = selected.parent().context("ASSET_PATH: source directory")?;
    let filename = selected
        .file_name()
        .context("ASSET_PATH: filename")?
        .to_str()
        .context("ASSET_PATH: UTF-8 filename required")?;
    validate_relative(filename)?;
    let bytes = read_bounded(&selected, MAX_SOURCE_BYTES)?;
    let mut files = BTreeMap::from([(filename.to_string(), bytes)]);
    let extension = selected
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ensure!(
        ["gltf", "glb", "png", "jpg", "jpeg", "rhai", "wav"].contains(&extension.as_str()),
        "ASSET_FORMAT: unsupported selected source"
    );
    if ["gltf", "glb"].contains(&extension.as_str()) {
        crate::preflight::gltf(&files[filename])?;
        let gltf = gltf::Gltf::from_slice(&files[filename])
            .context("ASSET_GLTF: invalid selected model")?;
        let uris = gltf
            .buffers()
            .filter_map(|buffer| match buffer.source() {
                gltf::buffer::Source::Uri(uri) => Some(uri),
                _ => None,
            })
            .chain(gltf.images().filter_map(|image| match image.source() {
                gltf::image::Source::Uri { uri, .. } => Some(uri),
                _ => None,
            }));
        for uri in uris {
            if uri.starts_with("data:") {
                continue;
            }
            let relative = percent_encoding::percent_decode_str(uri)
                .decode_utf8()?
                .into_owned();
            validate_relative(&relative)?;
            if !files.contains_key(&relative) {
                ensure!(files.len() < 193, "ASSET_LIMIT: dependency count");
                files.insert(
                    relative.clone(),
                    read_bounded(&scoped_path(source_root, &relative)?, MAX_SOURCE_BYTES)?,
                );
                ensure!(
                    files.values().map(|data| data.len() as u64).sum::<u64>() <= MAX_SOURCE_BYTES,
                    "ASSET_LIMIT: selected source/dependencies exceed 128 MiB"
                );
            }
        }
    }
    let root = root.canonicalize()?;
    // Validate each ancestor before creating inside it (including Windows junctions).
    let mut target = root.clone();
    let components: Vec<_> = Path::new(folder).components().collect();
    for (index, component) in components.iter().enumerate() {
        target.push(component);
        if index + 1 == components.len() {
            fs::create_dir(&target).context("ASSET_STAGE_CONFLICT: use a fresh destination")?;
        } else if !target.exists() {
            fs::create_dir(&target)?;
        }
        ensure!(
            target.canonicalize()?.starts_with(&root),
            "ASSET_PATH: staging directory escapes project"
        );
    }
    let target_root = target.canonicalize()?;
    for (relative, data) in files {
        let path = target_root.join(&relative);
        let mut parent = target_root.clone();
        for component in Path::new(&relative).parent().unwrap().components() {
            parent.push(component);
            if !parent.exists() {
                fs::create_dir(&parent)?;
            }
            ensure!(
                parent.canonicalize()?.starts_with(&target_root),
                "ASSET_PATH: dependency directory escapes staging"
            );
        }
        let mut output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        output.write_all(&data)?;
        output.sync_all()?;
    }
    Ok(format!("{folder}/{filename}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_copy_is_bounded_dependency_aware_and_never_overwrites() {
        let temporary =
            std::env::temp_dir().join(format!("torutgen-stage-{}", uuid::Uuid::new_v4()));
        let source = temporary.join("external");
        let project = temporary.join("project");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir(&project).unwrap();
        let text = "fn tick(ctx){#{actions:[]}}";
        fs::write(source.join("rules.rhai"), text).unwrap();
        let staged =
            stage_selected_file(&source.join("rules.rhai"), &project, "assets/imports/one")
                .unwrap();
        assert_eq!(fs::read_to_string(project.join(staged)).unwrap(), text);
        assert!(
            stage_selected_file(&source.join("rules.rhai"), &project, "assets/imports/one")
                .is_err()
        );
        assert_eq!(fs::read_to_string(source.join("rules.rhai")).unwrap(), text);
        fs::write(
            source.join("bad.gltf"),
            r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../secret.bin","byteLength":4}]}"#,
        )
        .unwrap();
        assert!(
            stage_selected_file(&source.join("bad.gltf"), &project, "assets/imports/bad").is_err()
        );
        assert!(!project.join("assets/imports/bad").exists());
        fs::write(source.join("mesh.bin"), [0u8; 4]).unwrap();
        fs::write(
            source.join("good.gltf"),
            r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"mesh.bin","byteLength":4}]}"#,
        )
        .unwrap();
        stage_selected_file(&source.join("good.gltf"), &project, "assets/imports/good").unwrap();
        assert!(project.join("assets/imports/good/mesh.bin").is_file());
        assert!(
            temporary.starts_with(std::env::temp_dir())
                && temporary
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("torutgen-stage-")
        );
        fs::remove_dir_all(temporary).unwrap();
    }
}
