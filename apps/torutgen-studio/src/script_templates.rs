//! The same validated starter snippets are discoverable by external agents and Studio.
use serde::Serialize;
#[derive(Serialize)]
pub struct Starter {
    pub id: &'static str,
    pub title: &'static str,
    pub filename: &'static str,
    pub source: &'static str,
    pub requirements: &'static [&'static str],
    pub notes: &'static str,
}
pub const STARTERS: &[Starter] = &[
    Starter {
        id: "empty",
        title: "Boş davranış",
        filename: "assets/behavior.rhai",
        source: "fn tick(ctx) {\n    return #{actions:[]};\n}\n",
        requirements: &["behavior"],
        notes: "Her sabit simülasyon adımında tick çağrılır. Başlangıç kodu kaynak dosyaya ancak Oluştur ile yazılır.",
    },
    Starter {
        id: "spin",
        title: "Sürekli dönüş",
        filename: "assets/spin.rhai",
        source: "fn tick(ctx) {\n    return #{actions:[#{op:\"rotate\",degrees:[0.0,60.0*ctx.dt,0.0]}]};\n}\n",
        requirements: &["behavior"],
        notes: "Bağlı nesneyi saniyede 60 derece döndürür. Kaynak sahnenin dönüşümü Play sırasında değişmez.",
    },
    Starter {
        id: "contact_score",
        title: "Temasta puan",
        filename: "assets/contact-score.rhai",
        source: "fn tick(ctx) {\n    for contact in ctx.contacts {\n        if contact.entered && contact.tags.contains(\"player\") {\n            return #{actions:[#{op:\"game\",values:#{score:ctx.game.score+1}}]};\n        }\n    }\n    return #{actions:[]};\n}\n",
        requirements: &["behavior", "collider"],
        notes: "Bu nesneye sensor collider; dokunan karaktere player etiketi gerekir. Her yeni temasta puanı bir artırır.",
    },
];
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_starter_compiles_with_the_actual_sandbox() {
        for starter in STARTERS {
            torutgen_runtime::validate_script(starter.source).unwrap();
        }
    }
    fn fixture(index: usize) -> (torutgen_core::Scene, torutgen_runtime::Runtime) {
        use std::sync::Arc;
        use torutgen_assets::{AssetKind, AssetLibrary, AssetLicense, AssetMetadata, AssetRecord};
        let mut scene = torutgen_core::Scene::default();
        let id = uuid::Uuid::from_u128(100);
        let starter = &STARTERS[index];
        scene.assets.insert(
            id,
            AssetRecord {
                id,
                name: starter.title.into(),
                kind: AssetKind::Script,
                source_path: starter.filename.into(),
                source_sha256: "0".repeat(64),
                artifact_path: format!(".torutgen/assets/{id}/{}.rhai", "1".repeat(64)),
                artifact_sha256: "1".repeat(64),
                dependencies: Vec::new(),
                revision: 1,
                license: AssetLicense {
                    identifier: "LicenseRef-Test".into(),
                    attribution: String::new(),
                    source_url: String::new(),
                },
                metadata: AssetMetadata::default(),
            },
        );
        scene
            .entities
            .get_mut(&torutgen_core::STARTER_CUBE)
            .unwrap()
            .behavior = Some(torutgen_core::Behavior {
            script: id,
            enabled: true,
            parameters: Default::default(),
        });
        let mut library = AssetLibrary::default();
        library.scripts.insert(id, Arc::new(starter.source.into()));
        let mut runtime = torutgen_runtime::Runtime::default();
        runtime.set_assets(Arc::new(library)).unwrap();
        (scene, runtime)
    }
    #[test]
    fn spin_starter_rotates_at_the_documented_rate_without_changing_source() {
        let (scene, mut runtime) = fixture(1);
        let before = scene.clone();
        let session = runtime.start(&scene).unwrap();
        runtime.pause(session).unwrap();
        runtime.step(session, 60).unwrap();
        assert!(
            (runtime.scene().unwrap().entities[&torutgen_core::STARTER_CUBE]
                .transform
                .rotation_degrees[1]
                - 60.)
                .abs()
                < 0.001
        );
        assert_eq!(scene, before);
    }
    #[test]
    fn contact_starter_scores_once_per_entered_player_contact() {
        use torutgen_core::{BodyMode, Collider, RigidBody, STARTER_CUBE, UserData};
        let (mut scene, mut runtime) = fixture(2);
        let player_id = uuid::Uuid::from_u128(200);
        let mut player = scene.entities[&STARTER_CUBE].clone();
        player.id = player_id;
        player.behavior = None;
        player.collider = Some(Collider::default());
        player.rigid_body = Some(RigidBody {
            mode: BodyMode::Kinematic,
            ..Default::default()
        });
        player.user_data = Some(UserData {
            tags: vec!["player".into()],
            ..Default::default()
        });
        scene.entities.insert(player_id, player);
        scene.entities.get_mut(&STARTER_CUBE).unwrap().collider = Some(Collider {
            sensor: true,
            ..Default::default()
        });
        let session = runtime.start(&scene).unwrap();
        runtime.pause(session).unwrap();
        runtime.step(session, 4).unwrap();
        assert_eq!(runtime.status().game["score"], 1);
        runtime.step(session, 60).unwrap();
        assert_eq!(
            runtime.status().game["score"],
            1,
            "staying in contact must not repeatedly award points"
        );
        assert!(runtime.status().last_error.is_none());
    }
}
