mod platform;
use serde_json::json;
use std::{collections::HashMap, io, time::Instant};

#[derive(Clone, Copy)]
struct Reading {
    created: u64,
    cpu: u64,
    at: Instant,
    io: Option<(Instant, u64, u64)>,
}

fn utilization(old: Reading, new: Reading, cpus: u32) -> Option<f64> {
    if cpus == 0 || old.created == 0 || old.created != new.created {
        return None;
    }
    let seconds = new.at.checked_duration_since(old.at)?.as_secs_f64();
    let ticks = new.cpu.checked_sub(old.cpu)?;
    (seconds > 0.0).then(|| ticks as f64 / (100_000.0 * seconds * cpus as f64))
}

fn io_rates(old: Reading, new: Reading) -> Option<(f64, f64, f64)> {
    if old.created == 0 || new.created != old.created {
        return None;
    }
    let (start, r, w) = old.io?;
    let (end, nr, nw) = new.io?;
    let seconds = end.checked_duration_since(start)?.as_secs_f64();
    if seconds <= 0.0 {
        return None;
    }
    Some((
        nr.checked_sub(r)? as f64 / seconds,
        nw.checked_sub(w)? as f64 / seconds,
        seconds,
    ))
}

fn parent_of(pid: u32, candidate: u32, readings: &HashMap<u32, Reading>) -> Option<u32> {
    if candidate == 0 {
        return None;
    }
    (readings.get(&candidate)?.created < readings.get(&pid)?.created).then_some(candidate)
}

pub struct Sampler {
    history: HashMap<u32, Reading>,
    index: u64,
    disk: Option<platform::Disk>,
}
impl Default for Sampler {
    fn default() -> Self {
        Self {
            history: HashMap::new(),
            index: 0,
            disk: platform::Disk::open(),
        }
    }
}
impl Sampler {
    pub fn snapshot(&mut self) -> io::Result<serde_json::Value> {
        let (read, write) = self.disk.as_mut().map(|d| d.collect()).unwrap_or_default();
        let cpus = platform::processors()?;
        let (anchor, pids) = platform::enumerate()?;
        let mut current = HashMap::new();
        let mut rows = Vec::with_capacity(pids.len());
        for &(pid, _) in &pids {
            let Some(s) = platform::read(pid, anchor) else {
                rows.push(json!({"pid":pid,"name":null,"status":"unavailable",
              "created_filetime":null,"cpu_percent":null,"working_set_bytes":null,
              "io_interval_seconds":null,"read_bytes_per_sec":null,"write_bytes_per_sec":null}));
                continue;
            };
            let old = self.history.get(&pid);
            let cpu = old.and_then(|old| utilization(*old, s.reading, cpus));
            let rates = old.and_then(|old| io_rates(*old, s.reading));
            current.insert(pid, s.reading);
            rows.push(json!({
                "pid":pid, "name":s.name,"created_filetime":s.reading.created.to_string(),
                "cpu_percent":cpu,"working_set_bytes":s.working_set,
                "io_interval_seconds":rates.map(|v|v.2),
                "read_bytes_per_sec":rates.map(|v|v.0),"write_bytes_per_sec":rates.map(|v|v.1),
                "status":if cpu.is_some(){"sampled"}else{"no_delta"}
            }));
        }
        for (row, (pid, parent)) in rows.iter_mut().zip(pids) {
            row["parent_pid"] = json!(parent_of(pid, parent, &current));
        }
        self.history = current;
        let index = self.index;
        self.index += 1;
        Ok(
            json!({"sample":index,"started_filetime":anchor.to_string(),"logical_processors":cpus,
                "disk_read_bytes_per_sec":read,"disk_write_bytes_per_sec":write,"processes":rows}),
        )
    }
}
#[cfg(test)]
use std::time::Duration;
#[test]
fn deltas_require_same_identity_and_monotonic_time() {
    let old = Reading {
        created: 1,
        io: None,
        cpu: 10,
        at: Instant::now(),
    };
    let new = Reading {
        cpu: 10_000_010,
        at: old.at + Duration::from_secs(1),
        ..old
    };
    assert_eq!(utilization(old, new, 4), Some(25.0));
    assert_eq!(utilization(old, Reading { cpu: 10, ..new }, 4), Some(0.0));
    assert!(utilization(old, new, 0).is_none());
    for bad in [
        old,
        Reading { created: 2, ..new },
        Reading { cpu: 9, ..new },
    ] {
        assert!(utilization(old, bad, 4).is_none());
    }
}

#[test]
fn reused_parent_and_io_regression() {
    let now = Instant::now();
    let a = Reading {
        created: 1,
        cpu: 1,
        at: Instant::now(),
        io: Some((now, 100, 200)),
    };
    let b = Reading {
        at: a.at + Duration::from_secs(2),
        io: Some((now + Duration::from_secs(4), 300, 600)),
        ..a
    };
    let c = Reading { created: 2, ..b };
    let rows = HashMap::from([(7, a), (8, c)]);
    assert_eq!(parent_of(8, 7, &rows), Some(7));
    for parent in [0, 7, 8, 9] {
        assert_eq!(parent_of(7, parent, &rows), None);
    }
    assert_eq!(io_rates(a, b), Some((50., 100., 4.)));
    assert!(io_rates(a, c).is_none());
    assert!(io_rates(
        a,
        Reading {
            io: Some((now + Duration::from_secs(4), 99, 300)),
            ..b
        }
    )
    .is_none());
    assert!(io_rates(a, Reading { io: None, ..b }).is_none());
}
