#![windows_subsystem = "windows"]
#[path = "snapshot_window.rs"]
mod window;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{LazyLock, Mutex},
    time::Duration,
};
use window::clean;

fn main() -> io::Result<()> {
    window::run()
}
const VIEWER: usize = window::desk::RESOURCE;
const TITLE: &str = "Resource Viewer    /    Windows Rust Toolkit";
const HEADING: &str = "Resource Viewer   ·   Local snapshot";
const SEARCH: &str =
    "Search name, PID:1234 or Parent:4321    ·    F5 takes a new one-second sample";
const TIP:&str="Sorted by CPU in All   ·   Verified links in tree   ·   I/O includes non-disk transfers   ·   Dash = unavailable";
const LIST_NAME: &str = "processes";
const VIEWS: [&str; 4] = ["All", "CPU active", "I/O active", "Process tree"];
const HEADERS: &[(&str, i32)] = &[
    ("Process", 228),
    ("PID", 76),
    ("CPU %", 81),
    ("RAM MiB", 94),
    ("Read KiB/s", 105),
    ("Write KiB/s", 108),
    ("Parent PID", 100),
    ("Sample", 128),
];

fn snapshot() -> io::Result<Vec<Value>> {
    let mut sampler = resource_snapshot::Sampler::default();
    sampler.snapshot()?;
    std::thread::sleep(Duration::from_secs(1));
    let mut batch = sampler.snapshot()?;
    let mut rows = match batch["processes"].take() {
        Value::Array(rows) => rows,
        _ => return Err(io::Error::other("Missing process inventory")),
    };
    let when = sample_time(&batch["started_filetime"]);
    for row in &mut rows {
        row["when"] = json!(when);
        for k in ["disk_read_bytes_per_sec", "disk_write_bytes_per_sec"] {
            row[k] = batch[k].clone();
        }
        row["state"] = json!(match row["status"].as_str() {
            Some("sampled") => "Measured",
            Some("no_delta") => "No baseline",
            _ => "Unavailable",
        });
    }
    order(&mut rows);
    HISTORY
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .record(&rows);
    Ok(rows)
}

// F5 starts a fresh worker. Keep only consecutive observations, never full inventories.
const POINTS: usize = 20;
const TRACKED: usize = 1024;
type Identity = (u32, u64);
type Point = [Option<f64>; 2];
#[derive(Default)]
struct History(HashMap<Identity, VecDeque<Point>>);
static HISTORY: LazyLock<Mutex<History>> = LazyLock::new(Default::default);

fn identity(row: &Value) -> Option<Identity> {
    let pid = u32::try_from(row["pid"].as_u64()?).ok()?;
    let created = row["created_filetime"].as_str()?.parse::<u64>().ok()?;
    (created > 0).then_some((pid, created))
}

impl History {
    fn record(&mut self, rows: &[Value]) {
        let mut next = HashMap::new();
        for (id, row) in rows
            .iter()
            .filter_map(|r| Some((identity(r)?, r)))
            .take(TRACKED)
        {
            let mut points = self.0.remove(&id).unwrap_or_default();
            if points.len() == POINTS {
                points.pop_front();
            }
            points.push_back([
                row["cpu_percent"].as_f64(),
                row["working_set_bytes"].as_f64(),
            ]);
            next.insert(id, points);
        }
        self.0 = next;
    }

    fn trend(&self, row: &Value) -> String {
        let Some(points) = identity(row).and_then(|id| self.0.get(&id)) else {
            return "Trend unavailable for this process".into();
        };
        let peak = points.iter().filter_map(|p| p[1]).reduce(f64::max);
        let chart = |index: usize, scale: f64| -> String {
            points
                .iter()
                .map(|p| match p[index] {
                    None => '—',
                    Some(0.0) => '·',
                    Some(v) => ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                        [((v / scale * 8.).ceil() as usize).clamp(1, 8) - 1],
                })
                .collect()
        };
        format!("Snapshots → newest right ({}/{POINTS})    · zero    — unavailable\r\nCPU {} (0–100%)    RAM {} (peak {} MiB)",
            points.len(), chart(0, 100.), chart(1, peak.unwrap_or_default().max(1.)),
            number(&json!(peak), 1048576.))
    }
}

