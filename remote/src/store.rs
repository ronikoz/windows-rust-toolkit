use super::{parse, Catalogue, Entry, LIMIT};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, &'static str>;
fn root() -> Result<PathBuf> {
    let path =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("Local user folder unavailable")?);
    if !path.is_absolute()
        || !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_)))
    {
        return Err("Expected local drive");
    }
    let app = path.join("WindowsRustToolkit");
    reject_link(&path)?;
    reject_link(&app)?;
    let dir = app.join("RemoteManager");
    reject_link(&dir)?;
    Ok(dir)
}
fn reject_link(path: &Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    match fs::symlink_metadata(path) {
        Ok(m)
            if m.file_attributes()
                & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT.0
                != 0 =>
        {
            Err("Reparse points not supported")
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("Cannot verify local path"),
    }
}
fn read(path: &Path) -> Result<Option<Catalogue>> {
    reject_link(path)?;
    match File::open(path) {
        Ok(f) => parse(f).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        _ => Err("Cannot open catalogue"),
    }
}
fn key(e: &Entry) -> String {
    format!("{}/{}", e.folder, e.name).to_ascii_lowercase()
}
fn index(c: &Catalogue) -> BTreeMap<String, &Entry> {
    c.connections.iter().map(|e| (key(e), e)).collect()
}
fn diff(old: &Catalogue, new: &Catalogue) -> Vec<String> {
    let folders_changed = old.folders != new.folders;
    let old = index(old);
    let new = index(new);
    let mut changes = Vec::new();
    if folders_changed {
        changes.push("Folder list changed".to_owned());
    }
    for (k, e) in &old {
        match new.get(k) {
            None => changes.push(format!("Remove {}", e.summary(false))),
            Some(next) if next != e => changes.push(format!(
                "Change {} -> {}",
                e.summary(false),
                next.summary(false)
            )),
            _ => (),
        }
    }
    for (k, e) in new {
        if !old.contains_key(&k) {
            changes.push(format!("Add {}", e.summary(false)));
        }
    }
    changes
}
fn encode(c: &Catalogue) -> Result<Vec<u8>> {
    let bytes = serde_json::to_vec(c).map_err(|_| "Cannot serialize catalogue")?;
    if bytes.len() as u64 > LIMIT {
        return Err("Saved catalogue would exceed 1 MiB");
    }
    Ok(bytes)
}
fn replace(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    let temp = dir.join(format!(".pending-{}", std::process::id()));
    let mut f = File::create_new(&temp).map_err(|_| "Cannot stage catalogue")?;
    let res = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    if res.and_then(|_| fs::rename(&temp, dir.join(name))).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("Save failed. Check folder permissions and free space");
    }
    Ok(())
}
const CURRENT: &str = "profiles.json";
const BACKUP: &str = "previous.json";
fn change(dir: &Path, action: &str, incoming: Option<Catalogue>, confirm: bool) -> Result<()> {
    checked_change(dir, action, incoming, confirm, None)
}

pub fn load() -> Result<Option<Catalogue>> {
    read(&root()?.join(CURRENT))
}

pub fn save(before: &Option<Catalogue>, updated: Catalogue) -> Result<()> {
    let validated = parse(encode(&updated)?.as_slice())?;
    checked_change(&root()?, "replace", Some(validated), true, Some(before))
}

