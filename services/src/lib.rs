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
pub fn snapshot() -> io::Result<Vec<Value>> {
    // Local active database only. No service control handles.
    let handle = unsafe {
        OpenSCManagerW(
            null(),
            null(),
            SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT,
        )
    };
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
            let name = label(&buf, r.lpServiceName)?;
            let config = configuration(&manager, &name);
            rows.push(json!({"name":name,"startup":config.as_ref().map(|c|c.0),"dependencies":config.map(|c|c.1),"display":label(&buf,r.lpDisplayName)?,"state":state(s.dwCurrentState),"pid":pid(s.dwCurrentState,s.dwProcessId)}));
        }
        if ok != 0 {
            return Ok(rows);
        }
    }
    Err(invalid())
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

// Query rights only. A denied or malformed record leaves both fields unavailable.
fn configuration(manager: &Manager, name: &str) -> Option<(&'static str, Vec<String>)> {
    let key: Vec<_> = name.encode_utf16().chain([0]).collect();
    let handle = unsafe { OpenServiceW(manager.0, key.as_ptr(), SERVICE_QUERY_CONFIG) };
    if handle.is_null() {
        return None;
    }
    let service = Manager(handle);
    // QueryServiceConfigW supports at most 8 KiB.
    let mut buf = [0usize; 8192 / size_of::<usize>()];
    let ptr = buf.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    let mut needed = 0;
    if unsafe { QueryServiceConfigW(service.0, ptr, 8192, &mut needed) } == 0 {
        return None;
    }
    let config = unsafe { &*ptr };
    let startup = match config.dwStartType {
        SERVICE_AUTO_START => "Auto",
        SERVICE_DEMAND_START => "Manual",
        SERVICE_DISABLED => "Disabled",
        SERVICE_SYSTEM_START => "System",
        SERVICE_BOOT_START => "Boot",
        _ => "Unknown",
    };
    let mut deps = Vec::new();
    let mut p = config.lpDependencies;
    while !p.is_null() {
        let dep = label(&buf, p).ok()?;
        if dep.is_empty() {
            break;
        }
        p = p.wrapping_add(dep.encode_utf16().count() + 1);
        deps.push(dep);
    }
    Some((startup, deps))
}
