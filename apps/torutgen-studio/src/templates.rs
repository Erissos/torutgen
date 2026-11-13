use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use torutgen_core::Scene;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    Empty,
    HarvestRun,
    IslandRelay,
}
impl Template {
    pub fn title(self) -> &'static str {
        match self {
            Self::Empty => "Boş 3B proje",
            Self::HarvestRun => "Harvest Run · toplama oyunu",
            Self::IslandRelay => "Island Relay · platform oyunu",
        }
    }
    fn directory(self) -> Option<&'static str> {
        match self {
            Self::Empty => None,
            Self::HarvestRun => Some("harvest-run"),
            Self::IslandRelay => Some("island-relay"),
        }
    }
}
pub fn create(path: &Path, template: Template) -> Result<()> {
    ensure!(
        !path.exists(),
        "FILE_EXISTS: choose a new project filename; existing projects are preserved"
    );
    ensure!(
        path.file_name()
            .is_some_and(|name| name.to_string_lossy().ends_with(".scene.json")),
        "PROJECT_FILENAME: use a .scene.json filename"
    );
    let mut scene = Scene::default();
    scene.entities.clear();
    if let Some(name) = template.directory() {
        let executable = std::env::current_exe()?;
        let roots = [
            executable
                .parent()
                .unwrap_or(Path::new("."))
                .join("examples/playable"),
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/playable"),
        ];
        let directory = roots
            .into_iter()
            .map(|root| root.join(name))
            .find(|root| root.join("game.scene.json").is_file())
            .context("TEMPLATE_MISSING: restore bundled examples or choose Empty")?;
        scene = Scene::from_json(&crate::project::read_bounded(
            &directory.join("game.scene.json"),
        )?)?
        .0;
        scene.project_id = uuid::Uuid::new_v4();
        scene.revision = 0;
        scene.validate()?;
        torutgen_assets::AssetLibrary::load(&directory, &scene.assets, None)?;
        torutgen_assets::copy_project_files(
            &directory,
            path.parent().context("Project parent required")?,
            &scene.assets,
            path.file_name()
                .unwrap()
                .to_str()
                .context("PROJECT_FILENAME: filename must be Unicode")?,
        )?;
    }
    let (mut project, _) = crate::project::Project::open(path.to_path_buf())?;
    project.save(&scene)?;
    Ok(())
}
/// A selected project name always gets an independent, previously absent root.
/// The selector's `My Game.scene.json` means `My Game/game.scene.json`.
pub fn create_isolated(selected: &Path, template: Template) -> Result<PathBuf> {
    ensure!(
        !selected.exists(),
        "FILE_EXISTS: existing projects are preserved; choose a new name"
    );
    let name = selected
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".scene.json"))
        .context("PROJECT_FILENAME: use a name ending in .scene.json")?;
    ensure!(
        !name.is_empty() && !matches!(name, "." | ".."),
        "PROJECT_FILENAME: project name is empty or reserved"
    );
    let parent = std::path::absolute(selected.parent().context("Project parent missing")?)?;
    let canonical_parent = parent.canonicalize()?;
    let directory = parent.join(name);
    ensure!(directory.starts_with(&parent), "PROJECT_PATH");
    std::fs::create_dir(&directory).context("PROJECT_DIRECTORY_EXISTS: choose a new project name or open the existing project; no files were replaced")?;
    ensure!(
        directory.canonicalize()?.parent() == Some(canonical_parent.as_path()),
        "PROJECT_PATH: new root escapes its selected parent"
    );
    let path = directory.join("game.scene.json");
    create(&path,template).with_context(||format!("PROJECT_CREATE_INCOMPLETE: new directory {} is preserved; inspect it or choose a new name",directory.display()))?;
    Ok(path)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn different_templates_get_independent_roots_and_never_replace_sources() {
        let root = std::env::temp_dir().join(format!(
            "torutgen-template-isolated-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir(&root).unwrap();
        let first = create_isolated(&root.join("First.scene.json"), Template::HarvestRun).unwrap();
        let original = std::fs::read(first.parent().unwrap().join("assets/hazard.rhai")).unwrap();
        let second =
            create_isolated(&root.join("Second.scene.json"), Template::IslandRelay).unwrap();
        assert_ne!(first.parent(), second.parent());
        assert_eq!(
            std::fs::read(first.parent().unwrap().join("assets/hazard.rhai")).unwrap(),
            original
        );
        assert!(create_isolated(&root.join("First.scene.json"), Template::Empty).is_err());
        assert_eq!(
            std::fs::read(first.parent().unwrap().join("assets/hazard.rhai")).unwrap(),
            original
        );
        assert!(
            root.starts_with(std::env::temp_dir())
                && root
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .starts_with("torutgen-template-isolated-")
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn new_empty_project_has_fresh_identity_and_never_replaces_existing_file() {
        let root = std::env::temp_dir().join(format!("torutgen-template-{}", uuid::Uuid::new_v4()));
        let path = root.join("game.scene.json");
        create(&path, Template::Empty).unwrap();
        let original = std::fs::read(&path).unwrap();
        let scene = Scene::from_json(&original).unwrap().0;
        assert!(scene.entities.is_empty());
        assert!(create(&path, Template::HarvestRun).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert!(root.starts_with(std::env::temp_dir()));
        std::fs::remove_dir_all(root).unwrap();
    }
}
