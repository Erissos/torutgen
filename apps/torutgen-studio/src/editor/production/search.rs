//! Browser labels and search share the same kinds; Turkish text also has ASCII search aliases.
use torutgen_assets::{AssetKind, AssetRecord};
pub(super) fn kind_label(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Model => "Model",
        AssetKind::Texture => "Doku",
        AssetKind::Script => "Davranış",
        AssetKind::Audio => "Ses",
    }
}
pub(super) fn key(text: &str) -> String {
    text.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            '\u{307}' => None,
            'ı' => Some('i'),
            'ş' => Some('s'),
            'ğ' => Some('g'),
            'ü' => Some('u'),
            'ö' => Some('o'),
            'ç' => Some('c'),
            _ => Some(c),
        })
        .collect()
}
pub(super) fn matches(asset: &AssetRecord, query: &str) -> bool {
    let aliases = match asset.kind {
        AssetKind::Model => "mesh model",
        AssetKind::Texture => "texture image resim",
        AssetKind::Script => "script behavior behaviour",
        AssetKind::Audio => "audio sound",
    };
    key(&format!(
        "{} {} {} {}",
        asset.name,
        kind_label(asset.kind),
        aliases,
        asset.source_path
    ))
    .contains(query)
}
