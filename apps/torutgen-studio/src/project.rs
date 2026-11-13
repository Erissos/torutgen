use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use torutgen_core::Scene;
use uuid::Uuid;

const MAX_BYTES: u64 = 32 * 1024 * 1024;
pub fn read_bounded(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_BYTES,
        "RESOURCE_LIMIT: project/recovery exceeds 32 MiB"
    );
    Ok(bytes)
}
pub fn fingerprint(path: &Path) -> Result<String> {
    if !path.exists() {
        return Ok("missing".into());
    }
    Ok(format!("{:x}", Sha256::digest(read_bounded(path)?)))
}
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    atomic_write_with(path, bytes, |from, to| fs::rename(from, to))
}
fn atomic_write_with(
    path: &Path,
    bytes: &[u8],
    replace: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut name = path
        .file_name()
        .context("Path must name a file")?
        .to_os_string();
    name.push(format!(".{}.tmp", Uuid::new_v4()));
    let temporary = path.with_file_name(name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let written = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    if let Err(error) = replace(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(error.into());
    }
    Ok(())
}
fn sidecar(path: &Path, suffix: &str) -> Result<PathBuf> {
    let mut name = path
        .file_name()
        .context("Project must name a file")?
        .to_os_string();
    name.push(suffix);
    Ok(path.with_file_name(name))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recovery {
    version: u32,
    base_fingerprint: String,
    scene: Scene,
}

pub struct Project {
    pub path: PathBuf,
    pub recovery_path: PathBuf,
    pub migrated: bool,
    source_schema: u64,
    pub warning: Option<String>,
    saved_scene: Scene,
    disk_fingerprint: String,
    recovery: Option<Recovery>,
    recovery_blocked: bool,
    checkpoint_revision: Option<u64>,
}
impl Project {
    pub fn open(path: PathBuf) -> Result<(Self, Scene)> {
        let disk_fingerprint = fingerprint(&path)?;
        let (scene, migrated) = if path.exists() {
            Scene::from_json(&read_bounded(&path)?)?
        } else {
            (Scene::default(), false)
        };
        let recovery_path = sidecar(&path, ".recovery.json")?;
        let mut recovery = None;
        let mut warning = None;
        let mut recovery_blocked = false;
        if recovery_path.exists() {
            let candidate = (|| -> Result<Recovery> {
                let mut value: serde_json::Value =
                    serde_json::from_slice(&read_bounded(&recovery_path)?)?;
                let (recovered, _) = Scene::from_json(&serde_json::to_vec(&value["scene"])?)?;
                value["scene"] = serde_json::to_value(recovered)?;
                let r: Recovery = serde_json::from_value(value)?;
                ensure!(r.version == 1, "Unsupported recovery version");
                r.scene.validate()?;
                Ok(r)
            })();
            match candidate {
                Ok(r)
                    if r.base_fingerprint == disk_fingerprint
                        && (disk_fingerprint == "missing"
                            || r.scene.project_id == scene.project_id)
                        && r.scene != scene =>
                {
                    recovery = Some(r)
                }
                Ok(_) => (),
                Err(error) => {
                    warning = Some(format!(
                        "Recovery sidecar preserved; could not validate: {error:#}"
                    ));
                    recovery_blocked = true;
                }
            }
        }
        let source_schema = if path.exists() {
            serde_json::from_slice::<serde_json::Value>(&read_bounded(&path)?)?["schema_version"]
                .as_u64()
                .unwrap_or(torutgen_core::SCHEMA_VERSION as u64)
        } else {
            torutgen_core::SCHEMA_VERSION as u64
        };
        Ok((
            Self {
                path,
                recovery_path,
                migrated,
                source_schema,
                warning,
                saved_scene: scene.clone(),
                disk_fingerprint,
                recovery,
                recovery_blocked,
                checkpoint_revision: None,
            },
            scene,
        ))
    }
    pub fn dirty(&self, scene: &Scene) -> bool {
        self.disk_fingerprint == "missing" || self.migrated || &self.saved_scene != scene
    }
    pub fn recovery_available(&self) -> bool {
        self.recovery.is_some()
    }
    pub fn save(&mut self, scene: &Scene) -> Result<()> {
        scene.validate()?;
        ensure!(
            fingerprint(&self.path)? == self.disk_fingerprint,
            "FILE_CONFLICT: project changed on disk; reopen it before saving"
        );
        if self.migrated && self.path.exists() {
            let backup = sidecar(
                &self.path,
                &format!(
                    ".schema{}-{}.backup.json",
                    self.source_schema,
                    Uuid::new_v4()
                ),
            )?;
            let original = read_bounded(&self.path)?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(backup)?;
            file.write_all(&original)?;
            file.sync_all()?;
        }
        atomic_write(&self.path, &serde_json::to_vec_pretty(scene)?)?;
        self.disk_fingerprint = fingerprint(&self.path)?;
        self.saved_scene = scene.clone();
        self.migrated = false;
        self.recovery = None;
        self.checkpoint_revision = None;
        Ok(())
    }
    pub fn checkpoint(&mut self, scene: &Scene) -> Result<bool> {
        if !self.dirty(scene) || self.checkpoint_revision == Some(scene.revision) {
            return Ok(false);
        }
        ensure!(
            self.recovery.is_none(),
            "RECOVERY_PENDING: restore the existing recovery or explicitly save before writing a new checkpoint"
        );
        ensure!(
            !self.recovery_blocked,
            "RECOVERY_BLOCKED: invalid sidecar was preserved; choose a different project path for new checkpoints"
        );
        let recovery = Recovery {
            version: 1,
            base_fingerprint: self.disk_fingerprint.clone(),
            scene: scene.clone(),
        };
        atomic_write(&self.recovery_path, &serde_json::to_vec(&recovery)?)?;
        self.checkpoint_revision = Some(scene.revision);
        Ok(true)
    }
    pub fn restore(&mut self) -> Result<Scene> {
        ensure!(
            fingerprint(&self.path)? == self.disk_fingerprint,
            "FILE_CONFLICT: project changed since it was opened"
        );
        let recovery = self
            .recovery
            .as_ref()
            .context("No compatible recovery snapshot")?;
        recovery.scene.validate()?;
        let scene = recovery.scene.clone();
        self.checkpoint_revision = Some(scene.revision);
        self.recovery = None;
        Ok(scene)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torutgen_core::{Command, Engine, STARTER_CUBE};
    struct Directory(PathBuf);
    impl Directory {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("torutgen-project-{}", Uuid::new_v4()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn failed_replace_keeps_destination_and_cleans_staging() {
        let dir = Directory::new();
        let path = dir.0.join("scene.json");
        fs::write(&path, b"original").unwrap();
        assert!(
            atomic_write_with(&path, b"replacement", |_, _| Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected"
            )))
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
    #[test]
    fn checkpoint_restores_without_overwriting_project() {
        let dir = Directory::new();
        let path = dir.0.join("scene.json");
        let (mut project, scene) = Project::open(path.clone()).unwrap();
        project.save(&scene).unwrap();
        let bytes = fs::read(&path).unwrap();
        let mut engine = Engine::new(scene).unwrap();
        engine
            .apply(
                0,
                &[Command::Rename {
                    id: STARTER_CUBE,
                    name: "Recovered".into(),
                }],
                false,
            )
            .unwrap();
        assert!(project.checkpoint(engine.scene()).unwrap());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let (mut reopened, _) = Project::open(path.clone()).unwrap();
        assert!(reopened.recovery_available());
        let restored = reopened.restore().unwrap();
        assert_eq!(&restored, engine.scene());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        reopened.save(&restored).unwrap();
        let (_, saved) = Project::open(path).unwrap();
        assert_eq!(saved, restored);
    }
    #[test]
    fn external_file_changes_block_save_and_stale_recovery() {
        let dir = Directory::new();
        let path = dir.0.join("scene.json");
        let (mut p, s) = Project::open(path.clone()).unwrap();
        p.save(&s).unwrap();
        let mut draft = s.clone();
        draft.revision = 1;
        p.checkpoint(&draft).unwrap();
        let mut other = s.clone();
        other.revision = 99;
        fs::write(&path, serde_json::to_vec(&other).unwrap()).unwrap();
        assert!(p.save(&draft).is_err());
        let (reopened, loaded) = Project::open(path).unwrap();
        assert!(!reopened.recovery_available());
        assert_eq!(loaded, other);
    }
    #[test]
    fn migration_is_read_only_until_save_and_preserves_backup() {
        let dir = Directory::new();
        let path = dir.0.join("old.json");
        let mut v = serde_json::to_value(Scene::default()).unwrap();
        v["schema_version"] = 1.into();
        for entity in v["entities"].as_object_mut().unwrap().values_mut() {
            let c = entity
                .as_object_mut()
                .unwrap()
                .remove("components")
                .unwrap();
            entity["transform"] = c["transform"].clone();
            entity["color"] = c["mesh_renderer"]["color"].clone();
            entity["kind"] = "cube".into();
        }
        v.as_object_mut().unwrap().remove("project_id");
        let bytes = serde_json::to_vec(&v).unwrap();
        fs::write(&path, &bytes).unwrap();
        let (mut p, s) = Project::open(path.clone()).unwrap();
        assert!(p.migrated);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        p.save(&s).unwrap();
        let backups: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains("backup"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(backups[0].path()).unwrap(), bytes);
    }
    #[test]
    fn corrupt_recovery_is_preserved_and_not_auto_overwritten() {
        let dir = Directory::new();
        let path = dir.0.join("scene.json");
        let recovery = sidecar(&path, ".recovery.json").unwrap();
        fs::write(&recovery, b"broken").unwrap();
        let (mut p, mut s) = Project::open(path).unwrap();
        s.revision = 1;
        assert!(p.warning.is_some());
        assert!(p.checkpoint(&s).is_err());
        assert_eq!(fs::read(recovery).unwrap(), b"broken");
    }
    #[test]
    fn missing_project_does_not_create_a_file_until_save() {
        let d = Directory::new();
        let path = d.0.join("new.json");
        let (mut p, s) = Project::open(path.clone()).unwrap();
        assert!(p.dirty(&s));
        assert!(!path.exists());
        p.save(&s).unwrap();
        assert!(path.exists());
        assert!(!p.dirty(&s));
    }
    #[test]
    fn schema2_source_and_recovery_migrate_without_losing_original() {
        let d = Directory::new();
        let path = d.0.join("old.scene.json");
        let original = include_bytes!("../../../examples/primitive-study.scene.json");
        fs::write(&path, original).unwrap();
        let mut old: serde_json::Value = serde_json::from_slice(original).unwrap();
        old["revision"] = 42.into();
        let recovery = serde_json::json!({"version":1,"base_fingerprint":fingerprint(&path).unwrap(),"scene":old});
        let sidecar_path = sidecar(&path, ".recovery.json").unwrap();
        fs::write(&sidecar_path, serde_json::to_vec(&recovery).unwrap()).unwrap();
        let (mut p, _) = Project::open(path.clone()).unwrap();
        assert!(p.recovery_available());
        let restored = p.restore().unwrap();
        assert_eq!(restored.revision, 42);
        assert_eq!(restored.schema_version, torutgen_core::SCHEMA_VERSION);
        assert_eq!(fs::read(&path).unwrap(), original);
        p.save(&restored).unwrap();
        assert!(
            fs::read_dir(&d.0)
                .unwrap()
                .flatten()
                .any(|e| e.file_name().to_string_lossy().contains("schema2-"))
        );
    }
    #[test]
    fn pending_valid_recovery_is_not_overwritten_by_new_edits() {
        let d = Directory::new();
        let path = d.0.join("test.scene.json");
        let (mut p, mut s) = Project::open(path.clone()).unwrap();
        p.save(&s).unwrap();
        s.revision = 1;
        p.checkpoint(&s).unwrap();
        let (mut reopened, mut original) = Project::open(path).unwrap();
        let before = fs::read(&reopened.recovery_path).unwrap();
        original.revision = 2;
        assert!(reopened.checkpoint(&original).is_err());
        assert_eq!(fs::read(&reopened.recovery_path).unwrap(), before);
    }
}
