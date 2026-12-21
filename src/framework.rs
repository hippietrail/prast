use crate::map::{Map, Room};
use std::path::Path;

/// Sniff GUI and application frameworks from a manifest's first 4 KB.
pub fn sniff_manifest_frameworks(map: &mut Map, rel: &Path, filename: &str) -> Vec<&'static str> {
    let Ok(bytes) = map.peek(rel, 4096) else {
        return Vec::new();
    };
    let s = String::from_utf8_lossy(&bytes);
    let mut found = Vec::new();

    match filename {
        "Cargo.toml" => {
            check(&mut found, &s, &["tauri"], "tauri");
            check(&mut found, &s, &["gpui"], "gpui");
            check(&mut found, &s, &["eframe", "egui"], "egui");
            check(&mut found, &s, &["iced"], "iced");
            check(&mut found, &s, &["slint"], "slint");
            check(&mut found, &s, &["gtk4", "gtk ="], "gtk");
            check(&mut found, &s, &["cxx-qt", "qtbridge"], "qt");
            check(&mut found, &s, &["objc2-app-kit", "cocoa"], "appkit");
            check(&mut found, &s, &["dioxus"], "dioxus");
        }
        "package.json" => {
            check(&mut found, &s, &["\"electron\""], "electron");
            check(&mut found, &s, &["\"@tauri-apps/"], "tauri");
            check(&mut found, &s, &["\"svelte\""], "svelte");
            check(&mut found, &s, &["\"react\""], "react");
            check(&mut found, &s, &["\"vue\""], "vue");
        }
        "pyproject.toml" | "requirements.txt" => {
            check(
                &mut found,
                &s,
                &["PyQt6", "PyQt5", "PySide6", "PySide2"],
                "qt",
            );
            check(&mut found, &s, &["PyGObject", "pygobject"], "gtk");
            check(&mut found, &s, &["tkinter", "customtkinter"], "tk");
        }
        _ => {}
    }

    found
}

/// Sniff frameworks from visible directory names (e.g. `src-tauri`, `QtCore.framework`).
pub fn sniff_dir_frameworks<'a>(dirs: impl Iterator<Item = &'a String>) -> Vec<&'static str> {
    let mut found = Vec::new();
    for d in dirs {
        if d == "src-tauri" && !found.contains(&"tauri") {
            found.push("tauri");
        } else if d.starts_with("Qt") && d.ends_with(".framework") && !found.contains(&"qt") {
            found.push("qt");
        }
    }
    found
}

fn check(out: &mut Vec<&'static str>, haystack: &str, needles: &[&str], label: &'static str) {
    if !out.contains(&label) && needles.iter().any(|n| haystack.contains(n)) {
        out.push(label);
    }
}

/// Detect Ghidra extension / processor module layouts.
pub fn sniff_ghidra_extension(
    map: &mut Map,
    rel: &Path,
    room: &Room,
    frameworks: &mut Vec<&'static str>,
) -> Option<&'static str> {
    let mut reason = None;

    if room.dirs.contains("ghidra_scripts") {
        reason = Some("ghidra extension (ghidra_scripts/)");
    } else if room.dirs.contains("data")
        && map
            .explore(&rel.join("data"))
            .is_ok_and(|sub| sub.dirs.contains("languages"))
    {
        reason = Some("ghidra extension (data/languages/)");
    } else if room.dirs.contains("os")
        && map.explore(&rel.join("os")).is_ok_and(|sub| {
            [
                "linux_x86_64",
                "linux_arm_64",
                "mac_x86_64",
                "mac_arm_64",
                "win_x86_64",
            ]
            .iter()
            .any(|plat| sub.dirs.contains(*plat))
        })
    {
        reason = Some("ghidra extension (os/<platform>/)");
    } else if room.files.contains("extension.properties") || room.files.contains("Module.manifest")
    {
        reason = Some("ghidra extension manifest");
    }

    if reason.is_some() && !frameworks.contains(&"ghidra") {
        frameworks.push("ghidra");
    }

    reason
}
