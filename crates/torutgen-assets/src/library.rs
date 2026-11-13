//! Immutable, shared model resources. No mesh/image payload is copied with a scene.
use crate::*;
use anyhow::{Result, ensure};
use std::{collections::BTreeMap, path::Path, sync::Arc};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct ResidentModel {
    pub hash: String,
    pub model: Arc<ModelAsset>,
}
#[derive(Debug, Default, Clone)]
pub struct AssetLibrary {
    pub artifact_bytes: BTreeMap<Uuid, u64>,
    pub models: BTreeMap<Uuid, ResidentModel>,
    pub scripts: BTreeMap<Uuid, Arc<String>>,
    pub audio: BTreeMap<Uuid, Arc<Vec<u8>>>,
}
impl AssetLibrary {
    pub fn load(
        root: &Path,
        records: &BTreeMap<Uuid, AssetRecord>,
        previous: Option<&Self>,
    ) -> Result<Self> {
        ensure!(
            records.len() <= 4096,
            "ASSET_LIMIT: too many project assets"
        );
        let mut models = BTreeMap::new();
        let mut scripts = BTreeMap::new();
        let mut audio = BTreeMap::new();
        let mut total = 0u64;
        let mut artifact_bytes = BTreeMap::new();
        for (id, r) in records {
            r.validate()?;
            ensure!(*id == r.id, "ASSET_ID: record identity mismatch");
            let bytes = std::fs::metadata(scoped_path(root, &r.artifact_path)?)?.len();
            artifact_bytes.insert(*id, bytes);
            total += bytes;
            ensure!(
                total <= 512 * 1024 * 1024,
                "ASSET_LIMIT: project resident artifact budget 512 MiB"
            );
            if r.kind == AssetKind::Model {
                if let Some(old) = previous
                    .and_then(|p| p.models.get(id))
                    .filter(|m| m.hash == r.artifact_sha256)
                {
                    models.insert(*id, old.clone());
                } else {
                    models.insert(
                        *id,
                        ResidentModel {
                            hash: r.artifact_sha256.clone(),
                            model: Arc::new(load_model(root, r)?),
                        },
                    );
                }
            } else if r.kind == AssetKind::Script {
                let text = String::from_utf8(load_bytes(root, r)?)?;
                ensure!(text.len() <= 128 * 1024, "SCRIPT_LIMIT");
                scripts.insert(*id, Arc::new(text));
            } else if r.kind == AssetKind::Audio {
                let bytes = load_bytes(root, r)?;
                validate_wav(&bytes)?;
                audio.insert(*id, Arc::new(bytes));
            }
        }
        Ok(Self {
            artifact_bytes,
            models,
            scripts,
            audio,
        })
    }
    /// Merge an already validated worker resource without disk reads on the UI thread.
    pub fn merge_prepared(&self, record: &AssetRecord, prepared: &Self) -> Result<Self> {
        let mut next = self.clone();
        let id = record.id;
        let bytes = *prepared
            .artifact_bytes
            .get(&id)
            .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_READY: missing prepared resource"))?;
        next.artifact_bytes.insert(id, bytes);
        ensure!(
            next.artifact_bytes.len() <= 4096
                && next.artifact_bytes.values().copied().sum::<u64>() <= 512 * 1024 * 1024,
            "ASSET_LIMIT: merged project resident artifact budget"
        );
        next.models.remove(&id);
        next.scripts.remove(&id);
        next.audio.remove(&id);
        match record.kind {
            AssetKind::Model => {
                let model = prepared
                    .models
                    .get(&id)
                    .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_READY: missing model"))?;
                ensure!(
                    model.hash == record.artifact_sha256,
                    "ASSET_HASH: prepared model mismatch"
                );
                next.models.insert(id, model.clone());
            }
            AssetKind::Script => {
                next.scripts.insert(
                    id,
                    prepared
                        .scripts
                        .get(&id)
                        .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_READY: missing script"))?
                        .clone(),
                );
            }
            AssetKind::Audio => {
                next.audio.insert(
                    id,
                    prepared
                        .audio
                        .get(&id)
                        .ok_or_else(|| anyhow::anyhow!("ASSET_NOT_READY: missing audio"))?
                        .clone(),
                );
            }
            AssetKind::Texture => {}
        }
        Ok(next)
    }
}
