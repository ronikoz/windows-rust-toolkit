//! Endpoint-only import. Never execute the file or pass its settings to a client.
use super::rdp_file::parse;
use std::{
    fs::{self, File},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, Prefix},
};
use windows::{core::PCWSTR, Win32::Storage::FileSystem::GetDriveTypeW};

const LOCAL: &str = "Choose a local .rdp file on a fixed disk without links";
fn local_file(path: &Path) -> Result<File, &'static str> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(LOCAL);
    };
    let Prefix::Disk(drive) = prefix.kind() else {
        return Err(LOCAL);
    };
    if parts.next() != Some(Component::RootDir)
        || !path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("rdp"))
    {
        return Err(LOCAL);
    }
    let root = [drive as u16, 58, 92, 0];
    // SAFETY: root is a NUL-terminated drive root, valid throughout the call.
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
        return Err(LOCAL);
    }
    let mut checked = std::path::PathBuf::from(format!("{}:\\", drive as char));
    // Reject reparse points, offline files and recall-on-access placeholders.
    const BLOCKED: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(LOCAL);
        };
        let s = name.to_str().ok_or(LOCAL)?;
        let base = s
            .split('.')
            .next()
            .unwrap_or_default()
            .trim_end()
            .to_ascii_uppercase();
        if s.contains(':')
            || s.ends_with([' ', '.'])
            || matches!(
                base.as_str(),
                "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
            )
            || ["COM", "LPT"].iter().any(|p| {
                base.strip_prefix(p)
                    .is_some_and(|v| v.chars().count() == 1 && "0123456789¹²³".contains(v))
            })
        {
            return Err(LOCAL);
        }
        checked.push(name);
        let meta = fs::symlink_metadata(&checked).map_err(|_| LOCAL)?;
        if meta.file_attributes() & BLOCKED != 0 {
            return Err(LOCAL);
        }
    }
    let file = File::options()
        .read(true)
        .custom_flags(0x00200000) // FILE_FLAG_OPEN_REPARSE_POINT
        .open(checked)
        .map_err(|_| LOCAL)?;
    let meta = file.metadata().map_err(|_| LOCAL)?;
    if !meta.is_file() || meta.file_attributes() & BLOCKED != 0 {
        return Err(LOCAL);
    }
    Ok(file)
}

pub fn read(path: &Path) -> Result<super::Entry, &'static str> {
    let file = local_file(path)?;
    parse(
        file,
        path.file_stem().and_then(|v| v.to_str()).ok_or(LOCAL)?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        for path in [
            r"\\example\share\a.rdp",
            r"\\?\C:\a.rdp",
            r"C:a.rdp",
            "a.rdp",
            r"C:\a.txt",
        ] {
            assert!(read(Path::new(path)).is_err());
        }
    }
}
