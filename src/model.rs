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

pub fn leaf(name: String, rel: &Path, kind: Kind, why: &str) -> Node {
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

pub fn push_eco(ecos: &mut Vec<Eco>, eco: Eco) {
    if !ecos.contains(&eco) {
        ecos.push(eco);
    }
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
