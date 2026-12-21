use crate::map::Map;
use std::path::Path;

/// Sniff `.git` (directory or submodule/worktree `.git` file) for forge, remote, and fork status.
pub fn sniff_git(map: &mut Map, dot_git_rel: &Path, is_dir: bool) -> String {
    if !is_dir {
        // Git worktrees and submodules use a `.git` file containing `gitdir: <path>`
        if let Ok(b) = map.peek(dot_git_rel, 256) {
            let s = String::from_utf8_lossy(&b);
            if let Some(target) = s.trim().strip_prefix("gitdir:") {
                return format!("git worktree/submodule ({})", target.trim());
            }
        }
        return "git link file".into();
    }

    let cfg_rel = dot_git_rel.join("config");
    let Ok(bytes) = map.peek(&cfg_rel, 2048) else {
        return "git metadata (no config)".into();
    };
    let text = String::from_utf8_lossy(&bytes);

    let mut remotes: Vec<(String, String)> = Vec::new();
    let mut cur_remote: Option<String> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            let inner = &line[1..line.len() - 1];
            cur_remote = inner
                .strip_prefix("remote \"")
                .and_then(|r| r.strip_suffix('"'))
                .map(String::from);
        } else if let Some(ref rem) = cur_remote {
            if let Some(rest) = line.strip_prefix("url") {
                if let Some(url) = rest.trim_start().strip_prefix('=') {
                    remotes.push((rem.clone(), url.trim().to_string()));
                }
            }
        }
    }

    if remotes.is_empty() {
        return "local-only git repo (no remotes)".into();
    }

    let has_origin = remotes.iter().any(|(n, _)| n == "origin");
    let has_upstream = remotes.iter().any(|(n, _)| n == "upstream");

    let formatted: Vec<String> = remotes
        .iter()
        .map(|(name, url)| format!("{name} -> {}", summarize_url(url)))
        .collect();

    if has_origin && has_upstream {
        format!("forked git repo ({})", formatted.join(", "))
    } else {
        format!("git repo ({})", formatted.join(", "))
    }
}

fn summarize_url(url: &str) -> String {
    // Handle both SCP-style (`git@host:user/repo.git`) and scheme URLs (`https://host/user/repo.git`)
    let (host, path) = if let Some(after_scheme) = url.split_once("://").map(|(_, r)| r) {
        after_scheme.split_once('/').unwrap_or((after_scheme, ""))
    } else if let Some((left, right)) = url.split_once(':') {
        let h = left.split_once('@').map(|(_, h)| h).unwrap_or(left);
        (h, right)
    } else {
        return format!("local:{url}");
    };

    let host_low = host.to_ascii_lowercase();
    let forge = match host_low.as_str() {
        h if h.contains("github") => "github",
        h if h.contains("codeberg") => "codeberg",
        h if h.contains("gitlab") => "gitlab",
        h if h.contains("sr.ht") || h.contains("sourcehut") => "sourcehut",
        h if h.contains("bitbucket") => "bitbucket",
        other => other,
    };

    let slug = path.trim_start_matches('/').trim_end_matches(".git");
    if slug.is_empty() {
        forge.into()
    } else {
        format!("{forge}:{slug}")
    }
}
