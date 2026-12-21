use crate::map::Map;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManifestKind {
    BrowserExt(Option<u8>), // MV2 / MV3
    WebApp,                 // PWA manifest.json
    Other,
}

/// Peek `manifest.json` from a `Map` (dir or `.zip`) to distinguish browser extensions from PWAs.
pub fn sniff_manifest(map: &mut Map, rel: &Path) -> ManifestKind {
    let Ok(bytes) = map.peek(rel, 4096) else {
        return ManifestKind::Other;
    };
    sniff_manifest_bytes(&bytes)
}

/// Classify raw `manifest.json` bytes without pulling in a full JSON parser.
pub fn sniff_manifest_bytes(bytes: &[u8]) -> ManifestKind {
    let s = String::from_utf8_lossy(bytes);

    let has_mv = s.contains("\"manifest_version\"");
    let has_ext_keys = [
        "\"permissions\"",
        "\"host_permissions\"",
        "\"content_scripts\"",
        "\"background\"",
        "\"browser_action\"",
        "\"page_action\"",
        "\"action\"",
    ]
    .iter()
    .any(|k| s.contains(k));

    if has_mv || has_ext_keys {
        let ver = if s.contains("\"manifest_version\": 3") || s.contains("\"manifest_version\":3") {
            Some(3)
        } else if s.contains("\"manifest_version\": 2") || s.contains("\"manifest_version\":2") {
            Some(2)
        } else {
            None
        };
        return ManifestKind::BrowserExt(ver);
    }

    let has_pwa_keys = [
        "\"start_url\"",
        "\"short_name\"",
        "\"display\"",
        "\"theme_color\"",
    ]
    .iter()
    .any(|k| s.contains(k));

    if has_pwa_keys {
        ManifestKind::WebApp
    } else {
        ManifestKind::Other
    }
}

pub fn describe(kind: ManifestKind) -> &'static str {
    match kind {
        ManifestKind::BrowserExt(Some(3)) => "browser extension (MV3)",
        ManifestKind::BrowserExt(Some(2)) => "browser extension (MV2)",
        ManifestKind::BrowserExt(_) => "browser extension manifest",
        ManifestKind::WebApp => "web app manifest (PWA)",
        ManifestKind::Other => "manifest.json",
    }
}
