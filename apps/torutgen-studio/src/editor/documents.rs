//! Local working copies: changing selection never discards text or silently rebases its hash.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use uuid::Uuid;

const MAX_DOCUMENTS: usize = 4096;
const MAX_DIRTY: usize = 64;
const MAX_TEXT: usize = 128 * 1024;
const MAX_TOTAL: usize = 4 * 1024 * 1024;
const MAX_JOURNAL: u64 = 12 * 1024 * 1024;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(super) enum Kind {
    #[default]
    Script,
    Entity,
    Component {
        component: torutgen_core::ComponentType,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Document {
    #[serde(default)]
    pub kind: Kind,
    pub scope: String,
    pub project_id: Uuid,
    pub asset_id: Option<Uuid>,
    pub name: String,
    pub source_path: String,
    pub text: String,
    pub original: String,
    pub source_hash: String,
    pub edited_ms: u64,
}
impl Document {
    pub fn dirty(&self) -> bool {
        if self.text == self.original {
            return false;
        }
        if !self.text.contains("\r\n") && !self.original.contains("\r\n") {
            return true;
        }
        self.text.replace("\r\n", "\n") != self.original.replace("\r\n", "\n")
    }
    fn key(&self) -> String {
        let base = Self::key_for(
            &self.scope,
            self.project_id,
            self.asset_id,
            &self.source_path,
        );
        match self.kind {
            Kind::Script => base,
            Kind::Entity => format!("{base}\nentity"),
            Kind::Component { component } => format!("{base}\ncomponent:{component:?}"),
        }
    }
    fn key_for(scope: &str, project: Uuid, asset: Option<Uuid>, _path: &str) -> String {
        format!(
            "{scope}\n{project}\n{}",
            asset
                .map(|id| id.to_string())
                .unwrap_or_else(|| "new".into())
        )
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.scope.len() <= 4096 && self.name.len() <= 256 && self.source_path.len() <= 4096,
            "DRAFT_LIMIT: document metadata"
        );
        ensure!(
            self.text.len()
                <= if self.kind == Kind::Entity {
                    2 * 1024 * 1024
                } else {
                    MAX_TEXT
                }
                && self.original.len()
                    <= if self.kind == Kind::Entity {
                        2 * 1024 * 1024
                    } else {
                        MAX_TEXT
                    },
            "DRAFT_LIMIT: text exceeds document-kind budget"
        );
        ensure!(
            self.source_hash.is_empty()
                || (self.source_hash.len() == 64
                    && self.source_hash.bytes().all(|c| c.is_ascii_hexdigit())),
            "DRAFT_INVALID: source hash"
        );
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: u32,
    documents: Vec<Document>,
}
#[derive(Default)]
pub(super) struct Documents {
    entries: BTreeMap<String, Document>,
    journal: Option<PathBuf>,
    persisted: Vec<u8>,
    pub warnings: Vec<String>,
}
pub(super) fn scope(path: &Path) -> String {
    let path = path
        .canonicalize()
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf());
    let value = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        value.to_lowercase()
    } else {
        value
    }
}
impl Documents {
    pub fn open(directory: &Path) -> Self {
        let directory = directory.join("working-copies");
        let mut store = Self {
            journal: Some(directory.join(format!("{}.json", Uuid::new_v4()))),
            ..Default::default()
        };
        let mut files = std::fs::read_dir(&directory)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect::<Vec<_>>();
        files.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
        // Old journals are preserved. Read only a bounded set; a fresh session writes its own file.
        if files.len() > 128 {
            store
                .warnings
                .push("128'den fazla taslak günlüğü var; son 128 kayıt incelendi.".into());
            files = files.split_off(files.len() - 128);
        }
        for path in files {
            let restored = (|| -> Result<Vec<Document>> {
                use std::io::Read;
                let mut bytes = Vec::new();
                std::fs::File::open(&path)?
                    .take(MAX_JOURNAL + 1)
                    .read_to_end(&mut bytes)?;
                ensure!(
                    bytes.len() as u64 <= MAX_JOURNAL,
                    "DRAFT_LIMIT: journal size"
                );
                let journal: Journal = serde_json::from_slice(&bytes)?;
                ensure!(
                    matches!(journal.version, 1 | 2) && journal.documents.len() <= MAX_DOCUMENTS,
                    "DRAFT_INVALID: journal version/count"
                );
                let mut total = 0;
                for d in &journal.documents {
                    d.validate()?;
                    total += d.text.len() + d.original.len();
                }
                ensure!(total <= MAX_TOTAL, "DRAFT_LIMIT: working copies");
                Ok(journal.documents)
            })();
            match restored {
                Ok(documents) => {
                    for document in documents {
                        let key = document.key();
                        if store
                            .entries
                            .get(&key)
                            .is_none_or(|old| old.edited_ms <= document.edited_ms)
                        {
                            store.entries.insert(key, document);
                        }
                    }
                }
                Err(error) => store.warnings.push(format!(
                    "Taslak günlüğü korunuyor: {}: {error:#}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
            store.trim();
        }
        store.trim();
        store
    }
    fn trim(&mut self) {
        if self.entries.len() > MAX_DOCUMENTS || self.total() > MAX_TOTAL {
            self.warnings.push("Taslak toplamı sınırı aşıyor; en yeni çalışma kopyaları yüklendi. Eski günlükler korundu.".into());
            let mut documents = std::mem::take(&mut self.entries)
                .into_values()
                .collect::<Vec<_>>();
            documents.sort_by_key(|d| std::cmp::Reverse(d.edited_ms));
            for document in documents {
                if self.entries.len() < MAX_DOCUMENTS
                    && self.total() + document.text.len() + document.original.len() <= MAX_TOTAL
                {
                    self.entries.insert(document.key(), document);
                }
            }
        }
    }
    fn total(&self) -> usize {
        self.entries
            .values()
            .map(|d| d.text.len() + d.original.len())
            .sum()
    }
    pub fn get(
        &self,
        scope: &str,
        project: Uuid,
        asset: Option<Uuid>,
        path: &str,
    ) -> Option<&Document> {
        self.entries
            .get(&Document::key_for(scope, project, asset, path))
    }
    pub fn get_entity(&self, scope: &str, project: Uuid, id: Uuid) -> Option<&Document> {
        self.entries.get(&format!(
            "{}\nentity",
            Document::key_for(scope, project, Some(id), "")
        ))
    }
    pub fn accept_entity(
        &mut self,
        scope: &str,
        project: Uuid,
        id: Uuid,
        expected_text_hash: &str,
    ) {
        if let Some(document) = self.entries.get_mut(&format!(
            "{}\nentity",
            Document::key_for(scope, project, Some(id), "")
        )) && torutgen_assets::hash(document.text.as_bytes()) == expected_text_hash
        {
            document.text.clear();
            document.original.clear();
            document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
        }
    }
    pub fn get_component(
        &self,
        scope: &str,
        project: Uuid,
        entity: Uuid,
        component: torutgen_core::ComponentType,
    ) -> Option<&Document> {
        self.entries.get(&format!(
            "{}\ncomponent:{component:?}",
            Document::key_for(scope, project, Some(entity), "")
        ))
    }
    pub fn discard_component(
        &mut self,
        scope: &str,
        project: Uuid,
        entity: Uuid,
        component: torutgen_core::ComponentType,
    ) {
        if let Some(document) = self.entries.get_mut(&format!(
            "{}\ncomponent:{component:?}",
            Document::key_for(scope, project, Some(entity), "")
        )) {
            document.text.clear();
            document.original.clear();
            document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
        }
    }
    pub fn accept_components(&mut self, scope: &str, project: Uuid, scene: &torutgen_core::Scene) {
        for document in self
            .entries
            .values_mut()
            .filter(|d| d.scope == scope && d.project_id == project && d.dirty())
        {
            if let Kind::Component { component } = document.kind
                && let Some(entity) = document.asset_id
                && let Ok(current) = super::production::component_value(scene, entity, component)
                && let (Ok(current), Ok(edited)) = (
                    serde_json::from_value::<torutgen_core::Component>(current),
                    serde_json::from_str::<torutgen_core::Component>(&document.text),
                )
                && current == edited
            {
                document.text.clear();
                document.original.clear();
                document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
            }
        }
    }
    pub fn put(&mut self, mut document: Document) -> Result<()> {
        document.validate()?;
        if !document.dirty() {
            document.text.clear();
            document.original.clear();
        }
        let key = document.key();
        if self.entries.get(&key).is_some_and(|old| {
            let mut next = document.clone();
            next.edited_ms = old.edited_ms;
            *old == next
        }) {
            return Ok(());
        }
        ensure!(
            !document.dirty()
                || self.entries.get(&key).is_some_and(|d| d.dirty())
                || self.entries.values().filter(|d| d.dirty()).count() < MAX_DIRTY,
            "DRAFT_LIMIT: at most 64 unsaved working copies"
        );
        let old_size = self
            .entries
            .get(&key)
            .map(|d| d.text.len() + d.original.len())
            .unwrap_or(0);
        ensure!(
            self.entries.contains_key(&key) || self.entries.len() < MAX_DOCUMENTS,
            "DRAFT_LIMIT: working-copy metadata limit"
        );
        ensure!(
            self.total() - old_size + document.text.len() + document.original.len() <= MAX_TOTAL,
            "DRAFT_LIMIT: working copies exceed 4 MiB"
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            .min(u64::MAX as u128) as u64;
        // Clean records are tombstones. A saved/discarded draft must not return from an older journal.
        document.edited_ms = now.max(
            self.entries
                .get(&key)
                .map(|d| d.edited_ms.saturating_add(1))
                .unwrap_or(0),
        );
        self.entries.insert(key, document);
        Ok(())
    }
    pub fn dirty_count(&self, scope: &str, project: Uuid) -> usize {
        self.entries
            .values()
            .filter(|d| d.scope == scope && d.project_id == project && d.dirty())
            .count()
    }
    pub fn dirty(&self, scope: &str, project: Uuid) -> Vec<Document> {
        self.entries
            .values()
            .filter(|d| d.scope == scope && d.project_id == project && d.dirty())
            .cloned()
            .collect()
    }
    pub fn accept(&mut self, scope: &str, project: Uuid, asset: Uuid, text: &str, hash: &str) {
        if let Some(document) =
            self.entries
                .get_mut(&Document::key_for(scope, project, Some(asset), ""))
            && document.text.replace("\r\n", "\n") == text
        {
            document.original.clear();
            document.text.clear();
            document.source_hash = hash.into();
            document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
        }
    }
    pub fn discard(&mut self, scope: &str, project: Uuid, asset: Option<Uuid>) {
        for document in self.entries.values_mut().filter(|d| {
            d.scope == scope
                && d.project_id == project
                && d.asset_id == asset
                && d.kind == Kind::Script
        }) {
            document.text.clear();
            document.original.clear();
            document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
        }
    }
    pub fn flush(&mut self) -> Result<()> {
        let Some(path) = &self.journal else {
            return Ok(());
        };
        if self.entries.is_empty() {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Journal {
            version: 2,
            documents: self.entries.values().cloned().collect(),
        })?;
        ensure!(
            bytes.len() as u64 <= MAX_JOURNAL,
            "DRAFT_LIMIT: encoded working-copy journal exceeds 12 MiB; previous checkpoint preserved"
        );
        if bytes != self.persisted {
            crate::project::atomic_write(path, &bytes)
                .context("DRAFT_SAVE_FAILED: working copy could not be checkpointed")?;
            self.persisted = bytes;
        }
        Ok(())
    }
    pub fn accept_new(&mut self, scope: &str, project: Uuid, path: &str, text: &str) {
        if let Some(document) = self
            .entries
            .get_mut(&Document::key_for(scope, project, None, ""))
            && document.source_path == path
            && document.text.replace("\r\n", "\n") == text
        {
            document.text.clear();
            document.original.clear();
            document.edited_ms = document.edited_ms.saturating_add(1).max(now_ms());
        }
    }
}
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(u64::MAX as u128) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    fn document(scope: &str, asset: Uuid) -> Document {
        Document {
            kind: Kind::Script,
            scope: scope.into(),
            project_id: Uuid::from_u128(1),
            asset_id: Some(asset),
            name: "Rules".into(),
            source_path: "assets/rules.rhai".into(),
            text: "edited".into(),
            original: "original".into(),
            source_hash: "a".repeat(64),
            edited_ms: 0,
        }
    }
    #[test]
    fn switching_documents_and_project_copies_preserves_text_and_base_hash() {
        let mut store = Documents::default();
        let id = Uuid::from_u128(2);
        store.put(document("first", id)).unwrap();
        let mut second = document("second", id);
        second.text = "other".into();
        store.put(second).unwrap();
        let first = store
            .get("first", Uuid::from_u128(1), Some(id), "")
            .unwrap();
        assert_eq!(first.text, "edited");
        assert_eq!(first.source_hash, "a".repeat(64));
        assert_eq!(store.dirty("first", Uuid::from_u128(1)).len(), 1);
    }
    #[test]
    fn wrong_saved_content_does_not_clear_a_working_copy() {
        let mut store = Documents::default();
        let d = document("first", Uuid::from_u128(2));
        store.put(d.clone()).unwrap();
        store.accept("first", d.project_id, d.asset_id.unwrap(), "different", "b");
        assert_eq!(store.dirty("first", d.project_id).len(), 1);
        store.accept(
            "first",
            d.project_id,
            d.asset_id.unwrap(),
            "edited",
            &"b".repeat(64),
        );
        assert!(store.dirty("first", d.project_id).is_empty());
    }
    #[test]
    fn recovery_restores_text_and_discard_tombstones_prevent_resurrection() {
        let directory = std::env::temp_dir().join(format!("torutgen-drafts-{}", Uuid::new_v4()));
        let d = document("first", Uuid::from_u128(2));
        let mut store = Documents::open(&directory);
        store.put(d.clone()).unwrap();
        store.flush().unwrap();
        let mut recovered = Documents::open(&directory);
        assert_eq!(recovered.dirty("first", d.project_id)[0].text, "edited");
        recovered.discard("first", d.project_id, d.asset_id);
        recovered.flush().unwrap();
        assert!(
            Documents::open(&directory)
                .dirty("first", d.project_id)
                .is_empty()
        );
        assert!(directory.starts_with(std::env::temp_dir()));
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn resource_limit_rejection_preserves_previous_buffer() {
        let mut store = Documents::default();
        let d = document("first", Uuid::from_u128(2));
        store.put(d.clone()).unwrap();
        let mut huge = d.clone();
        huge.text = "x".repeat(MAX_TEXT + 1);
        assert!(store.put(huge).is_err());
        assert_eq!(store.dirty("first", d.project_id)[0].text, d.text);
    }
    #[test]
    fn entity_journal_is_distinct_and_only_matching_ack_clears_it() {
        let directory =
            std::env::temp_dir().join(format!("torutgen-entity-journal-{}", Uuid::new_v4()));
        let script = document("first", Uuid::from_u128(2));
        let mut entity = script.clone();
        entity.kind = Kind::Entity;
        entity.text = "entity draft".into();
        let mut store = Documents::open(&directory);
        store.put(script.clone()).unwrap();
        store.put(entity.clone()).unwrap();
        store.flush().unwrap();
        let mut recovered = Documents::open(&directory);
        assert_eq!(recovered.dirty("first", entity.project_id).len(), 2);
        recovered.accept_entity(
            "first",
            entity.project_id,
            entity.asset_id.unwrap(),
            "wrong",
        );
        assert!(
            recovered
                .get_entity("first", entity.project_id, entity.asset_id.unwrap())
                .unwrap()
                .dirty()
        );
        recovered.accept_entity(
            "first",
            entity.project_id,
            entity.asset_id.unwrap(),
            &torutgen_assets::hash(entity.text.as_bytes()),
        );
        recovered.flush().unwrap();
        let final_store = Documents::open(&directory);
        assert!(
            !final_store
                .get_entity("first", entity.project_id, entity.asset_id.unwrap())
                .unwrap()
                .dirty()
        );
        assert_eq!(
            final_store
                .get("first", entity.project_id, entity.asset_id, "")
                .unwrap()
                .text,
            script.text
        );
        // Version-1 journals written by the preceding release remain readable.
        let old = Journal {
            version: 1,
            documents: vec![document("old", Uuid::from_u128(3))],
        };
        std::fs::write(
            directory.join("working-copies/old.json"),
            serde_json::to_vec(&old).unwrap(),
        )
        .unwrap();
        assert_eq!(
            Documents::open(&directory)
                .dirty("old", entity.project_id)
                .len(),
            1
        );
        assert!(directory.starts_with(std::env::temp_dir()));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
