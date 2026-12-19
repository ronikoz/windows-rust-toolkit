//! Per-user favorites follow the catalogue's ASCII case-insensitive folder/name identity.
use super::Entry;
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf, Prefix},
};

type Result<T> = std::result::Result<T, &'static str>;
type Keys = BTreeSet<String>;
const MAX_BYTES: u64 = 1024 * 1024;
const MAX_KEYS: usize = 4096;

#[derive(Default)]
pub struct Favorites {
    keys: Keys,
    file: Option<PathBuf>,
}

fn key(e: &Entry) -> String {
    format!("{}/{}", e.folder, e.name).to_ascii_lowercase()
}

fn valid(k: &str) -> bool {
    let parts = k.split('/');
    (2..=9).contains(&parts.clone().count())
        && parts.into_iter().all(|s| {
            (1..=64).contains(&s.len())
                && s.trim() == s
                && !matches!(s, "." | "..")
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
        })
}

fn check_path(path: &Path) -> Result<()> {
    for part in path.ancestors().filter(|p| p.is_absolute()) {
        match fs::symlink_metadata(part) {
            Ok(m)
                if m.file_attributes()
                    & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT.0
                    != 0 =>
            {
                return Err("Favorites path contains a reparse point")
            }
            Ok(_) => (),
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(_) => return Err("Cannot verify favorites path"),
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Keys> {
    check_path(path)?;
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Keys::new()),
        Err(_) => return Err("Cannot open favorites"),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read favorites")?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Favorites exceed 1 MiB");
    }
    let list: Vec<String> = serde_json::from_slice(&bytes).map_err(|_| "Invalid favorites JSON")?;
    if list.len() > MAX_KEYS || !list.iter().all(|k| valid(k)) {
        return Err("Invalid favorites list");
    }
    Ok(list
        .into_iter()
        .map(|mut k| {
            k.make_ascii_lowercase();
            k
        })
        .collect())
}

impl Favorites {
    pub fn load(demo: bool) -> Result<Self> {
        if demo {
            return Ok(Self::default());
        }
        let base =
            PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Local user folder unavailable")?);
        if !base.is_absolute()
            || !matches!(base.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))
            || base.components().any(|c| c == Component::ParentDir)
        {
            return Err("Expected local favorites folder");
        }
        Self::open(base.join("WindowsRustToolkit/RemoteManager/favorites.json"))
    }
    fn open(file: PathBuf) -> Result<Self> {
        Ok(Self {
            keys: read(&file)?,
            file: Some(file),
        })
    }
    pub fn contains(&self, e: &Entry) -> bool {
        self.keys.contains(&key(e))
    }
    pub fn toggle(&mut self, e: &Entry) -> Result<()> {
        let mut next = self.keys.clone();
        let k = key(e);
        if !next.remove(&k) {
            next.insert(k);
        }
        self.apply(next)
    }
    pub fn rename(&mut self, old: &Entry, new: Option<&Entry>) -> Result<()> {
        let mut next = self.keys.clone();
        if !next.remove(&key(old)) {
            return Ok(());
        }
        if let Some(e) = new {
            next.insert(key(e));
        }
        self.apply(next)
    }
    fn apply(&mut self, next: Keys) -> Result<()> {
        if next == self.keys {
            return Ok(());
        }
        if next.len() > MAX_KEYS || !next.iter().all(|k| valid(k)) {
            return Err("Invalid or too many favorites");
        }
        let bytes = serde_json::to_vec(&next).map_err(|_| "Cannot encode favorites")?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Favorites exceed 1 MiB");
        }
        if let Some(path) = &self.file {
            check_path(path)?;
            fs::create_dir_all(path.parent().ok_or("Missing favorites folder")?)
                .map_err(|_| "Cannot create favorites folder")?;
            // Exclusive staging serializes writers. Reject stale snapshots before replacing.
            let temp = path.with_extension("pending");
            let mut f = File::create_new(&temp)
                .map_err(|_| "Cannot stage favorites. Check favorites.pending")?;
            let result = (|| {
                if read(path)? != self.keys {
                    return Err("Favorites changed. Reload before saving");
                }
                f.write_all(&bytes)
                    .and_then(|_| f.sync_all())
                    .map_err(|_| "Cannot write favorites")?;
                drop(f);
                fs::rename(&temp, path).map_err(|_| "Cannot replace favorites")
            })();
            if result.is_err() {
                let _ = fs::remove_file(&temp);
            }
            result?;
        }
        self.keys = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(folder: &str) -> Entry {
        Entry {
            folder: folder.into(),
            name: "Desk".into(),
            host: "example.invalid".into(),
            protocol: remote_manager::catalogue::Protocol::Rdp,
            port: None,
            production: false,
        }
    }
    #[test]
    fn demo_and_default_are_memory_only() {
        for mut f in [Favorites::default(), Favorites::load(true).unwrap()] {
            assert!(f.file.is_none());
            let a = entry("Lab/A");
            let b = entry("Lab/B");
            f.toggle(&a).unwrap();
            assert!(f.contains(&entry("lab/a")));
            assert!(!f.contains(&b));
            f.rename(&a, Some(&b)).unwrap();
            assert!(f.contains(&b) && !f.contains(&a));
            f.rename(&b, None).unwrap();
            assert!(f.keys.is_empty());
        }
    }
    #[test]
    fn persistence_and_failed_writes() {
        let dir = std::env::temp_dir().join(format!(
            "favorites-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("favorites.json");
        let mut f = Favorites::open(path.clone()).unwrap();
        let mut stale = Favorites::open(path.clone()).unwrap();
        let a = entry("Lab");
        f.toggle(&a).unwrap();
        assert!(stale.toggle(&entry("Other")).is_err());
        assert!(stale.keys.is_empty());
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"["lab/desk"]"#);
        let mut loaded = Favorites::open(path.clone()).unwrap();
        assert!(loaded.contains(&a));
        loaded.toggle(&a).unwrap();
        assert!(read(&path).unwrap().is_empty());
        fs::write(&path, b"bad").unwrap();
        assert!(read(&path).is_err());
        File::create(&path).unwrap().set_len(MAX_BYTES + 1).unwrap();
        assert!(read(&path).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
