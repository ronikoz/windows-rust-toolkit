#![windows_subsystem = "windows"]
#[path = "../../src/gpu_ui.rs"]
mod gpu_ui;
#[path = "../../src/snapshot_window.rs"]
mod window;
use serde_json::Value;
use window::clean;
fn main() -> std::io::Result<()> {
    window::run()
}
use service_viewer::snapshot;
const TITLE: &str = "Service Viewer    /    Windows Rust Toolkit";
const HEADING: &str = "Service Viewer";
const SEARCH: &str = "Search services    ·    Name, state or PID:1234";
const LIST_NAME: &str = "services";
const VIEWS: [&str; 4] = ["All", "Running", "Stopped", "Auto + stopped"];
fn in_view(r: &Value, i: usize) -> bool {
    match i {
        0 => true,
        1 => r["state"] == "Running",
        2 => r["state"] == "Stopped",
        3 => r["state"] == "Stopped" && r["startup"] == "Auto",
        _ => false,
    }
}
const TIP:&str="Auto + stopped shows automatic services currently stopped. Some stop when idle or start after a delay. Check the System log before diagnosing a failure.";
const HEADERS: &[(&str, i32)] = &[
    ("Display name", 345),
    ("State", 125),
    ("Startup", 130),
    ("PID", 90),
    ("Service name", 300),
];
fn matches_query(r: &Value, q: &str) -> bool {
    if let Some(id) = q.strip_prefix("pid:") {
        return id
            .parse::<u32>()
            .is_ok_and(|n| n != 0 && r["pid"].as_u64() == Some(n.into()));
    }
    let line = (0..5)
        .map(|i| field(r, i))
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    q.split_whitespace().all(|w| line.contains(w))
}
fn field(r: &Value, i: usize) -> String {
    if i == 3 {
        return r["pid"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into());
    }
    ["display", "state", "startup", "pid", "name"]
        .get(i)
        .and_then(|k| r[*k].as_str())
        .map(clean)
        .unwrap_or_else(|| "Unavailable".into())
}
fn details(r: &Value, draft: bool) -> String {
    let title = format!("{} ({})", field(r, 0), field(r, 4));
    let status = format!(
        "State: {}    Startup: {}    PID: {}",
        field(r, 1),
        field(r, 2),
        field(r, 3)
    );
    if draft {
        return format!("Service investigation: {title}\r\n{status}\r\nHost and time: [verify]\r\nImpact: [describe]\r\nSystem log evidence: [add record IDs]\r\nNext action: [assign]");
    }
    let deps = match r["dependencies"].as_array() {
        None => "Unavailable".into(),
        Some(v) if v.is_empty() => "None listed".into(),
        Some(v) => v
            .iter()
            .filter_map(Value::as_str)
            .map(clean)
            .collect::<Vec<_>>()
            .join(", "),
    };
    format!("{status}\r\n{title}\r\nDepends on: {deps}\r\n\r\nCheck Event Viewer → System → Service Control Manager around the incident time. A stopped service may start on demand.")
}
#[test]
fn draft_excludes_dependencies_and_line_breaks() {
    let v = serde_json::json!({"display":"A\nInjected","dependencies":["Secret"]});
    let draft = details(&v, true);
    assert!(draft.contains("AInjected") && !draft.contains("Secret"));
    assert!(details(&v, false).contains("Secret"));
}
