use super::Reading;
use std::{io, mem::size_of, time::Instant};
use windows_sys::Win32::{
    Foundation::*,
    System::{
        Diagnostics::ToolHelp::*, ProcessStatus::*, SystemInformation::GetSystemTimeAsFileTime,
        Threading::*,
    },
};

struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        // Only successfully opened, uniquely owned handles reach this point.
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}
const ZERO: FILETIME = FILETIME {
    dwLowDateTime: 0,
    dwHighDateTime: 0,
};

pub fn processors() -> io::Result<u32> {
    match unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) } {
        0 => Err(io::Error::last_os_error()),
        n => Ok(n),
    }
}

pub fn enumerate() -> io::Result<(u64, Vec<(u32, u32)>)> {
    let mut start = ZERO;
    unsafe { GetSystemTimeAsFileTime(&mut start) }
    // Toolhelp freezes the PID and parent PID pairs together.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = Process(raw);
    // This C structure contains only integers and a UTF-16 buffer.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    if unsafe { Process32FirstW(snapshot.0, &mut entry) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut ids = Vec::new();
    loop {
        if ids.len() >= 65536 {
            return Err(io::Error::other("Process limit exceeded"));
        }
        ids.push((entry.th32ProcessID, entry.th32ParentProcessID));
        if unsafe { Process32NextW(snapshot.0, &mut entry) } == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_NO_MORE_FILES as i32) {
                return Err(e);
            }
            break;
        }
    }
    Ok((ticks(start), ids))
}
pub struct Sample {
    pub reading: Reading,
    pub working_set: Option<usize>,
    pub name: Option<String>,
}

pub fn read(pid: u32, anchor: u64) -> Option<Sample> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let process = Process(handle);
    let (mut created, mut exit, mut kernel, mut user) = (ZERO, ZERO, ZERO, ZERO);
    let at = Instant::now();
    // Keep the same handle for both reads. Never join counters by PID alone.
    if unsafe { GetProcessTimes(process.0, &mut created, &mut exit, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let created = ticks(created);
    if created == 0 || created >= anchor || ticks(exit) != 0 {
        return None;
    }
    let cpu = ticks(kernel).checked_add(ticks(user))?;
    // PROCESS_MEMORY_COUNTERS contains only integer fields.
    let mut mem: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let bytes = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    mem.cb = bytes;
    let ok = unsafe { K32GetProcessMemoryInfo(process.0, &mut mem, bytes) };
    let mut path = [0u16; 1024];
    let mut n = path.len() as u32;
    // Use this handle for the image too. Never emit the full path.
    let found = unsafe { QueryFullProcessImageNameW(process.0, 0, path.as_mut_ptr(), &mut n) };
    let name = (found != 0).then(|| {
        let raw = &path[..n as usize];
        let leaf = raw
            .rsplit(|c| *c == 92 || *c == 47)
            .next()
            .unwrap_or_default();
        String::from_utf16_lossy(leaf)
    });
    let mut counters: IO_COUNTERS = unsafe { std::mem::zeroed() };
    let io_at = Instant::now();
    let io = (unsafe { GetProcessIoCounters(process.0, &mut counters) } != 0).then_some((
        io_at,
        counters.ReadTransferCount,
        counters.WriteTransferCount,
    ));
    Some(Sample {
        reading: Reading {
            created,
            cpu,
            at,
            io,
        },
        working_set: (ok != 0).then_some(mem.WorkingSetSize),
        name,
    })
}

use windows_sys::Win32::System::Performance::*;

// Only local, fixed, English performance counter paths are accepted.
pub struct Disk {
    query: isize,
    read: isize,
    write: isize,
    ready: bool,
}
impl Drop for Disk {
    fn drop(&mut self) {
        // Closing the query also releases both counters.
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Disk {
    pub fn open() -> Option<Self> {
        let mut query = 0;
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut disk = Self {
            query,
            read: 0,
            write: 0,
            ready: false,
        };
        for (path, id) in [
            (r"\PhysicalDisk(_Total)\Disk Read Bytes/sec", &mut disk.read),
            (
                r"\PhysicalDisk(_Total)\Disk Write Bytes/sec",
                &mut disk.write,
            ),
        ] {
            let key: Vec<_> = path.encode_utf16().chain([0]).collect();
            if unsafe { PdhAddEnglishCounterW(query, key.as_ptr(), 0, id) } != 0 {
                return None;
            }
        }
        Some(disk)
    }
    fn value(counter: isize) -> Option<f64> {
        let mut v = std::mem::MaybeUninit::uninit();
        // Only access the double member when PDH confirms this formatted sample.
        unsafe {
            if PdhGetFormattedCounterValue(
                counter,
                PDH_FMT_DOUBLE,
                std::ptr::null_mut(),
                v.as_mut_ptr(),
            ) != 0
            {
                return None;
            }
            let v = v.assume_init();
            if !matches!(v.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA) {
                return None;
            }
            let n = v.Anonymous.doubleValue;
            (n.is_finite() && n >= 0.0).then_some(n)
        }
    }
    pub fn collect(&mut self) -> (Option<f64>, Option<f64>) {
        let prior = self.ready;
        self.ready = unsafe { PdhCollectQueryData(self.query) } == 0;
        if !self.ready || !prior {
            return (None, None);
        }
        (Self::value(self.read), Self::value(self.write))
    }
}
