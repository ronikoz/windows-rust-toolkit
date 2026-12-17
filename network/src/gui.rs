#![windows_subsystem = "windows"]
#[path = "../../src/snapshot_window.rs"]
mod window;
use serde_json::Value;
use window::clean;
fn main() -> std::io::Result<()> {
    window::run()
}
use network_viewer::snapshot;
const TITLE: &str = "Network Viewer    /    Windows Rust Toolkit";
const HEADING: &str = "Network Viewer    /    Local computer";
const SEARCH: &str =
    "Search process, address or state    •    Try TCP Listen, L:443, R:443 or PID:1234";
const LIST_NAME: &str = "endpoints";
const VIEWS: [&str; 4] = ["All", "Listeners", "Established", "UDP"];
fn in_view(r: &Value, i: usize) -> bool {
    match i {
        0 => true,
        1 => r["state"] == "Listen",
        2 => r["state"] == "Established",
        3 => r["protocol"] == "UDP",
        _ => false,
    }
}
const TIP:&str="Use L:443 for a local port, R:443 for a remote port or PID:1234 for a process. UDP rows have no remote peer.";
const HEADERS: &[(&str, i32)] = &[
    ("Protocol", 96),
    ("Local endpoint", 205),
    ("State", 130),
    ("Remote endpoint", 210),
    ("PID", 80),
    ("Process", 240),
];
fn endpoint(r: &Value, local: bool) -> String {
    let (a, p) = if local {
        ("local_address", "local_port")
    } else {
        ("remote_address", "remote_port")
    };
    let Some(ip) = r[a].as_str() else {
        return "—".into();
    };
    if ip.contains(':') {
        format!("[{ip}]:{}", r[p])
    } else {
        format!("{ip}:{}", r[p])
    }
}
fn field(r: &Value, i: usize) -> String {
    match i {
        0 => format!(
            "{} {}",
            r["protocol"].as_str().unwrap_or("?"),
            r["family"].as_str().unwrap_or("?")
        ),
        1 => endpoint(r, true),
        2 => r["state"].as_str().unwrap_or("Unknown").into(),
        3 => endpoint(r, false),
        4 => r["pid"].to_string(),
        5 => clean(r["process"].as_str().unwrap_or("Unavailable")),
        _ => String::new(),
    }
}
fn matches_query(r: &Value, q: &str) -> bool {
    q.split_whitespace().all(|word| {
        for (prefix, key) in [("l:", "local_port"), ("r:", "remote_port"), ("pid:", "pid")] {
            if let Some(v) = word.strip_prefix(prefix) {
                return !v.is_empty()
                    && v.bytes().all(|b| b.is_ascii_digit())
                    && v.parse::<u32>()
                        .is_ok_and(|n| r[key].as_u64() == Some(n as u64));
            }
        }
        (0..HEADERS.len()).any(|i| field(r, i).to_lowercase().contains(word))
    })
}
fn details(r: &Value, draft: bool) -> String {
    let summary = format!(
        "{}    {}    PID {}    {}\r\nLocal: {}    Remote: {}",
        field(r, 0),
        field(r, 2),
        field(r, 4),
        field(r, 5),
        field(r, 1),
        field(r, 3)
    );
    let ts = r["captured_unix_ms"].as_u64().unwrap_or_default();
    let t = ts / 1000;
    let when = format!(
        "Snapshot started {:02}:{:02}:{:02} UTC",
        t / 3600 % 24,
        t / 60 % 60,
        t % 60
    );
    let when = match r["table_read_span_us"].as_u64() {
        Some(us) => format!("{when}  |  4 table reads over {us} us"),
        None => when,
    };
    if draft {
        return format!("Network investigation    /    {when}\r\n{summary}\r\nHost and date: [verify]    Impact: [describe]\r\nNext check: [confirm service and firewall policy]");
    }
    let note=match r["state"].as_str(){
 Some("Listen")=>"TCP listener. Check the local address and inbound firewall rules. Listening alone cannot prove reachability.",
 Some("Bound")=>"UDP binding. No peer is reported. A port can be reused between snapshots. Press F5 to recheck.",
 _=>"TCP snapshot. The local and remote columns do not establish which side initiated the connection."
 };
    format!("{summary}\r\n{when}\r\n\r\n{note}\r\nReview addresses and process names before sharing a draft.")
}
#[test]
fn exact_filters() {
    let r = serde_json::json!({"local_port":443,"remote_port":1443,"pid":543,"local_address":"::1","state":"Listen"});
    assert!(matches_query(&r, "listen l:443 pid:543"));
    assert!(matches_query(&r, "r:1443"));
    for q in ["r:443", "pid:54", "l:", "l:-1", "l:65536", "pid:4294967296"] {
        assert!(!matches_query(&r, q))
    }
    assert_eq!(endpoint(&r, true), "[::1]:443");
}
#[test]
fn draft_sanitizes_image() {
    let r = serde_json::json!({"process":"a\nb\u{202e}c","state":"Bound"});
    assert_eq!(field(&r, 5), "abc");
    assert!(details(&r, false).contains("UDP binding"));
    let timed = serde_json::json!({"table_read_span_us":123});
    for draft in [true, false] {
        assert!(details(&timed, draft).contains("4 table reads over 123 us"));
        assert!(!details(&r, draft).contains("table reads"));
    }
}
