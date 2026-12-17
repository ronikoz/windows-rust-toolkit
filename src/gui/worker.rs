use super::*;
use std::time::{Duration, Instant};
pub struct Query {
    pub source: String,
    pub id: String,
    pub level: String,
    pub provider: String,
    pub term: String,
    pub from: String,
    pub to: String,
    pub live: bool,
}
pub enum Update {
    Row(Value, usize),
    Info(String),
    Done(String),
    Channels(Vec<String>),
}
pub struct Task {
    pub tx: SyncSender<Update>,
    pub stop: Arc<AtomicBool>,
    pub more: Arc<AtomicBool>,
}
impl Task {
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub fn info(&self, s: String) -> Result<()> {
        self.tx.send(Update::Info(s))?;
        Ok(())
    }
    pub fn run(&self, q: Query) -> Result<String> {
        let file = q.source.to_ascii_lowercase().ends_with(".evtx");
        let kind = if file {
            "evtx"
        } else if q.live {
            "live"
        } else {
            "channel"
        };
        if q.source.is_empty() {
            return Err("Select a channel or EVTX file".into());
        }
        let mut predicates = Vec::new();
        if !q.id.is_empty() {
            predicates.push(format!("EventID={}", q.id.parse::<u16>()?))
        }
        if !q.level.is_empty() {
            predicates.push(format!("Level={}", q.level.parse::<u8>()?))
        }
        if !q.provider.is_empty() {
            if q.provider.contains(['\\', '\'', '"']) || q.provider.len() > 256 {
                return Err("Invalid provider".into());
            }
            predicates.push(format!("Provider[@Name='{}']", q.provider))
        }
        let parse = |s: &str| {
            if s.is_empty() {
                Ok(None)
            } else {
                utc(s).map(Some)
            }
        };
        let from = parse(&q.from)?;
        let to = parse(&q.to)?;
        if from.zip(to).is_some_and(|(a, b)| a >= b) {
            return Err("End must follow start".into());
        }
        // Match the CLI's coarse Windows filter, then check exact timestamps below.
        for (op, bound) in [(">=", from), ("<", to)] {
            if let Some(dt) = bound {
                let edge = if op == "<" {
                    dt.checked_add(time::Duration::seconds(1))
                        .ok_or("end overflow")?
                } else {
                    dt
                };
                predicates.push(format!(
                    "TimeCreated[@SystemTime {op} '{}']",
                    event::whole_seconds(edge)?
                ));
            }
        }
        let term = q.term.to_lowercase();
        let term = if let Some(pid) = term.strip_prefix("pid:") {
            predicates.push(format!("Execution[@ProcessID={}]", pid.parse::<u32>()?));
            String::new()
        } else {
            term
        };
        let xpath = if predicates.is_empty() {
            "*".into()
        } else {
            format!("*[System[{}]]", predicates.join(" and "))
        };

        let mut last = None;
        let mut count = 0usize;
        let mut scanned = 0usize;
        let mut missing = 0usize;
        let mut bytes = 0usize;
        let mut elapsed = Duration::ZERO;
        let mut clock = Instant::now();
        let mut limit = None;
        let mut send = |mut row: Value, xml: &str| -> Result<bool> {
            scanned += 1;
            if !q.live && elapsed + clock.elapsed() > Duration::from_secs(30) {
                limit = Some("30 second limit");
                return Ok(false);
            }
            if !q.live && scanned.is_multiple_of(250) {
                self.info(format!(
                    "Scanned {scanned}   /   matched {count}   /   messages unavailable {missing}"
                ))?
            }
            let dt = utc(row["utc"].as_str().ok_or("Missing timestamp")?)?;
            if from.is_some_and(|a| dt < a) || to.is_some_and(|b| dt >= b) {
                return Ok(true);
            }
            if !q.live && row["message"].is_null() {
                missing += 1
            }
            if !term.is_empty()
                && !xml.to_lowercase().contains(&term)
                && !row["message"]
                    .as_str()
                    .is_some_and(|m| m.to_lowercase().contains(&term))
            {
                return Ok(true);
            }
            row["local"] = event::local_timestamp(dt)?.into();
            row["source_kind"] = kind.into();
            if !xml.is_empty() {
                row["xml"] = xml.into()
            }
            let size = row.to_string().len() + 1024;
            bytes += size;
            if !q.live && bytes > 64 * 1024 * 1024 {
                limit = Some("64 MiB limit");
                return Ok(false);
            }
            self.tx.send(Update::Row(row, size))?;
            count += 1;
            if !q.live && count.is_multiple_of(500) {
                elapsed += clock.elapsed();
                self.info(format!(
                    "Page complete • {count} loaded • Next for more • Export saves loaded rows"
                ))?;
                while !self.more.swap(false, Ordering::AcqRel) && !self.stopped() {
                    std::thread::sleep(Duration::from_millis(30))
                }
                clock = Instant::now();
            }
            if !q.live && elapsed + clock.elapsed() > Duration::from_secs(30) {
                limit = Some("30 second limit");
                return Ok(false);
            }
            Ok(!self.stopped())
        };
        if q.live {
            if file || xpath != "*" || !term.is_empty() || from.is_some() || to.is_some() {
                return Err("Live needs a channel with filters cleared".into());
            }
            let mut ready = false;
            local::live::subscribe(&q.source, |row| {
                // subscribe calls tick only after EvtSubscribe succeeded.
                if !ready {
                    self.info("Future events only".into())?;
                    ready = true;
                }
                if let Some(r) = row {
                    let id = r["record_id"].as_u64().ok_or("Missing live ID")?;
                    if last.is_some_and(|x: u64| x.checked_add(1) != Some(id)) {
                        send(r, "")?;
                        return Err(format!(
                            "Record ID jump {} → {id}. Check history for gaps or log reset.",
                            last.unwrap()
                        )
                        .into());
                    }
                    last = Some(id);
                    send(r, "")?;
                }
                Ok(!self.stopped())
            })?;
            return Ok(format!("Live stopped • {count} received"));
        }
        let status = if file {
            "archive"
        } else {
            local::status(&q.source)?
        };
        self.info(format!("{} • {status} • querying", q.source))?;
        let start = Instant::now();
        let reason = local::read(
            &q.source,
            file,
            &xpath,
            true,
            50000,
            || self.stopped().then_some("cancelled"),
            |xml, row| send(row, xml),
        )?;
        let outcome = if let Some(why) = limit {
            format!("Partial • {why} • narrow the time range")
        } else if self.stopped() {
            "Partial • cancelled or finished early".into()
        } else if reason == "exhausted" {
            "Search complete".into()
        } else {
            format!("Partial • {reason} • narrow the time range")
        };
        Ok(format!("{outcome} • {count} results • scanned {scanned} • {missing} messages unavailable • {status} • {:.2}s",start.elapsed().as_secs_f32()))
    }
}
