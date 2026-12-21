use crate::delve::{Eco, Kind, Node};

pub fn draw(n: &Node, indent: usize) {
    let pad = "  ".repeat(indent);
    let tags: Vec<&str> = n
        .ecos
        .iter()
        .map(|e| match e {
            Eco::Rust => "rust",
            Eco::Py => "py",
            Eco::Zig => "zig",
            Eco::Swift => "swift",
            Eco::C => "c/c++",
            Eco::Js => "js",
            Eco::Ffi => "ffi",
        })
        .collect();
    let tag_str = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join("+"))
    };
    println!(
        "{pad}{} {}{tag_str}  ({:?}: {})",
        icon(n),
        n.name,
        n.kind,
        n.why
    );
    for k in &n.kids {
        draw(k, indent + 1);
    }
}

fn icon(n: &Node) -> &'static str {
    if let Some(e) = n.ecos.first() {
        return match e {
            Eco::Rust => "🦀",
            Eco::Py => "🐍",
            Eco::Zig => "⚡",
            Eco::Swift => "🐦",
            Eco::C => "⚙️",
            Eco::Js => "📦",
            Eco::Ffi => "🔌",
        };
    }
    match n.kind {
        Kind::Proj => "📦",
        Kind::Hub => "🏛️",
        Kind::Repo => "❓",
        Kind::Bundle => "🎁",
        Kind::Ai => "🤖",
        Kind::Meta => "🛠️",
        Kind::Vendor => "🧳",
        Kind::Assets => "🖼️",
        Kind::Fog => "🌫️",
        Kind::Junk => "🚫",
        Kind::Warn => "⚠️",
        Kind::Link => "🔗",
        Kind::Subdir => "📂",
        Kind::File => "📄",
    }
}

pub fn collect_unknowns<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
    if matches!(n.kind, Kind::Fog | Kind::Repo) {
        out.push(n);
    }
    for k in &n.kids {
        collect_unknowns(k, out);
    }
}
