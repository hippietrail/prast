mod delve;
mod framework;
mod git;
mod manifest;
mod map;
mod model;
mod render;

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use delve::delve;
use map::{CrateZip, Map};
use model::{Node, unsupported_archive};
use render::{collect_unknowns, draw};

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Ok(home) = env::var("HOME") {
            return PathBuf::from(home).join(rest);
        }
    } else if raw == "~"
        && let Ok(home) = env::var("HOME")
    {
        return PathBuf::from(home);
    }
    PathBuf::from(raw)
}

fn load_target(raw: &str) -> io::Result<Option<(String, Map, Node)>> {
    let target = expand_tilde(raw);
    if !target.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("not found: {}", target.display()),
        ));
    }

    let label = fs::canonicalize(&target)
        .ok()
        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| target.display().to_string());

    let is_zip = target
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    if is_zip {
        let mut map = Map::from_zip(CrateZip::open(&target)?);
        let mut seen = HashSet::new();
        let root = delve(&mut map, Path::new(""), Some(&label), 0, &mut seen);
        return Ok(Some((label, map, root)));
    }

    if target.is_file() {
        let root = delve::sniff_file(&target, &label);
        let map = Map::from_fs(
            target
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf(),
        );
        return Ok(Some((label, map, root)));
    }

    if unsupported_archive(&label) {
        eprintln!("⚠️  {label}: archive format not yet supported (dirs and .zip only)");
        return Ok(None);
    }

    let mut map = Map::from_fs(target);
    let mut seen = HashSet::new();
    let root = delve(&mut map, Path::new(""), Some(&label), 0, &mut seen);
    Ok(Some((label, map, root)))
}

fn help() {
    println!(
        "commands:\n  \
         open <path>   switch target dir or .zip (supports ~)\n  \
         dig <rel>     delve deeper into a relative subpath\n  \
         peek <rel>    read first 512 bytes of a file in target\n  \
         fog           list unexplored Fog / unknown Repo nodes\n  \
         rescan        re-run classification (invalidating stale dirs)\n  \
         ? | help      show this help\n  \
         q             quit"
    );
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let initial = args.get(1).map(String::as_str).unwrap_or(".");
    let repl = args.iter().any(|a| a == "-i");

    let Some((mut label, mut map, mut root)) = load_target(initial)? else {
        return Ok(());
    };
    draw(&root, 0);

    if !repl {
        return Ok(());
    }

    println!("\nprast REPL — type `?` for commands");
    let stdin = io::stdin();
    let mut out = io::stdout();

    loop {
        print!("prast> ");
        out.flush()?;
        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 {
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.as_slice() {
            [] => {}
            ["q"] | ["quit"] | ["exit"] => break,
            ["?"] | ["help"] => help(),
            ["open", p] => match load_target(p) {
                Ok(Some((l, m, r))) => {
                    label = l;
                    map = m;
                    root = r;
                    draw(&root, 0);
                }
                Ok(None) => {}
                Err(e) => println!("err: {e}"),
            },
            ["rescan"] => {
                let stale: Vec<PathBuf> = map
                    .rooms
                    .keys()
                    .filter(|k| map.is_stale(k))
                    .cloned()
                    .collect();
                for k in stale {
                    map.rooms.remove(&k);
                }
                let mut seen = HashSet::new();
                root = delve(&mut map, Path::new(""), Some(&label), 0, &mut seen);
                draw(&root, 0);
            }
            ["fog"] => {
                let mut unks = Vec::new();
                collect_unknowns(&root, &mut unks);
                for u in unks {
                    println!("🌫️  {}  ({:?}: {})", u.rel.display(), u.kind, u.why);
                }
            }
            ["dig", sub] => {
                let mut seen = HashSet::new();
                let node = delve(&mut map, Path::new(sub), None, 0, &mut seen);
                draw(&node, 0);
            }
            ["peek", sub] => match map.peek(Path::new(sub), 512) {
                Ok(b) => println!("{}", String::from_utf8_lossy(&b)),
                Err(e) => println!("err: {e}"),
            },
            _ => println!("unknown command — type `?` for help"),
        }
    }
    Ok(())
}