fn order(rows: &mut [Value]) {
    let cpu = |r: &Value| r["cpu_percent"].as_f64().unwrap_or(-1.);
    rows.sort_by(|a, b| {
        cpu(b)
            .total_cmp(&cpu(a))
            .then_with(|| a["pid"].as_u64().cmp(&b["pid"].as_u64()))
    });
    let mut children: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut stack = vec![];
    for (i, row) in rows.iter().enumerate().rev() {
        if let Some(parent) = row["parent_pid"].as_u64() {
            children.entry(parent).or_default().push(i)
        } else {
            stack.push((i, 0u32))
        }
    }
    // Parents are strictly older. Iteration avoids recursion on long chains.
    let mut ordinal = 0;
    while let Some((i, depth)) = stack.pop() {
        rows[i]["tree_order"] = json!(ordinal);
        rows[i]["depth"] = json!(depth);
        ordinal += 1;
        if let Some(kids) = rows[i]["pid"].as_u64().and_then(|p| children.remove(&p)) {
            stack.extend(kids.into_iter().map(|k| (k, depth + 1)));
        }
    }
}

fn in_view(r: &Value, i: usize) -> bool {
    let busy = |k: &str| r[k].as_f64().is_some_and(|v| v > 0.);
    match i {
        0 | 3 => true,
        1 => busy("cpu_percent"),
        2 => busy("read_bytes_per_sec") || busy("write_bytes_per_sec"),
        _ => false,
    }
}
fn number(v: &Value, unit: f64) -> String {
    match v.as_f64().map(|n| n / unit) {
        Some(n) if n > 0. && n < 0.01 => "<0.01".into(),
        Some(n) => format!("{n:.2}"),
        None => "—".into(),
    }
}
fn field(r: &Value, i: usize) -> String {
    match i {
        0 => clean(r["name"].as_str().unwrap_or("Unavailable")),
        1 | 6 => r[if i == 1 { "pid" } else { "parent_pid" }]
            .as_u64()
            .map_or_else(|| "—".into(), |n| n.to_string()),
        2 => number(&r["cpu_percent"], 1.),
        3 => number(&r["working_set_bytes"], 1048576.),
        4 => number(&r["read_bytes_per_sec"], 1024.),
        5 => number(&r["write_bytes_per_sec"], 1024.),
        7 => r["state"].as_str().unwrap_or("Unavailable").into(),
        _ => String::new(),
    }
}
fn matches_query(r: &Value, q: &str) -> bool {
    q.split_whitespace().all(|term| {
        for (prefix, key) in [("pid:", "pid"), ("parent:", "parent_pid")] {
            if let Some(id) = term.strip_prefix(prefix) {
                return id
                    .parse::<u32>()
                    .is_ok_and(|p| r[key].as_u64() == Some(p.into()));
            }
        }
        field(r, 0).to_lowercase().contains(term) || field(r, 1) == term
    })
}
fn sample_time(v: &Value) -> String {
    match v.as_str().and_then(|v| v.parse::<u64>().ok()) {
        Some(t) => {
            let seconds = t / 10_000_000;
            format!(
                "{:02}:{:02}:{:02} UTC",
                seconds / 3600 % 24,
                seconds / 60 % 60,
                seconds % 60
            )
        }
        None => "Time unavailable".into(),
    }
}
fn details(r: &Value, draft: bool) -> String {
    render_details(r, draft, !draft && window::desk::advanced())
}

fn render_details(r: &Value, draft: bool, advanced: bool) -> String {
    let f = |i| field(r, i);
    let header = if draft {
        "Resource investigation    /    Review before sharing\r\n"
    } else {
        ""
    };
    let footer = if draft {
        "Impact and time: [verify]    Next check: [describe]"
    } else {
        "Process I/O includes non-disk traffic. F5 refreshes this snapshot. A dash means unavailable."
    };
    let when = r["when"].as_str().unwrap_or("Time unavailable");
    let cpu = if r["cpu_percent"].is_number() {
        format!("{}%", f(2))
    } else {
        "—".into()
    };
    let mut body = format!("{header}{}    PID {}    •    {}    •    {when}\r\nCPU {cpu}    Working set {} MiB    Process read {} KiB/s    Write {} KiB/s",f(0),f(1),f(7),f(3),f(4),f(5));
    if !draft {
        let trend = HISTORY.lock().unwrap_or_else(|e| e.into_inner()).trend(r);
        body.push_str(&format!("\r\n{trend}"));
    }
    if advanced || draft {
        body.push_str(&format!(
            "\r\nParent PID {}    Physical disks (whole PC)    Read {} MiB/s    Write {} MiB/s",
            f(6),
            number(&r["disk_read_bytes_per_sec"], 1048576.),
            number(&r["disk_write_bytes_per_sec"], 1048576.)
        ));
    }
    if advanced && !draft {
        let created = identity(r).map_or_else(|| "—".into(), |(_, t)| t.to_string());
        body.push_str(&format!(
            "\r\nCreated (FILETIME) {created}    I/O interval {} s",
            number(&r["io_interval_seconds"], 1.)
        ));
    }
    format!("{body}\r\n{footer}")
}

