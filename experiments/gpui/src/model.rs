use crate::{local, Result};
use gpui::SharedString;
use serde_json::Value;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, Receiver},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub const SOURCES: [&str; 3] = ["Demo", "Application", "System"];
pub const LEVELS: [&str; 6] = [
    "Always",
    "Critical",
    "Error",
    "Warning",
    "Information",
    "Verbose",
];
pub struct Row {
    pub time: String,
    pub provider: SharedString,
    pub id: SharedString,
    pub record: String,
    pub level: SharedString,
    pub detail: SharedString,
}
fn value(v: &Value) -> String {
    match v {
        Value::Null => "Unavailable".into(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}
impl Row {
    fn parse(v: &Value) -> Self {
        let level = v["level"]
            .as_u64()
            .and_then(|i| LEVELS.get(i as usize))
            .map(|s| SharedString::from(*s))
            .unwrap_or_else(|| value(&v["level"]).into());
        Self {
            time: value(&v["utc"]),
            provider: value(&v["provider"]).into(),
            id: value(&v["event_id"]).into(),
            record: value(&v["record_id"]),
            level,
            detail: value(
                v.get("message")
                    .filter(|m| !m.is_null())
                    .unwrap_or(&v["message_error"]),
            )
            .replace('\0', "␀")
            .into(),
        }
    }
    pub fn matches(&self, important: bool) -> bool {
        !important || matches!(self.level.as_str(), "Error" | "Critical" | "Warning")
    }
}
pub fn demo() -> Vec<Row> {
    let samples = [
        (
            "Task scheduler",
            "102",
            "Information",
            "The scheduled inventory task completed successfully.",
        ),
        (
            "Storage monitor",
            "153",
            "Warning",
            "The storage operation completed after a retry.",
        ),
        (
            "Application host",
            "1000",
            "Error",
            "The sample application stopped responding.",
        ),
        (
            "Service manager",
            "7036",
            "Information",
            "The background maintenance task entered the running state.",
        ),
        (
            "Backup engine",
            "14",
            "Information",
            "The local backup finished successfully.",
        ),
        (
            "Network adapter",
            "27",
            "Warning",
            "The network connection was interrupted.",
        ),
    ];
    let samples = samples.map(|(p, id, l, d)| {
        (
            p,
            id,
            l,
            SharedString::from(format!("Synthetic example. {d}")),
        )
    });
    (0..500)
        .map(|i| {
            let (p, id, l, ref d) = samples[i % samples.len()];
            Row {
                time: format!(
                    "2026-12-14T{:02}:{:02}:{:02}Z",
                    18 - i / 60,
                    59 - i % 60,
                    i * 17 % 60
                ),
                provider: p.into(),
                id: id.into(),
                record: (10500 - i).to_string(),
                level: l.into(),
                detail: d.clone(),
            }
        })
        .collect()
}
pub enum Packet {
    Item(Row),
    End(String),
}
pub struct Read {
    pub rx: Receiver<Packet>,
    cancel: Arc<AtomicBool>,
}
impl Read {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release)
    }
    pub fn start(source: &'static str) -> Self {
        let (tx, rx) = sync_channel(16);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        thread::spawn(move || {
            let start = Instant::now();
            let mut bytes = 0;
            let mut count = 0;
            let mut limited = false;
            let result: Result<_> = local::read(
                source,
                false,
                "*",
                true,
                500,
                || {
                    if flag.load(Ordering::Acquire) {
                        Some("Cancelled")
                    } else if start.elapsed() > Duration::from_secs(30) {
                        Some("Time limit")
                    } else {
                        None
                    }
                },
                |_, v| {
                    let row = Row::parse(&v);
                    bytes += row.detail.len() + row.provider.len() + 512;
                    if bytes > 16 * 1024 * 1024 {
                        limited = true;
                        return Ok(false);
                    }
                    tx.send(Packet::Item(row))?;
                    count += 1;
                    Ok(true)
                },
            );
            let msg = match result {
                Err(e) => format!("Incomplete • {e}"),
                Ok(_) if limited => "Memory limit • partial".into(),
                Ok("scan limit") => "Newest 500 • limited".into(),
                Ok(reason) => format!("{count} loaded • {reason}"),
            };
            let _ = tx.send(Packet::End(msg));
        });
        Self { rx, cancel }
    }
}
impl Drop for Read {
    fn drop(&mut self) {
        self.cancel()
    }
}
#[test]
fn filters() {
    let rows = demo();
    assert_eq!(rows.len(), 500);
    assert_eq!(rows.iter().filter(|r| r.matches(true)).count(), 250);
}
#[test]
fn unknown_level() {
    let r = Row::parse(&serde_json::json!({"level":12}));
    assert_eq!(r.level, "12");
    assert_eq!(r.id, "Unavailable");
}
