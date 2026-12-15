#[path = "local/live.rs"]
pub mod live;
#[path = "local/output.rs"]
pub mod output;
use super::Result;
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS},
        System::EventLog::*,
    },
};
struct Owned(EVT_HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: one owner per successfully acquired handle, dropped on this thread.
        unsafe {
            let _ = EvtClose(self.0);
        }
    }
}
fn valid_xml_size(bytes: u32) -> bool {
    (2..=4194304).contains(&bytes) && bytes.is_multiple_of(2)
}
#[test]
fn xml_limits() {
    for size in [0, 1, 3, 4194305, 4194306, u32::MAX] {
        assert!(!valid_xml_size(size))
    }
    assert!(valid_xml_size(2) && valid_xml_size(4194304));
}
fn render(event: &Owned) -> Result<String> {
    let (mut bytes, mut props) = (0, 0);
    // SAFETY: live event, null context for XML, size probe has no output buffer.
    match unsafe {
        EvtRender(
            None,
            event.0,
            EvtRenderEventXml.0,
            0,
            None,
            &mut bytes,
            &mut props,
        )
    } {
        Err(e) if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => (),
        Err(e) => return Err(e.into()),
        Ok(()) => return Err("unexpected empty render".into()),
    }
    if !valid_xml_size(bytes) {
        return Err("invalid or oversized XML".into());
    }
    let mut data = vec![0u16; bytes as usize / 2];
    let capacity = bytes;
    // SAFETY: aligned writable allocation has exactly capacity bytes.
    unsafe {
        EvtRender(
            None,
            event.0,
            EvtRenderEventXml.0,
            capacity,
            Some(data.as_mut_ptr().cast()),
            &mut bytes,
            &mut props,
        )?;
    }
    if bytes != capacity || data.pop() != Some(0) {
        return Err("invalid XML size or terminator".into());
    }
    Ok(String::from_utf16(&data)?)
}
pub fn channels(mut emit: impl FnMut(String) -> Result<()>) -> Result<()> {
    // SAFETY: local session, enumeration stays on its creator thread.
    let list = Owned(unsafe { EvtOpenChannelEnum(None, 0)? });
    let mut buf = [0u16; 32768];
    loop {
        let mut used = 0;
        // SAFETY: valid enum handle and writable slice.
        match unsafe { EvtNextChannelPath(list.0, Some(&mut buf), &mut used) } {
            Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => return Ok(()),
            Err(e) => return Err(e.into()),
            Ok(()) => emit(String::from_utf16(
                buf.get(..used as usize)
                    .and_then(|s| s.strip_suffix(&[0]))
                    .ok_or("invalid channel name")?,
            )?)?,
        }
    }
}

pub fn file_check(name: &str, output: bool) -> Result<Vec<std::fs::File>> {
    use std::os::windows::fs::OpenOptionsExt;
    use windows::Win32::Storage::FileSystem::*;
    let mut guards = Vec::new();
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    let b = name.as_bytes();
    if b.len() < 4
        || !b[0].is_ascii_alphabetic()
        || &b[1..3] != b":\\"
        || name[3..].contains([':', '/'])
        || (!output && !name.to_ascii_lowercase().ends_with(".evtx"))
    {
        return Err("expected absolute local path with valid extension".into());
    }
    let root = [b[0] as u16, 58, 92, 0];
    // SAFETY: terminated drive root. Accept DRIVE_FIXED only.
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
        return Err("fixed drive required".into());
    }
    let mut path = std::path::PathBuf::from(&name[..3]);
    for part in name[3..].split('\\') {
        let base = part
            .split('.')
            .next()
            .unwrap_or_default()
            .trim()
            .to_uppercase();
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (base.starts_with("COM") || base.starts_with("LPT")) && base.chars().count() == 4
        {
            return Err("ambiguous path".into());
        }
        path.push(part);
        if output && path == std::path::Path::new(name) {
            match path.symlink_metadata() {
                Ok(_) => return Err("destination exists".into()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
            return Ok(guards);
        }
        // Keep every component open without delete sharing through the operation.
        let handle = std::fs::File::options()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&path)?;
        let metadata = handle.metadata()?;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err("reparse point rejected".into());
        }
        if (output || path != std::path::Path::new(name)) && !metadata.is_dir() {
            return Err("expected directory".into());
        }
        guards.push(handle);
    }
    if !path.is_file() {
        return Err("regular file required".into());
    }
    Ok(guards)
}

fn enabled(path: PCWSTR) -> windows::core::Result<bool> {
    // SAFETY: caller keeps the terminated channel name alive. Read one aligned variant.
    unsafe {
        let h = Owned(EvtOpenChannelConfig(None, path, 0)?);
        let mut v = EVT_VARIANT::default();
        let size = std::mem::size_of_val(&v) as u32;
        let mut used = 0;
        EvtGetChannelConfigProperty(
            h.0,
            EvtChannelConfigEnabled,
            0,
            size,
            Some(&mut v),
            &mut used,
        )?;
        if used != size || v.Type != EvtVarTypeBoolean.0 as u32 {
            return Err(windows::core::Error::from_hresult(windows::core::HRESULT(
                0x8007000du32 as i32,
            )));
        }
        Ok(v.Anonymous.BooleanVal.as_bool())
    }
}