#[test]
fn history_requires_consecutive_verified_identity() {
    let mut h = History::default();
    let mut r =
        json!({"pid":7,"created_filetime":"99","cpu_percent":0,"working_set_bytes":1048576});
    h.record(&[r.clone(), json!({"pid":8,"created_filetime":null})]);
    assert_eq!(h.0.len(), 1);
    r["cpu_percent"] = Value::Null;
    r["working_set_bytes"] = json!(2097152);
    h.record(std::slice::from_ref(&r));
    assert!(h.trend(&r).contains("CPU ·—"));
    assert!(h.trend(&r).contains("RAM ▄█ (peak 2.00 MiB)"));
    r["created_filetime"] = json!("100");
    h.record(std::slice::from_ref(&r));
    assert_eq!(h.0[&(7, 100)].len(), 1);
    assert!(!h.0.contains_key(&(7, 99)));
    h.record(&[]);
    assert!(h.0.is_empty());
}

#[test]
fn history_bounds_processes_and_evicts_oldest_sample() {
    let mut h = History::default();
    let rows: Vec<_> = (1..=TRACKED + 1)
        .map(|pid| json!({"pid":pid,"created_filetime":"1"}))
        .collect();
    h.record(&rows);
    assert_eq!(h.0.len(), TRACKED);
    for cpu in 1..=POINTS {
        h.record(&[json!({"pid":1,"created_filetime":"1","cpu_percent":cpu})]);
    }
    let points = &h.0[&(1, 1)];
    assert_eq!(points.len(), POINTS);
    assert_eq!(points[0][0], Some(1.));
}

#[test]
fn overview_and_advanced_keep_drafts_snapshot_only() {
    let row = json!({"pid":42,"created_filetime":"100","io_interval_seconds":1.25});
    let overview = render_details(&row, false, false);
    assert!(!overview.contains("Physical disks"));
    let advanced = render_details(&row, false, true);
    assert!(advanced.contains("Physical disks"));
    assert!(advanced.contains("Created (FILETIME) 100"));
    assert!(advanced.contains("I/O interval 1.25 s"));
    assert_eq!(
        render_details(&row, true, true),
        render_details(&row, true, false)
    );
    assert!(!details(&row, true).contains("Trend"));
}
#[test]
fn tree_is_independent_of_cpu_sort() {
    let mut rows = vec![
        json!({"pid":2,"parent_pid":1,"cpu_percent":10.0,"name":"Test.exe"}),
        json!({"pid":1,"cpu_percent":0.0}),
    ];
    order(&mut rows);
    assert_eq!(rows[0]["pid"], 2);
    assert_eq!(rows[1]["tree_order"], 0);
    assert_eq!(rows[0]["depth"], 1);
    assert!(matches_query(&rows[0], "test pid:2 parent:1"));
    assert!(!matches_query(&rows[0], "pid:21"));
    assert!(!matches_query(&rows[1], "parent:"));
    assert!(!in_view(&rows[1], 1));
    assert_eq!(field(&rows[1], 3), "—");
}

#[test]
fn details_preserve_missing_data_and_clean_names() {
    assert_eq!(sample_time(&json!("900610000000")), "01:01:01 UTC");
    let row = json!({"name":"a\nb\u{202e}c","pid":123,"state":"Unavailable"});
    let ticket = details(&row, true);
    assert!(ticket.contains("abc    PID 123"));
    assert!(ticket.contains("CPU — "));
    assert!(!ticket.contains("—%"));
}

#[test]
fn leaders_follow_visible_rows_and_require_complete_io() {
    let rows = [
        json!({"name":"A","pid":1,"cpu_percent":2,"read_bytes_per_sec":9000}),
        json!({"name":"B","pid":2,"cpu_percent":0,"working_set_bytes":1048576,"read_bytes_per_sec":512,"write_bytes_per_sec":512}),
    ];
    let top = window::leaders(&rows, &[0, 1]);
    assert_eq!(top[0].1, "1   ·   A");
    assert!(top[1].0.contains("1.00 MiB"));
    assert!(top[2].0.contains("1.00 KiB/s"));
    assert_eq!(window::leaders(&rows, &[1])[0].1, "No positive reading");
    assert_eq!(window::leaders(&rows, &[0])[2].1, "Unavailable");
}
