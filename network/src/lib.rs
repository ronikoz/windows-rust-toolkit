use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io,
    net::{Ipv4Addr, Ipv6Addr},
    path::Path,
};
use windows_sys::Win32::{
    Foundation::*,
    NetworkManagement::IpHelper::*,
    Networking::WinSock::{AF_INET, AF_INET6},
    System::{SystemInformation::GetSystemTimeAsFileTime, Threading::*},
};

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Windows endpoint table is invalid or exceeded the snapshot limit",
    )
}
fn port(raw: u32) -> u16 {
    u16::from_be(raw as u16)
}
fn v4(raw: u32) -> String {
    Ipv4Addr::from(raw.to_ne_bytes()).to_string()
}
// Windows may supply host-order UDP zones. Prefer documented network
// order unless only the raw index maps to a local interface.
fn scope(raw: u32, exists: impl Fn(u32) -> bool) -> u32 {
    let converted = u32::from_be(raw);
    if raw != converted && !exists(converted) && exists(raw) {
        raw
    } else {
        converted
    }
}
fn v6(raw: [u8; 16], zone: u32) -> String {
    let zone = scope(zone, |id| {
        let mut luid = std::mem::MaybeUninit::uninit();
        // Only the status is needed. The API writes one NET_LUID_LH on success.
        unsafe { ConvertInterfaceIndexToLuid(id, luid.as_mut_ptr()) == 0 }
    });
    let ip = Ipv6Addr::from(raw);
    if zone == 0 {
        ip.to_string()
    } else {
        format!("{ip}%{zone}")
    }
}
fn state(n: u32) -> &'static str {
    match n {
        1 => "Closed",
        2 => "Listen",
        3 => "SynSent",
        4 => "SynReceived",
        5 => "Established",
        6 => "FinWait1",
        7 => "FinWait2",
        8 => "CloseWait",
        9 => "Closing",
        10 => "LastAck",
        11 => "TimeWait",
        12 => "DeleteTCB",
        _ => "Unknown",
    }
}
fn row(pid: u32, addr: String, p: u32, tcp: Option<(u32, String, u32)>) -> Value {
    let peer = tcp.as_ref().filter(|(s, _, _)| *s != 2);
    json!({"protocol":if tcp.is_some(){"TCP"}else{"UDP"},"family":if addr.contains(':'){"IPv6"}else{"IPv4"},"local_address":addr,"local_port":port(p),"remote_address":peer.map(|v|&v.1),"remote_port":peer.map(|v|port(v.2)),"state":tcp.as_ref().map(|v|state(v.0)).unwrap_or("Bound"),"pid":pid})
}
fn ticks(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}
fn valid_owner(created: u64, anchor: u64, exit: u64) -> bool {
    created > 0 && created < anchor && exit == 0
}
fn image(pid: u32, anchor: u64) -> Option<String> {
    if pid == 0 {
        return None;
    }
    // Both queries use the same kernel object. Do not attribute a recycled PID.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut times = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        let mut path = [0u16; 1024];
        let mut n = path.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut n) != 0
            && GetProcessTimes(
                h,
                &mut times[0],
                &mut times[1],
                &mut times[2],
                &mut times[3],
            ) != 0;
        CloseHandle(h);
        if !ok || !valid_owner(ticks(times[0]), anchor, ticks(times[1])) {
            return None;
        }
        let full = String::from_utf16(path.get(..n as usize)?).ok()?;
        Some(Path::new(&full).file_name()?.to_str()?.to_owned())
    }
}
fn decode(
    words: &[u32],
    count: usize,
    ip6: bool,
    tcp: bool,
    out: &mut Vec<Value>,
) -> io::Result<()> {
    if count > 65536usize.saturating_sub(out.len()) {
        return Err(invalid());
    }
    // These four C rows contain only DWORDs and byte arrays, with DWORD alignment.
    macro_rules! rows {
        ($ty:ty,$r:ident,$expr:expr) => {{
            let size = std::mem::size_of::<$ty>() / 4;
            if count > words.len() / size {
                return Err(invalid());
            }
            for chunk in words.chunks_exact(size).take(count) {
                let $r = unsafe { chunk.as_ptr().cast::<$ty>().read_unaligned() };
                out.push($expr);
            }
        }};
    }
    match (ip6, tcp) {
        (false, true) => rows!(
            MIB_TCPROW_OWNER_PID,
            r,
            row(
                r.dwOwningPid,
                v4(r.dwLocalAddr),
                r.dwLocalPort,
                Some((r.dwState, v4(r.dwRemoteAddr), r.dwRemotePort))
            )
        ),
        (true, true) => rows!(
            MIB_TCP6ROW_OWNER_PID,
            r,
            row(
                r.dwOwningPid,
                v6(r.ucLocalAddr, r.dwLocalScopeId),
                r.dwLocalPort,
                Some((
                    r.dwState,
                    v6(r.ucRemoteAddr, r.dwRemoteScopeId),
                    r.dwRemotePort
                ))
            )
        ),
        (false, false) => rows!(
            MIB_UDPROW_OWNER_PID,
            r,
            row(r.dwOwningPid, v4(r.dwLocalAddr), r.dwLocalPort, None)
        ),
        (true, false) => rows!(
            MIB_UDP6ROW_OWNER_PID,
            r,
            row(
                r.dwOwningPid,
                v6(r.ucLocalAddr, r.dwLocalScopeId),
                r.dwLocalPort,
                None
            )
        ),
    }
    Ok(())
}
struct EndpointTable {
    ip6: bool,
    tcp: bool,
    data: Vec<u32>,
}

