use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::map::Map;
use crate::model::{Eco, Kind, Node, leaf, push_eco, unsupported_archive};

fn match_manifest(name: &str) -> Option<(Eco, &'static str)> {
    match name {
        "Cargo.toml" => Some((Eco::Rust, "Cargo.toml")),
        "Package.swift" => Some((Eco::Swift, "Package.swift")),
        "pyproject.toml" | "setup.py" | "requirements.txt" => {
            Some((Eco::Py, "python manifest"))
        }
        "build.zig" | "build.zig.zon" => Some((Eco::Zig, "zig manifest")),
        "CMakeLists.txt" | "Makefile" | "meson.build" => Some((Eco::C, "c/c++ build")),
        "package.json" => Some((Eco::Js, "package.json")),
        _ => None,
    }
}

pub fn delve(
    map: &mut Map,
    rel: &Path,
    label: Option<&str>,
    depth: usize,
    seen: &mut HashSet<(u64, u64)>,
) -> Node {
    let name = label.map(String::from).unwrap_or_else(|| {
        rel.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".into())
    });

    if unsupported_archive(&name) {
        return leaf(
            name,
            rel,
            Kind::Warn,
            "unsupported archive (only dirs and .zip yet)",
        );
    }
    if !rel.as_os_str().is_empty()
        && let Some(id) = map.dev_ino(rel)
        && !seen.insert(id)
    {
        return leaf(name, rel, Kind::Junk, "link cycle");
    }

    match name.as_str() {
        ".git" => {
            let desc = crate::git::sniff_git(map, rel, true);
            return leaf(name, rel, Kind::Meta, &desc);
        }
        ".beads" | ".cursor" | ".claude" | ".windsurf" => {
            return leaf(name, rel, Kind::Ai, "ai assistant tooling");
        }
        ".vscode" | ".idea" | ".zed" | ".github" | ".swiftpm" => {
            return leaf(name, rel, Kind::Meta, "editor/ci config (weak)");
        }
        "target" | ".build" | "node_modules" | "__pycache__" | ".venv" | "venv" | "dist" => {
            return leaf(name, rel, Kind::Junk, "build/dep artifact");
        }
        s if s.ends_with(".egg-info") => {
            return leaf(name, rel, Kind::Junk, "build/dep artifact");
        }
        "vendor" | "third_party" | "extern" | "deps" => {
            return leaf(name, rel, Kind::Vendor, "vendored deps");
        }
        _ => {}
    }

    if [
        ".app",
        ".framework",
        ".xcodeproj",
        ".xcworkspace",
        ".xcassets",
        ".appex",
        ".dSYM",
    ]
    .iter()
    .any(|ext| name.ends_with(ext))
    {
        return leaf(name, rel, Kind::Bundle, "Xcode/Apple bundle");
    }
    if name.ends_with(".rep") {
        return leaf(name, rel, Kind::Bundle, "Ghidra project repo");
    }

    let room = match map.explore(rel) {
        Ok(r) => r.clone(),
        Err(e) => return leaf(name, rel, Kind::Junk, &e.to_string()),
    };

    let mut frameworks = crate::framework::sniff_dir_frameworks(room.dirs.iter());
    let ghidra_why = crate::framework::sniff_ghidra_extension(map, rel, &room, &mut frameworks);

    let has_git = room.dirs.contains(".git");
    let mut ecos = Vec::new();
    let mut why = Vec::new();
    let mut kids = Vec::new();
    let mut media = 0usize;

    for f in &room.files {
        let frel = rel.join(f);
        if unsupported_archive(f) {
            kids.push(leaf(f.clone(), &frel, Kind::Warn, "unsupported archive"));
            continue;
        }
        if let Some((eco, desc)) = match_manifest(f) {
            push_eco(&mut ecos, eco);
            why.push(desc);
            if f == "Cargo.toml"
                && let Ok(b) = map.peek(&frel, 4096)
            {
                let s = String::from_utf8_lossy(&b);
                if s.contains("cdylib") || s.contains("staticlib") {
                    push_eco(&mut ecos, Eco::Ffi);
                    why.push("cdylib/staticlib");
                }
            }
        } else {
            match f.as_str() {
                "manifest.json" => {
                    let mk = crate::manifest::sniff_manifest(map, &frel);
                    if mk != crate::manifest::ManifestKind::Other {
                        push_eco(&mut ecos, Eco::Js);
                        why.push(crate::manifest::describe(mk));
                    }
                }
                "AGENTS.md" | "CLAUDE.md" | ".cursorrules" => {
                    kids.push(leaf(f.clone(), &frel, Kind::Ai, "ai instructions"));
                }
                ".git" => {
                    let desc = crate::git::sniff_git(map, &frel, false);
                    kids.push(leaf(f.clone(), &frel, Kind::Meta, &desc));
                }
                _ if is_media(f) => media += 1,
                _ => {}
            }
        }
        for fw in crate::framework::sniff_manifest_frameworks(map, &frel, f) {
            if !frameworks.contains(&fw) {
                frameworks.push(fw);
            }
        }
    }

    for (lname, target) in &room.links {
        kids.push(leaf(
            lname.clone(),
            &rel.join(lname),
            Kind::Link,
            &format!("-> {}", target.display()),
        ));
    }

    if let Some(reason) = ghidra_why {
        why.push(reason);
    }
    let is_proj = !ecos.is_empty() || ghidra_why.is_some();
    let fcnt = room.files.len();
    if !is_proj && fcnt >= 4 && media * 2 >= fcnt {
        return Node {
            name,
            rel: rel.to_path_buf(),
            kind: Kind::Assets,
            ecos,
            why: format!("{media}/{fcnt} media"),
            kids,
            frameworks,
        };
    }

    let max_depth = if has_git { 3 } else { 2 };
    for d in &room.dirs {
        let drel = rel.join(d);
        if depth >= max_depth && !is_proj {
            kids.push(leaf(d.clone(), &drel, Kind::Fog, "unexplored (use `dig`)"));
        } else if is_proj
            && matches!(
                d.as_str(),
                "src" | "Sources" | "include" | "tests" | "Tests" | "docs"
            )
        {
            kids.push(leaf(d.clone(), &drel, Kind::Subdir, "project subdir"));
        } else {
            kids.push(delve(map, &drel, None, depth + 1, seen));
        }
    }

    let kind = if is_proj {
        Kind::Proj
    } else if kids
        .iter()
        .any(|k| matches!(k.kind, Kind::Proj | Kind::Hub | Kind::Repo | Kind::Bundle))
    {
        why.push("contains subprojects/bundles");
        Kind::Hub
    } else if has_git {
        why.push(".git without recognized manifest");
        Kind::Repo
    } else if depth == 0 {
        Kind::Hub
    } else {
        Kind::Fog
    };

    Node {
        name,
        rel: rel.to_path_buf(),
        kind,
        ecos,
        why: if why.is_empty() {
            "no markers".into()
        } else {
            why.join(", ")
        },
        kids,
        frameworks,
    }
}

