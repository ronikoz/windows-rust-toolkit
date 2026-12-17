use serde_json::{json, Value};
use std::{io, mem::size_of, ptr::null};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_MORE_DATA},
    System::Services::*,
};

struct Manager(SC_HANDLE);
impl Drop for Manager {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid service enumeration or size limit reached",
    )
}
fn label(buf: &[usize], p: *const u16) -> io::Result<String> {
    let offset = (p as usize)
        .checked_sub(buf.as_ptr() as usize)
        .ok_or_else(invalid)?;
    if !offset.is_multiple_of(2) {
        return Err(invalid());
    }
    // The initialized, word-aligned allocation lives through both string copies.
    let words = unsafe {
        std::slice::from_raw_parts(buf.as_ptr().cast::<u16>(), std::mem::size_of_val(buf) / 2)
    };
    let tail = words.get(offset / 2..).ok_or_else(invalid)?;
    let end = tail.iter().position(|v| *v == 0).ok_or_else(invalid)?;
    String::from_utf16(&tail[..end]).map_err(|_| invalid())
}
fn state(n: u32) -> &'static str {
    match n {
        SERVICE_RUNNING => "Running",
        SERVICE_STOPPED => "Stopped",
        SERVICE_PAUSED => "Paused",
        SERVICE_START_PENDING => "Start Pending",
        SERVICE_STOP_PENDING => "Stop Pending",
        SERVICE_CONTINUE_PENDING => "Continue Pending",
        SERVICE_PAUSE_PENDING => "Pause Pending",
        _ => "Unknown",
    }
}
fn pid(s: u32, id: u32) -> Option<u32> {
    (id != 0
        && matches!(
            s,
            SERVICE_RUNNING | SERVICE_PAUSED | SERVICE_PAUSE_PENDING | SERVICE_CONTINUE_PENDING
        ))
    .then_some(id)
}
fn snapshot() -> io::Result<Vec<Value>> {
    // Local active database only. No service control handles.
    let handle = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let manager = Manager(handle);
    const SIZE: usize = 256 * 1024;
    let mut resume = 0;
    let mut rows = Vec::new();
    for _ in 0..16 {
        let mut buf = vec![0usize; SIZE / size_of::<usize>()];
        let (mut needed, mut count) = (0, 0);
        let previous = resume;
        let ok = unsafe {
            EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast(),
                SIZE as u32,
                &mut needed,
                &mut count,
                &mut resume,
                null(),
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_MORE_DATA {
                return Err(io::Error::from_raw_os_error(code as i32));
            }
            if previous == resume || count == 0 {
                return Err(invalid());
            }
        }
        if count as usize > SIZE / size_of::<ENUM_SERVICE_STATUS_PROCESSW>() {
            return Err(invalid());
        }
        // The API wrote count records followed by UTF-16 strings into this page.
        let records = unsafe {
            std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            )
        };
        for r in records {
            let s = &r.ServiceStatusProcess;
            rows.push(json!({"name":label(&buf,r.lpServiceName)?,"display":label(&buf,r.lpDisplayName)?,"state":state(s.dwCurrentState),"pid":pid(s.dwCurrentState,s.dwProcessId)}));
        }
        if ok != 0 {
            return Ok(rows);
        }
    }
    Err(invalid())
}
fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let q = args
        .next()
        .unwrap_or_default()
        .into_string()
        .map_err(|_| invalid())?
        .to_lowercase();
    if args.next().is_some() || q == "--help" {
        eprintln!("service-viewer [name-fragment]   Local visible Win32 services, JSON lines. Null PID means unavailable.");
        return if q == "--help" {
            Ok(())
        } else {
            Err(io::ErrorKind::InvalidInput.into())
        };
    }
    let mut rows = snapshot()?;
    let total = rows.len();
    rows.retain(|r| {
        ["name", "display"].iter().any(|k| {
            r[*k]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .contains(&q)
        })
    });
    rows.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    eprintln!(
        "{} matches among {total} visible local Win32 services",
        rows.len()
    );
    use io::Write;
    let mut out = io::stdout().lock();
    for row in rows {
        writeln!(out, "{row}")?
    }
    Ok(())
}
#[test]
fn transient_process_ids() {
    assert_eq!(pid(SERVICE_START_PENDING, 123), None);
    assert_eq!(pid(SERVICE_STOPPED, 123), None);
    assert_eq!(pid(SERVICE_RUNNING, 0), None);
    assert_eq!(pid(SERVICE_RUNNING, 123), Some(123));
    assert_eq!(state(999), "Unknown");
}
#[test]
fn bounded_strings() {
    let b = [usize::MAX];
    assert!(label(&b, null()).is_err());
    assert!(label(&b, b.as_ptr().cast()).is_err());
    let b = [65usize];
    assert_eq!(label(&b, b.as_ptr().cast()).unwrap(), "A");
}
