use crate::model::{Eco, Kind, Node};

pub fn draw(n: &Node, indent: usize) {
    let pad = "  ".repeat(indent);
    let mut tags: Vec<&str> = n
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
    for fw in &n.frameworks {
        tags.push(fw);
    }
    let tag_str = if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join("+"))
    };
    println!(
        "{pad}{} {}{tag_str}  ({:?}: {})",
        kind_icon(n.kind, n.ecos.first().copied()),
        n.name,
        n.kind,
        n.why
    );

    let child_pad = "  ".repeat(indent + 1);
    let mut i = 0;
    while i < n.kids.len() {
        let k = &n.kids[i];
        if is_collapsible_leaf(k) {
            let mut j = i + 1;
            while j < n.kids.len() && is_collapsible_leaf(&n.kids[j]) && n.kids[j].kind == k.kind {
                j += 1;
            }
            let run = &n.kids[i..j];
            if run.len() >= 4 {
                let preview: Vec<&str> = run.iter().take(3).map(|x| x.name.as_str()).collect();
                println!(
                    "{child_pad}{} {} {:?} items ({}, ...)",
                    kind_icon(k.kind, None),
                    run.len(),
                    k.kind,
                    preview.join(", ")
                );
                i = j;
                continue;
            }
        }
        draw(k, indent + 1);
        i += 1;
    }
}

fn is_collapsible_leaf(n: &Node) -> bool {
    n.kids.is_empty()
        && n.ecos.is_empty()
        && matches!(n.kind, Kind::Fog | Kind::Junk | Kind::Bundle | Kind::Subdir)
        && n.frameworks.is_empty()
}

fn kind_icon(kind: Kind, eco: Option<Eco>) -> &'static str {
    if let Some(e) = eco {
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
    match kind {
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