fn is_media(f: &str) -> bool {
    Path::new(f)
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| {
            matches!(
                e.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "wav" | "ogg" | "mp4" | "svg" | "ttf"
            )
        })
}

/// Classify a standalone file passed directly on the CLI or via REPL `open`.
pub fn sniff_file(p: &Path, name: &str) -> Node {
    let rel = Path::new("");
    if unsupported_archive(name) {
        return leaf(
            name.into(),
            rel,
            Kind::Warn,
            "unsupported archive (only dirs and .zip yet)",
        );
    }
    if crate::map::is_os_junk(name) {
        return leaf(name.into(), rel, Kind::Junk, "OS metadata junk");
    }
    let meta_len = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let size_hint = format!("{meta_len} B");

    if let Some((eco, desc)) = match_manifest(name) {
        return Node {
            name: name.into(),
            rel: rel.into(),
            kind: Kind::Proj,
            ecos: vec![eco],
            why: format!("{desc} ({size_hint})"),
            kids: vec![],
            frameworks: vec![],
        };
    }

    match name {
        "manifest.json" => {
            let mk = fs::read(p)
                .map(|b| crate::manifest::sniff_manifest_bytes(&b[..b.len().min(4096)]))
                .unwrap_or(crate::manifest::ManifestKind::Other);
            let desc = crate::manifest::describe(mk);
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Js],
                why: format!("{desc} ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "AGENTS.md" | "CLAUDE.md" | ".cursorrules" => {
            return leaf(
                name.into(),
                rel,
                Kind::Ai,
                &format!("AI instructions ({size_hint})"),
            );
        }
        _ if name.ends_with(".code-workspace") || name.ends_with(".sln") => {
            return leaf(
                name.into(),
                rel,
                Kind::Hub,
                &format!("workspace file ({size_hint})"),
            );
        }
        _ if is_media(name) => {
            return leaf(
                name.into(),
                rel,
                Kind::Assets,
                &format!("media file ({size_hint})"),
            );
        }
        _ => {}
    }

    let kind_desc = if let Ok(mut f) = fs::File::open(p) {
        use std::io::Read;
        let mut buf = [0u8; 512];
        let n = f.read(&mut buf).unwrap_or(0);
        if buf[..n].contains(&0) {
            "binary file"
        } else {
            "text file"
        }
    } else {
        "unreadable file"
    };

    leaf(
        name.into(),
        rel,
        Kind::File,
        &format!("{kind_desc}, {size_hint}"),
    )
}