fn checked_change(
    dir: &Path,
    action: &str,
    incoming: Option<Catalogue>,
    confirm: bool,
    expected: Option<&Option<Catalogue>>,
) -> Result<()> {
    for file in [CURRENT, BACKUP, "writer.lock"] {
        reject_link(&dir.join(file))?;
    }
    if confirm {
        fs::create_dir_all(dir).map_err(|_| "Cannot create user folder")?;
    }
    let _lock = if confirm {
        let file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("writer.lock"))
            .map_err(|_| "Cannot open writer lock")?;
        file.try_lock().map_err(|_| "Another writer is active")?;
        Some(file)
    } else {
        None
    };
    let current = read(&dir.join(CURRENT));
    let recovery = action == "restore";
    let previous = match current {
        Ok(x) => x,
        Err(_) if recovery => {
            println!("Unreadable current file. Recovery will replace it.");
            None
        }
        Err(e) => return Err(e),
    };
    if expected.is_some_and(|initial| initial != &previous) {
        return Err("Profiles changed on disk. Reload before saving.");
    }
    let empty = Catalogue {
        version: 1,
        folders: Vec::new(),
        connections: Vec::new(),
    };
    let old = previous.as_ref().unwrap_or(&empty);
    let next = if recovery {
        read(&dir.join(BACKUP))?.ok_or("No recovery copy")?
    } else {
        let input = incoming.ok_or("Missing import")?;
        if action == "merge" {
            let mut records = old.connections.clone();
            let positions: BTreeMap<_, _> = records
                .iter()
                .enumerate()
                .map(|(i, e)| (key(e), i))
                .collect();
            for e in input.connections {
                if let Some(&i) = positions.get(&key(&e)) {
                    records[i] = e;
                } else {
                    records.push(e);
                }
            }
            if records.len() > 4096 {
                return Err("Too many merged entries");
            }
            let mut folders = old.folders.clone();
            for folder in input.folders {
                if !folders.iter().any(|x| x.eq_ignore_ascii_case(&folder)) {
                    folders.push(folder);
                }
            }
            if folders.len() > 1024 {
                return Err("Too many merged folders");
            }
            Catalogue {
                version: 1,
                folders,
                connections: records,
            }
        } else {
            input
        }
    };
    let bytes = encode(&next)?;
    let changes = diff(old, &next);
    if expected.is_none() {
        for line in &changes {
            println!("{line}");
        }
    }
    if !confirm {
        println!("Preview only. Repeat with --confirm to save.");
        return Ok(());
    }
    if changes.is_empty() && previous.is_some() {
        if expected.is_none() {
            println!("Already current");
        }
        return Ok(());
    }
    if let Some(old) = previous.filter(|_| !recovery) {
        replace(dir, BACKUP, &encode(&old)?)?;
    }
    replace(dir, CURRENT, &bytes)?;
    if expected.is_none() {
        println!("Saved {} profiles locally", next.connections.len());
    }
    Ok(())
}
pub fn run(args: &[std::ffi::OsString]) -> Result<()> {
    let dir = root()?;
    let action = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if matches!(action, "list" | "export") && args.len() == 1 {
        let data = read(&dir.join(CURRENT))?.ok_or("No saved catalogue")?;
        if action == "export" {
            println!(
                "{}",
                serde_json::to_string_pretty(&data).map_err(|_| "Cannot export")?
            );
        } else {
            for e in data.connections {
                println!("{}", e.summary(false));
            }
        }
        return Ok(());
    }
    let commit = args.len() == 2 && args[1] == "--confirm";
    if !matches!(action, "merge" | "replace" | "restore") || (args.len() != 1 && !commit) {
        return Err("store list|export|merge|replace|restore [--confirm]");
    }
    let input = if action == "restore" {
        None
    } else {
        Some(parse(io::stdin().lock())?)
    };
    change(&dir, action, input, commit)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        let dir = std::env::temp_dir().join(format!(
            "wrt-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let sample = || parse(include_bytes!("../example.json").as_slice()).unwrap();
        let load = || read(&dir.join(CURRENT)).unwrap().unwrap().connections;
        change(&dir, "replace", Some(sample()), false).unwrap();
        assert!(!dir.exists());
        change(&dir, "merge", Some(sample()), true).unwrap();
        assert!(checked_change(&dir, "replace", Some(sample()), true, Some(&None)).is_err());
        let mut update = sample();
        update.connections.pop();
        update.connections[0].host = "updated.invalid".into();
        change(&dir, "merge", Some(update), true).unwrap();
        assert_eq!(load().len(), 2);
        assert!(load().iter().any(|e| e.host == "updated.invalid"));
        change(&dir, "restore", None, true).unwrap();
        assert_eq!(load(), sample().connections);
        fs::write(dir.join(CURRENT), b"corrupt").unwrap();
        assert!(change(&dir, "replace", Some(sample()), true).is_err());
        change(&dir, "restore", None, true).unwrap();
        assert_eq!(load(), sample().connections);
        let lock = File::open(dir.join("writer.lock")).unwrap();
        lock.lock().unwrap();
        assert!(change(&dir, "replace", Some(sample()), true).is_err());
        drop(lock);
        for f in [CURRENT, BACKUP, "writer.lock"] {
            fs::remove_file(dir.join(f)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}
