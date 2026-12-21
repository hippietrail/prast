use crate::map::Map;
use std::collections::HashSet;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Structural role of a node in the project AST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Confirmed software project with a recognized build/package manifest.
    Proj,
    /// Umbrella directory, monorepo, or workspace grouping child projects.
    Hub,
    /// Version-controlled directory (`.git`) with no recognized build manifest yet.
    Repo,
    /// Packaged application or framework bundle (`.app`, `.framework`, `.rep`).
    Bundle,
    /// AI assistant tooling or prompt instructions (`.beads`, `.cursor`, `CLAUDE.md`).
    Ai,
    /// Weak tooling, CI, or editor signal (`.vscode`, `.idea`, `.github`).
    Meta,
    /// Third-party or vendored dependency directory (`vendor/`, `third_party/`).
    Vendor,
    /// Directory dominated by non-code media, art, audio, or data files.
    Assets,
    /// Known unknown: tunnel entrance seen, not delved deeper due to lazy budget.
    Fog,
    /// High-confidence build output or dependency cache (`target/`, `.build/`, `node_modules/`).
    Junk,
    /// Unsupported archive format (`.tar.gz`, `.7z`, etc.) flagged for visibility.
    Warn,
    /// Symbolic link to another file or directory.
    Link,
    /// Standard structural subdirectory inside a project (`src/`, `Sources/`, `include/`).
    Subdir,
    /// Standalone file inspected directly on the CLI or via REPL `open`.
    File,
}

/// Detected language, build ecosystem, or cross-language bridge trait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eco {
    Rust,
    Py,
    Zig,
    Swift,
    C,
    Js,
    Ffi,
}

#[derive(Debug)]
pub struct Node {
    pub name: String,
    pub rel: PathBuf,
    pub kind: Kind,
    pub ecos: Vec<Eco>,
    pub frameworks: Vec<&'static str>,
    pub why: String,
    pub kids: Vec<Node>,
}

pub fn unsupported_archive(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    [
        ".tar", ".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".7z",
        ".rar",
    ]
    .iter()
    .any(|ext| low.ends_with(ext))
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
    if !map.is_zip
        && !rel.as_os_str().is_empty()
        && let Ok(m) = fs::metadata(rel)
        && !seen.insert((m.dev(), m.ino()))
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
        match f.as_str() {
            "Cargo.toml" => {
                push_eco(&mut ecos, Eco::Rust);
                why.push("Cargo.toml");
                if let Ok(b) = map.peek(&frel, 4096) {
                    let s = String::from_utf8_lossy(&b);
                    if s.contains("cdylib") || s.contains("staticlib") {
                        push_eco(&mut ecos, Eco::Ffi);
                        why.push("cdylib/staticlib");
                    }
                }
            }
            "Package.swift" => {
                push_eco(&mut ecos, Eco::Swift);
                why.push("Package.swift");
            }
            "pyproject.toml" | "setup.py" | "requirements.txt" => {
                push_eco(&mut ecos, Eco::Py);
                why.push("python manifest");
            }
            "build.zig" | "build.zig.zon" => {
                push_eco(&mut ecos, Eco::Zig);
                why.push("zig manifest");
            }
            "CMakeLists.txt" | "Makefile" | "meson.build" => {
                push_eco(&mut ecos, Eco::C);
                why.push("c/c++ build");
            }
            "package.json" => {
                push_eco(&mut ecos, Eco::Js);
                why.push("package.json");
            }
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

fn leaf(name: String, rel: &Path, kind: Kind, why: &str) -> Node {
    Node {
        name,
        rel: rel.to_path_buf(),
        kind,
        ecos: vec![],
        frameworks: vec![],
        why: why.into(),
        kids: vec![],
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

    match name {
        "Cargo.toml" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Rust],
                why: format!("Rust manifest ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "Package.swift" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Swift],
                why: format!("Swift manifest ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "pyproject.toml" | "setup.py" | "requirements.txt" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Py],
                why: format!("Python manifest ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "build.zig" | "build.zig.zon" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Zig],
                why: format!("Zig manifest ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "CMakeLists.txt" | "Makefile" | "meson.build" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::C],
                why: format!("C/C++ build ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
        "package.json" => {
            return Node {
                name: name.into(),
                rel: rel.into(),
                kind: Kind::Proj,
                ecos: vec![Eco::Js],
                why: format!("JS/Node manifest ({size_hint})"),
                kids: vec![],
                frameworks: vec![],
            };
        }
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

fn push_eco(ecos: &mut Vec<Eco>, eco: Eco) {
    if !ecos.contains(&eco) {
        ecos.push(eco);
    }
}
