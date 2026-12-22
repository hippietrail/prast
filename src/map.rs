use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// A single directory ("room") in the dungeon map.
#[derive(Debug, Clone)]
pub struct Room {
    pub explored: bool,
    pub mtime: Option<SystemTime>,
    pub dirs: BTreeSet<String>,
    pub files: BTreeSet<String>,
    pub links: BTreeMap<String, PathBuf>,
}

/// Unified dungeon map: built all at once for .zip archives, or lazily via torchlight for dirs.
pub struct Map {
    pub is_zip: bool,
    pub rooms: BTreeMap<PathBuf, Room>,
    handles: BTreeMap<PathBuf, usize>,
    zip: Option<Box<dyn ZipMap>>,
    fs_root: PathBuf,
}

/// Swappable Zip backend shim (backed by `zip` crate now, or a custom parser later).
pub trait ZipMap {
    fn paths(&self) -> Vec<(PathBuf, bool, usize)>;
    fn read_head(&mut self, handle: usize, n: usize) -> io::Result<Vec<u8>>;
}

pub struct CrateZip(zip::ZipArchive<BufReader<File>>);

impl CrateZip {
    pub fn open(p: &Path) -> io::Result<Self> {
        let ar = zip::ZipArchive::new(BufReader::new(File::open(p)?))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        Ok(Self(ar))
    }
}

impl ZipMap for CrateZip {
    fn paths(&self) -> Vec<(PathBuf, bool, usize)> {
        (0..self.0.len())
            .filter_map(|i| {
                let raw = self.0.name_for_index(i)?.ok()?;
                let is_dir = raw.ends_with('/');
                let clean: PathBuf = Path::new(raw.as_ref())
                    .components()
                    .filter_map(|c| match c {
                        Component::Normal(s) => Some(s),
                        _ => None,
                    })
                    .collect();
                (!clean.as_os_str().is_empty()).then_some((clean, is_dir, i))
            })
            .collect()
    }

    fn read_head(&mut self, handle: usize, n: usize) -> io::Result<Vec<u8>> {
        let mut e = self.0.by_index(handle).map_err(io::Error::other)?;
        let mut buf = vec![0; n];
        let k = e.read(&mut buf)?;
        buf.truncate(k);
        Ok(buf)
    }
}

pub fn is_os_junk(name: &str) -> bool {
    name.starts_with("._") || matches!(name, "__MACOSX" | ".DS_Store" | "Thumbs.db")
}

impl Map {
    pub fn from_fs(root: PathBuf) -> Self {
        Self {
            is_zip: false,
            rooms: BTreeMap::new(),
            handles: BTreeMap::new(),
            zip: None,
            fs_root: root,
        }
    }

    pub fn from_zip(z: CrateZip) -> Self {
        let mut rooms: BTreeMap<PathBuf, Room> = BTreeMap::new();
        let mut handles = BTreeMap::new();
        let blank = || Room {
            explored: true,
            mtime: None,
            dirs: BTreeSet::new(),
            files: BTreeSet::new(),
            links: BTreeMap::new(),
        };
        rooms.insert(PathBuf::new(), blank());

        for (p, is_dir, h) in z.paths() {
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if is_os_junk(&name) {
                continue;
            }
            if is_dir {
                rooms.entry(p.clone()).or_insert_with(blank);
            } else {
                handles.insert(p.clone(), h);
                if let Some(par) = p.parent() {
                    rooms
                        .entry(par.to_path_buf())
                        .or_insert_with(blank)
                        .files
                        .insert(name);
                }
            }
            // Walk ancestor directories only (starting at p.parent(), NOT p itself!)
            let mut cur_opt = if is_dir {
                Some(p.as_path())
            } else {
                p.parent()
            };
            while let Some(cur) = cur_opt {
                if let Some(par) = cur.parent() {
                    if let Some(dname) = cur.file_name().and_then(|s| s.to_str()) {
                        rooms
                            .entry(par.to_path_buf())
                            .or_insert_with(blank)
                            .dirs
                            .insert(dname.into());
                    }
                    cur_opt = if par.as_os_str().is_empty() {
                        None
                    } else {
                        Some(par)
                    };
                } else {
                    break;
                }
            }
        }
        Self {
            is_zip: true,
            rooms,
            handles,
            zip: Some(Box::new(z)),
            fs_root: PathBuf::new(),
        }
    }

    pub fn explore(&mut self, rel: &Path) -> io::Result<&Room> {
        if !self.is_zip && !self.rooms.get(rel).is_some_and(|r| r.explored) {
            let full = if rel.as_os_str().is_empty() {
                self.fs_root.clone()
            } else {
                self.fs_root.join(rel)
            };
            let mtime = fs::metadata(&full).and_then(|m| m.modified()).ok();
            let mut room = Room {
                explored: true,
                mtime,
                dirs: BTreeSet::new(),
                files: BTreeSet::new(),
                links: BTreeMap::new(),
            };
            for ent in fs::read_dir(&full)? {
                let ent = ent?;
                let name = ent.file_name().to_string_lossy().into_owned();
                if is_os_junk(&name) {
                    continue;
                }
                let ft = ent.file_type()?;
                if ft.is_symlink() {
                    if let Ok(t) = fs::read_link(ent.path()) {
                        room.links.insert(name, t);
                    }
                } else if ft.is_dir() {
                    room.dirs.insert(name);
                } else {
                    room.files.insert(name);
                }
            }
            self.rooms.insert(rel.to_path_buf(), room);
        }
        self.rooms
            .get(rel)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no room"))
    }

    pub fn peek(&mut self, rel: &Path, n: usize) -> io::Result<Vec<u8>> {
        if let Some(z) = &mut self.zip {
            let h = *self
                .handles
                .get(rel)
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "not in zip"))?;
            z.read_head(h, n)
        } else {
            let mut f = File::open(self.fs_root.join(rel))?;
            let mut buf = vec![0; n];
            let k = f.read(&mut buf)?;
            buf.truncate(k);
            Ok(buf)
        }
    }

    pub fn is_stale(&self, rel: &Path) -> bool {
        if self.is_zip {
            return false;
        }
        let Some(cached) = self.rooms.get(rel).and_then(|r| r.mtime) else {
            return false;
        };
        let full = if rel.as_os_str().is_empty() {
            self.fs_root.clone()
        } else {
            self.fs_root.join(rel)
        };
        fs::metadata(full)
            .and_then(|m| m.modified())
            .ok()
            .is_some_and(|now| now != cached)
    }

    #[cfg(unix)]
    pub fn dev_ino(&self, rel: &Path) -> Option<(u64, u64)> {
        use std::os::unix::fs::MetadataExt;
        if self.is_zip {
            return None;
        }
        let full = if rel.as_os_str().is_empty() {
            self.fs_root.clone()
        } else {
            self.fs_root.join(rel)
        };
        fs::metadata(full).ok().map(|m| (m.dev(), m.ino()))
    }
}