pub fn status(name: &str) -> Result<&'static str> {
    if name.is_empty() || name.contains(['\\', ':', '*', '?']) {
        return Err("invalid channel".into());
    }
    let buf: Vec<_> = name.encode_utf16().chain([0]).collect();
    let path = PCWSTR(buf.as_ptr());
    let probe = || -> windows::core::Result<&'static str> {
        if !enabled(path)? {
            return Ok("disabled");
        }
        // SAFETY: local forward query and one writable result slot.
        unsafe {
            let q = Owned(EvtQuery(None, path, PCWSTR::null(), EvtQueryChannelPath.0)?);
            let mut slot = [0];
            let mut n = 0;
            EvtNext(q.0, &mut slot, 500, 0, &mut n)?;
            if n == 1 && slot[0] != 0 {
                drop(Owned(EVT_HANDLE(slot[0])));
                Ok("readable")
            } else {
                Ok("unknown")
            }
        }
    };
    match probe() {
        Ok(s) => Ok(s),
        Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => Ok("empty"),
        Err(e) if e.code() == windows::Win32::Foundation::ERROR_ACCESS_DENIED.to_hresult() => {
            Ok("denied")
        }
        Err(e)
            if e.code() == windows::Win32::Foundation::ERROR_EVT_CHANNEL_NOT_FOUND.to_hresult() =>
        {
            Ok("missing")
        }
        Err(e) => Err(e.into()),
    }
}

// Per-query, owner-thread-only LRU. Never carry publisher handles between sources.
#[derive(Default)]
struct Publishers(std::collections::VecDeque<(String, Owned)>);
impl Publishers {
    fn message(&mut self, event: &Owned, provider: &str) -> Result<String> {
        // SAFETY: use registered local resources only. Both handles remain live during formatting.
        unsafe {
            if let Some(i) = self.0.iter().position(|(p, _)| p == provider) {
                if let Some(hit) = self.0.remove(i) {
                    self.0.push_front(hit);
                }
            } else {
                let name: Vec<_> = provider.encode_utf16().chain([0]).collect();
                if self.0.len() == 32 {
                    self.0.pop_back();
                }
                let opened = Owned(EvtOpenPublisherMetadata(
                    None,
                    PCWSTR(name.as_ptr()),
                    PCWSTR::null(),
                    0,
                    0,
                )?);
                self.0.push_front((provider.to_owned(), opened));
            }
            let meta = &self.0[0].1;
            let mut used = 0;
            let format = |buf: Option<&mut [u16]>, n: &mut u32| {
                EvtFormatMessage(
                    Some(meta.0),
                    Some(event.0),
                    0,
                    None,
                    EvtFormatMessageEvent.0,
                    buf,
                    n,
                )
            };
            match format(None, &mut used) {
                Err(e) if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => (),
                Err(e) => return Err(e.into()),
                Ok(()) => return Err("empty publisher message".into()),
            }
            if !(1..=2097152).contains(&used) {
                return Err("message size limit".into());
            }
            let mut data = vec![0; used as usize];
            format(Some(&mut data), &mut used)?;
            let text = data
                .get(..used as usize)
                .and_then(|s| s.strip_suffix(&[0]))
                .ok_or("invalid message")?;
            Ok(String::from_utf16(text)?)
        }
    }
}
pub fn read(
    channel: &str,
    file: bool,
    filter: &str,
    messages: bool,
    limit: usize,
    stop: impl Fn() -> Option<&'static str>,
    mut emit: impl FnMut(&str, serde_json::Value) -> Result<bool>,
) -> Result<&'static str> {
    let _guards;
    let mode = if file {
        _guards = file_check(channel, false)?;
        EvtQueryFilePath
    } else {
        if channel.is_empty() || channel.contains(['\\', ':', '*', '?']) {
            return Err("invalid channel".into());
        }
        EvtQueryChannelPath
    };
    let xpath: Vec<_> = filter.encode_utf16().chain([0]).collect();
    let path: Vec<_> = channel.encode_utf16().chain([0]).collect();
    // SAFETY: terminated strings outlive call. Query stays on this thread.
    let query = Owned(unsafe {
        EvtQuery(
            None,
            PCWSTR(path.as_ptr()),
            PCWSTR(xpath.as_ptr()),
            mode.0 | EvtQueryReverseDirection.0,
        )?
    });
    let mut publishers = Publishers::default();
    for _ in 0..limit {
        if let Some(reason) = stop() {
            return Ok(reason);
        }
        let mut slot = [0isize];
        let mut returned = 0;
        // SAFETY: query is live and the slice describes one writable handle.
        match unsafe { EvtNext(query.0, &mut slot, 1000, 0, &mut returned) } {
            Err(e) if e.code() == ERROR_NO_MORE_ITEMS.to_hresult() => return Ok("exhausted"),
            Err(e) => return Err(e.into()),
            Ok(()) if returned == 1 && slot[0] != 0 => {
                let event = Owned(EVT_HANDLE(slot[0]));
                let xml = render(&event)?;
                let mut row = super::summary(&xml)?;
                if messages {
                    match row["provider"]
                        .as_str()
                        .ok_or_else(|| Box::<dyn std::error::Error>::from("missing provider"))
                        .and_then(|p| publishers.message(&event, p))
                    {
                        Ok(s) => row["message"] = s.into(),
                        Err(e) => {
                            row["message_error"] = e.to_string().into();
                            row["message"] = serde_json::Value::Null;
                        }
                    }
                }
                drop(event);
                if let Some(reason) = stop() {
                    return Ok(reason);
                }
                if !emit(&xml, row)? {
                    return Ok("stopped");
                }
            }
            _ => return Err("invalid event count".into()),
        }
    }
    Ok("scan limit")
}
