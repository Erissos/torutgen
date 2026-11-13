use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub const MAX_SOURCE_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_ARTIFACT_BYTES: u64 = 256 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Model,
    Texture,
    Script,
    Audio,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetLicense {
    pub identifier: String,
    pub attribution: String,
    pub source_url: String,
}
impl AssetLicense {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.identifier.trim().is_empty()
                && self.identifier.len() <= 128
                && self.attribution.len() <= 4096
                && self.source_url.len() <= 2048,
            "ASSET_LICENSE: missing/oversized attribution"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub path: String,
    pub sha256: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AssetMetadata {
    pub vertices: usize,
    pub triangles: usize,
    pub textures: usize,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub width: u32,
    pub height: u32,
    pub duration_seconds: f32,
    pub warnings: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetRecord {
    pub id: Uuid,
    pub name: String,
    pub kind: AssetKind,
    pub source_path: String,
    pub source_sha256: String,
    pub artifact_path: String,
    pub artifact_sha256: String,
    pub dependencies: Vec<Dependency>,
    pub license: AssetLicense,
    pub revision: u64,
    #[serde(default)]
    pub metadata: AssetMetadata,
}
impl AssetRecord {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            !self.id.is_nil() && !self.name.trim().is_empty() && self.name.len() <= 256,
            "ASSET_RECORD: invalid identity/name"
        );
        validate_relative(&self.source_path)?;
        validate_relative(&self.artifact_path)?;
        ensure!(
            self.metadata.warnings.len() <= 64
                && self.metadata.warnings.iter().all(|w| w.len() <= 4096),
            "ASSET_METADATA: warning budget"
        );
        let extension = match self.kind {
            AssetKind::Model => "model.json",
            AssetKind::Texture => "png",
            AssetKind::Script => "rhai",
            AssetKind::Audio => "wav",
        };
        ensure!(
            self.artifact_path
                == format!(
                    ".torutgen/assets/{}/{}.{}",
                    self.id, self.artifact_sha256, extension
                ),
            "ASSET_PATH: artifact must use its immutable project-cache identity"
        );
        ensure!(
            self.metadata
                .bounds_min
                .iter()
                .chain(&self.metadata.bounds_max)
                .chain(std::iter::once(&self.metadata.duration_seconds))
                .all(|v| v.is_finite())
                && self.metadata.duration_seconds >= 0.
                && (0..3).all(|i| self.metadata.bounds_min[i] <= self.metadata.bounds_max[i]),
            "ASSET_METADATA: invalid bounds/duration"
        );
        for hash in [&self.source_sha256, &self.artifact_sha256] {
            ensure!(
                hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()),
                "ASSET_HASH: invalid SHA256"
            );
        }
        ensure!(
            self.dependencies.len() <= 256,
            "ASSET_LIMIT: too many dependencies"
        );
        for d in &self.dependencies {
            validate_relative(&d.path)?;
            ensure!(
                d.sha256.len() == 64 && d.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
                "ASSET_HASH: dependency SHA256"
            );
        }
        ensure!(
            !self.license.identifier.trim().is_empty()
                && self.license.identifier.len() <= 128
                && self.license.attribution.len() <= 4096
                && self.license.source_url.len() <= 2048,
            "ASSET_LICENSE: missing/oversized attribution"
        );
        Ok(())
    }
}
pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn validate_relative(text: &str) -> Result<()> {
    ensure!(
        !text.is_empty()
            && text.len() <= 1024
            && !text.contains(['\\', ':', '\0'])
            && !text.starts_with('/')
            && text.split('/').all(|p| !p.is_empty()
                && p != "."
                && p != ".."
                && !p.chars().any(char::is_control)),
        "ASSET_PATH: expected normalized project-relative path"
    );
    Ok(())
}
pub fn scoped_path(root: &Path, relative: &str) -> Result<PathBuf> {
    validate_relative(relative)?;
    let root = root.canonicalize()?;
    let path = root
        .join(relative)
        .canonicalize()
        .with_context(|| format!("ASSET_MISSING: {relative}"))?;
    ensure!(
        path.starts_with(root) && path.is_file(),
        "ASSET_PATH: path escapes project or is not a file"
    );
    Ok(path)
}
pub fn read_bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "ASSET_LIMIT: file exceeds {limit} bytes"
    );
    Ok(bytes)
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("ASSET_PATH: missing parent")?;
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".{}.tmp", Uuid::new_v4()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)?;
    let written = f.write_all(bytes).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = written {
        let _ = fs::remove_file(&temporary);
        return Err(e.into());
    }
    if let Err(e) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(e.into());
    }
    Ok(())
}
pub fn source_fingerprint(root: &Path, paths: &[String]) -> Result<(String, Vec<Dependency>)> {
    let mut deps = BTreeMap::new();
    for p in paths {
        let bytes = read_bounded(&scoped_path(root, p)?, MAX_SOURCE_BYTES)?;
        deps.insert(p.clone(), hash(&bytes));
    }
    let dependencies: Vec<_> = deps
        .into_iter()
        .map(|(path, sha256)| Dependency { path, sha256 })
        .collect();
    Ok((hash(&serde_json::to_vec(&dependencies)?), dependencies))
}