impl EndpointTable {
    fn append(self, out: &mut Vec<Value>) -> io::Result<()> {
        let (count, words) = self.data.split_first().ok_or_else(invalid)?;
        decode(words, *count as usize, self.ip6, self.tcp, out)
    }
}

fn table(ip6: bool, tcp: bool) -> io::Result<EndpointTable> {
    let family = if ip6 { AF_INET6 } else { AF_INET } as u32;
    let mut bytes = 65536u32;
    for _ in 0..5 {
        if !(4..=8 * 1024 * 1024).contains(&bytes) {
            return Err(invalid());
        }
        let mut data = vec![0u32; bytes.div_ceil(4) as usize];
        // The buffer is DWORD aligned and contains at least bytes writable bytes.
        let code = unsafe {
            let p = data.as_mut_ptr().cast();
            if tcp {
                GetExtendedTcpTable(p, &mut bytes, 1, family, TCP_TABLE_OWNER_PID_ALL, 0)
            } else {
                GetExtendedUdpTable(p, &mut bytes, 1, family, UDP_TABLE_OWNER_PID, 0)
            }
        };
        match code {
            0 => return Ok(EndpointTable { ip6, tcp, data }),
            ERROR_INSUFFICIENT_BUFFER => continue,
            _ => return Err(io::Error::from_raw_os_error(code as i32)),
        }
    }
    Err(invalid())
}
pub fn snapshot() -> io::Result<Vec<Value>> {
    let mut at = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    unsafe { GetSystemTimeAsFileTime(&mut at) }
    // Keep JSON allocation, interface queries and name resolution outside the
    // sampling interval. Windows still supplies four separate snapshots.
    let start = std::time::Instant::now();
    let mut tables = Vec::with_capacity(4);
    for tcp in [true, false] {
        for ip6 in [false, true] {
            tables.push(table(ip6, tcp)?);
        }
    }
    let span_us = start.elapsed().as_micros() as u64;
    let mut out = Vec::new();
    for raw in tables {
        raw.append(&mut out)?;
    }
    let mut names = HashMap::new();
    for r in &mut out {
        let pid = r["pid"].as_u64().unwrap_or_default() as u32;
        r["process"] = if matches!(
            r["state"].as_str(),
            Some("TimeWait" | "Closed" | "DeleteTCB")
        ) {
            Value::Null
        } else {
            names
                .entry(pid)
                .or_insert_with(|| json!(image(pid, ticks(at))))
                .clone()
        };
        r["table_read_span_us"] = json!(span_us);
        r["captured_unix_ms"] = json!(ticks(at) / 10000 - 11644473600000);
    }
    Ok(out)
}
#[test]
fn endian_and_scope() {
    assert_eq!(port(0xabcd5000), 80);
    assert_eq!(port(65535), 65535);
    assert_eq!(v4(0x0100007f), "127.0.0.1");
    assert_eq!(scope(10, |id| id == 10), 10);
    assert_eq!(scope(10u32.to_be(), |id| id == 10), 10);
    assert_eq!(scope(10u32.to_be(), |_| true), 10);
    assert_eq!(v6(Ipv6Addr::LOCALHOST.octets(), 0), "::1");
}
#[test]
fn truncated_tables() {
    for a in [true, false] {
        for b in [true, false] {
            assert!(decode(&[1], 1, a, b, &mut vec![]).is_err());
            assert!(decode(&[], usize::MAX, a, b, &mut vec![]).is_err());
        }
    }
}
#[test]
fn no_false_peer() {
    for t in [None, Some((2, "0.0.0.0".into(), 0))] {
        let v = row(1, "::".into(), 0, t);
        assert!(v["remote_port"].is_null() && v["remote_address"].is_null())
    }
}
#[test]
fn pid_reuse() {
    assert!(valid_owner(5, 10, 0));
    assert!(!valid_owner(10, 10, 0));
    assert!(!valid_owner(11, 10, 0));
    assert!(!valid_owner(5, 10, 12));
}

#[test]
fn deferred_table_preserves_header_and_detects_truncation() {
    let mut rows = Vec::new();
    let udp = |data| EndpointTable {
        ip6: false,
        tcp: false,
        data,
    };
    udp(vec![1, 0x0100007f, 0x5000, 123])
        .append(&mut rows)
        .unwrap();
    assert_eq!(rows[0]["local_port"], 80);
    assert_eq!(rows[0]["pid"], 123);
    for data in [vec![], vec![1], vec![2, 0, 0, 0], vec![65536]] {
        assert!(udp(data).append(&mut rows).is_err());
    }
    udp(vec![0]).append(&mut rows).unwrap();
    assert_eq!(rows.len(), 1);
}
