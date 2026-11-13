//! Copy the files referenced by a project without overwriting unrelated destination content.
use crate::*;
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub fn copy_project_files(
    source: &Path,
    destination: &Path,
    records: &BTreeMap<uuid::Uuid, AssetRecord>,
    scene_filename: &str,
) -> Result<usize> {
    let source = source.canonicalize()?;
    fs::create_dir_all(destination)?;
    let destination = destination.canonicalize()?;
    if source == destination {
        return Ok(0);
    }
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut total = 0u64;
    for record in records.values() {
        record.validate()?;
        let artifact = scoped_path(&source, &record.artifact_path)?;
        files.insert(record.artifact_path.clone(), artifact);
        for relative in
            std::iter::once(&record.source_path).chain(record.dependencies.iter().map(|d| &d.path))
        {
            if source.join(relative).exists() {
                files.insert(relative.clone(), scoped_path(&source, relative)?);
            }
        }
    }
    // Check the entire destination set before creating any project file.
    for (relative, source_path) in &files {
        ensure!(
            relative != scene_filename,
            "PROJECT_COPY_CONFLICT: scene name collides with an asset source"
        );
        total += fs::metadata(source_path)?.len();
        ensure!(total <= 1024 * 1024 * 1024, "PROJECT_COPY_LIMIT: 1 GiB");
        let target = destination.join(relative);
        let mut parent = target.parent().context("PROJECT_COPY_PATH")?;
        while !parent.exists() {
            parent = parent.parent().context("PROJECT_COPY_PATH")?;
        }
        ensure!(
            parent.canonicalize()?.starts_with(&destination),
            "PROJECT_COPY_PATH: destination directory escapes project"
        );
        if target.exists() {
            ensure!(
                target.canonicalize()?.starts_with(&destination)
                    && target.is_file()
                    && hash(&read_bounded(&target, MAX_ARTIFACT_BYTES)?)
                        == hash(&read_bounded(source_path, MAX_ARTIFACT_BYTES)?),
                "PROJECT_COPY_CONFLICT: {relative} already exists with different content"
            );
        }
    }
    let mut copied = 0;
    for (relative, source_path) in files {
        let target = destination.join(&relative);
        if target.exists() {
            continue;
        }
        let mut parent = destination.clone();
        for component in Path::new(&relative).parent().unwrap().components() {
            parent.push(component);
            if !parent.exists() {
                fs::create_dir(&parent)?;
            }
            ensure!(
                parent.canonicalize()?.starts_with(&destination),
                "PROJECT_COPY_PATH: destination directory escapes project"
            );
        }
        let bytes = read_bounded(&source_path, MAX_ARTIFACT_BYTES)?;
        let mut output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&target)?;
        use std::io::Write;
        output.write_all(&bytes)?;
        output.sync_all()?;
        copied += 1;
    }
    Ok(copied)
}
