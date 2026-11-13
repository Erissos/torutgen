//! Scripts, images and PCM audio share immutable project-scoped resource contracts.
use crate::*;
use anyhow::{Context, Result, ensure};
use std::{io::Cursor, path::Path};
use uuid::Uuid;
pub fn new_script_record(
    root: &Path,
    filename: &str,
    text: &str,
    name: String,
    license: AssetLicense,
) -> Result<AssetRecord> {
    validate_script_filename(filename)?;
    license.validate()?;
    let id = Uuid::new_v4();
    let digest = hash(text.as_bytes());
    let old = AssetRecord {
        id,
        name,
        kind: AssetKind::Script,
        source_path: filename.into(),
        source_sha256: digest.clone(),
        artifact_path: format!(".torutgen/assets/{id}/{digest}.rhai"),
        artifact_sha256: digest,
        dependencies: Vec::new(),
        license,
        revision: 0,
        metadata: Default::default(),
    };
    stage_script(root, &old, text)
}
fn validate_script_filename(filename: &str) -> Result<()> {
    validate_relative(filename)?;
    ensure!(
        filename.starts_with("assets/")
            && filename.ends_with(".rhai")
            && filename.split('/').all(|p| !p.starts_with('.')),
        "SCRIPT_PATH: create scripts under assets/ with a .rhai extension"
    );
    Ok(())
}
pub fn write_new_script(root: &Path, filename: &str, text: &str) -> Result<()> {
    use std::io::Write;
    validate_script_filename(filename)?;
    ensure!(text.len() <= 128 * 1024, "SCRIPT_LIMIT");
    let root = root.canonicalize()?;
    let mut parent = root.clone();
    let relative = Path::new(filename);
    for component in relative.parent().unwrap().components() {
        parent.push(component);
        if !parent.exists() {
            std::fs::create_dir(&parent)?;
        }
        ensure!(
            parent.canonicalize()?.starts_with(&root),
            "SCRIPT_PATH: source directory escapes project"
        );
    }
    let target = root.join(relative);
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&target)
        .map_err(|e| {
            anyhow::anyhow!("SCRIPT_CREATE: cannot create new source without overwriting: {e}")
        })?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    Ok(())
}
pub fn stage_script(root: &Path, old: &AssetRecord, text: &str) -> Result<AssetRecord> {
    ensure!(
        old.kind == AssetKind::Script && text.len() <= 128 * 1024,
        "SCRIPT_LIMIT: source"
    );
    old.validate()?;
    let bytes = text.replace("\r\n", "\n").into_bytes();
    let digest = hash(&bytes);
    let filename = format!("{digest}.rhai");
    let output = crate::import::artifact_output(root, old.id, &filename)?;
    if output.exists() {
        ensure!(
            hash(&read_bounded(&output, 128 * 1024)?) == digest,
            "ASSET_CACHE_CONFLICT"
        );
    } else {
        atomic_write(&output, &bytes)?;
    }
    let mut record = old.clone();
    record.revision = old.revision.checked_add(1).context("ASSET_REVISION")?;
    record.source_sha256 = hash(text.as_bytes());
    record.artifact_sha256 = digest;
    record.artifact_path = format!(".torutgen/assets/{}/{filename}", old.id);
    record.dependencies = vec![Dependency {
        path: old.source_path.clone(),
        sha256: record.source_sha256.clone(),
    }];
    record.validate()?;
    Ok(record)
}
pub fn import_file(
    root: &Path,
    source: &str,
    id: Uuid,
    name: String,
    kind: AssetKind,
    license: AssetLicense,
    revision: u64,
) -> Result<AssetRecord> {
    ensure!(kind != AssetKind::Model, "ASSET_KIND: use model importer");
    license.validate()?;
    ensure!(
        !id.is_nil() && !name.trim().is_empty() && name.len() <= 256,
        "ASSET_RECORD: identity/name"
    );
    let bytes = read_bounded(&scoped_path(root, source)?, 16 * 1024 * 1024)?;
    let mut metadata = AssetMetadata::default();
    let (artifact, extension) = match kind {
        AssetKind::Script => {
            ensure!(
                bytes.len() <= 128 * 1024,
                "SCRIPT_LIMIT: source exceeds 128 KiB"
            );
            let text = std::str::from_utf8(&bytes).context("SCRIPT_UTF8")?;
            ensure!(!text.contains('\0'), "SCRIPT_UTF8: NUL");
            (text.replace("\r\n", "\n").into_bytes(), "rhai")
        }
        AssetKind::Texture => {
            let mut reader = image::ImageReader::new(Cursor::new(&bytes)).with_guessed_format()?;
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(4096);
            limits.max_image_height = Some(4096);
            limits.max_alloc = Some(128 * 1024 * 1024);
            reader.limits(limits);
            let image = reader.decode()?.to_rgba8();
            metadata.width = image.width();
            metadata.height = image.height();
            let mut output = Cursor::new(Vec::new());
            image.write_to(&mut output, image::ImageFormat::Png)?;
            (output.into_inner(), "png")
        }
        AssetKind::Audio => {
            metadata.duration_seconds = validate_wav(&bytes)?;
            (bytes.clone(), "wav")
        }
        AssetKind::Model => unreachable!(),
    };
    let source_sha256 = hash(&bytes);
    let artifact_sha256 = hash(&artifact);
    let filename = format!("{artifact_sha256}.{extension}");
    let output = crate::import::artifact_output(root, id, &filename)?;
    if output.exists() {
        ensure!(
            hash(&read_bounded(&output, MAX_ARTIFACT_BYTES)?) == artifact_sha256,
            "ASSET_CACHE_CONFLICT"
        );
    } else {
        atomic_write(&output, &artifact)?;
    }
    let record = AssetRecord {
        id,
        name,
        kind,
        source_path: source.into(),
        source_sha256: source_sha256.clone(),
        artifact_path: format!(".torutgen/assets/{id}/{filename}"),
        artifact_sha256,
        dependencies: vec![Dependency {
            path: source.into(),
            sha256: source_sha256,
        }],
        license,
        revision,
        metadata,
    };
    record.validate()?;
    Ok(record)
}
pub fn load_bytes(root: &Path, record: &AssetRecord) -> Result<Vec<u8>> {
    record.validate()?;
    let bytes = read_bounded(
        &scoped_path(root, &record.artifact_path)?,
        MAX_ARTIFACT_BYTES,
    )?;
    ensure!(
        hash(&bytes) == record.artifact_sha256,
        "ASSET_HASH_MISMATCH: {}",
        record.name
    );
    Ok(bytes)
}
pub fn validate_wav(bytes: &[u8]) -> Result<f32> {
    ensure!(
        bytes.len() >= 44 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "AUDIO_FORMAT: expected RIFF WAV"
    );
    let u16_at = |i| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    ensure!(
        u32_at(4) as usize + 8 == bytes.len(),
        "AUDIO_FORMAT: RIFF size"
    );
    let mut cursor = 12;
    let mut rate = None;
    let mut data = 0usize;
    while cursor + 8 <= bytes.len() {
        let size = u32_at(cursor + 4) as usize;
        let start = cursor + 8;
        let end = start.checked_add(size).context("AUDIO_FORMAT: overflow")?;
        ensure!(end <= bytes.len(), "AUDIO_FORMAT: truncated chunk");
        match &bytes[cursor..cursor + 4] {
            b"fmt " => {
                ensure!(
                    size >= 16
                        && u16_at(start) == 1
                        && (1..=2).contains(&u16_at(start + 2))
                        && u16_at(start + 14) == 16,
                    "AUDIO_FORMAT: PCM16 mono/stereo only"
                );
                let samples = u32_at(start + 4);
                let channels = u16_at(start + 2) as u32;
                ensure!(
                    (8000..=96000).contains(&samples)
                        && u32_at(start + 8) == samples * channels * 2
                        && u16_at(start + 12) as u32 == channels * 2,
                    "AUDIO_FORMAT: sample rate/alignment"
                );
                rate = Some(samples * channels * 2);
            }
            b"data" => data += size,
            _ => {}
        }
        cursor = end + size % 2;
    }
    let rate = rate.context("AUDIO_FORMAT: missing fmt")?;
    ensure!(
        data > 0 && data.is_multiple_of(2),
        "AUDIO_FORMAT: missing/unaligned samples"
    );
    let duration = data as f32 / rate as f32;
    ensure!(duration <= 60., "AUDIO_LIMIT: audio exceeds 60 seconds");
    Ok(duration)
}
