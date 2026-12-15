use serde_json::{json, Value};
mod event;
use event::{summary, utc, Result};
use std::{
    env,
    io::{self, Write},
};
mod export;
mod live;
mod local;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use time::OffsetDateTime;

fn main() -> Result<std::process::ExitCode> {
    use std::process::ExitCode;
    let mut args = env::args().skip(1);
    let mut channel = args.next().unwrap_or_else(|| "Application".into());
    if channel == "--live" {
        return live::run(args).map(|_| ExitCode::SUCCESS);
    }
    if channel == "--status" {
        let name = args.next().ok_or("missing channel")?;
        if args.next().is_some() {
            return Err("expected one channel".into());
        }
        writeln!(
            io::stdout(),
            "{}",
            json!({"channel":name,"status":local::status(&name)?})
        )?;
        return Ok(ExitCode::SUCCESS);
    }
    if channel == "--list" {
        if args.next().is_some() {
            return Err("--list takes no arguments".into());
        }
        let mut out = io::stdout().lock();
        return local::channels(|name| {
            writeln!(out, "{}", json!({"channel":name}))?;
            Ok(())
        })
        .map(|_| ExitCode::SUCCESS);
    }
    let file = channel == "--file";
    if file {
        channel = args.next().ok_or("missing file")?
    }
    let count = args.next().as_deref().unwrap_or("10").parse::<usize>()?;
    if !(1..=1000).contains(&count) {
        return Err("page size 1..1000".into());
    }
    let mut predicates = Vec::new();
    let mut destination = None;
    let mut full = false;
    let mut pages = false;
    let mut xml_detail = false;
    let (mut messages, mut local_time, mut cancel_input) = (false, false, false);
    let (mut from, mut to, mut search) = (None, None, None);
    let mut cap = 50000usize;
    let mut deadline = 30000u64;
    let mut seen = std::collections::HashSet::new();
    while let Some(key) = args.next() {
        if !seen.insert(key.clone()) {
            return Err("duplicate option".into());
        }
        match key.as_str() {
            "--export" => destination = Some(args.next().ok_or("missing output path")?),
            "--all-matches" => full = true,
            "--confirm-export" => (),
            "--record-id" => predicates.push(format!(
                "EventRecordID={}",
                args.next().ok_or("missing record ID")?.parse::<u64>()?
            )),
            "--message" => messages = true,
            "--local" => local_time = true,
            "--cancel-stdin" => cancel_input = true,
            "--from" => from = Some(utc(&args.next().ok_or("missing start")?)?),
            "--to" => to = Some(utc(&args.next().ok_or("missing end")?)?),
            "--scan-limit" => cap = args.next().ok_or("missing cap")?.parse()?,
            "--timeout-ms" => deadline = args.next().ok_or("missing timeout")?.parse()?,
            "--text" | "--page-text" => {
                if search.is_some() {
                    return Err("choose one search scope".into());
                }
                let term = args.next().ok_or("missing search term")?;
                if term.is_empty() || term.len() > 1024 {
                    return Err("invalid text length".into());
                }
                search = Some(term.to_lowercase());
            }
            "--pages" => pages = true,
            "--xml" => xml_detail = true,
            "--id" => predicates.push(format!(
                "EventID={}",
                args.next().ok_or("missing ID")?.parse::<u16>()?
            )),
            "--level" => predicates.push(format!(
                "Level={}",
                args.next().ok_or("missing level")?.parse::<u8>()?
            )),
            "--minutes" => {
                let minutes = args.next().ok_or("missing minutes")?.parse::<u32>()?;
                if minutes == 0 {
                    return Err("minutes must be positive".into());
                }
                predicates.push(format!(
                    "TimeCreated[timediff(@SystemTime) >= 0 and timediff(@SystemTime) <= {}]",
                    u64::from(minutes) * 60000
                ))
            }
            "--provider" => {
                let value = args.next().ok_or("missing provider")?;
                if value.is_empty()
                    || value.len() > 256
                    || value.contains(['\'', '"'])
                    || value.chars().any(char::is_control)
                {
                    return Err("invalid provider".into());
                }
                predicates.push(format!("Provider[@Name='{value}']"))
            }
            _ => return Err("unknown option".into()),
        }
    }
    if !(1..=50000).contains(&cap) || !(1..=30000).contains(&deadline) {
        return Err("invalid scan or time limit".into());
    }
    let scope = if seen.contains("--page-text") {
        if pages || seen.contains("--scan-limit") {
            return Err("page search uses one page".into());
        }
        "first-page"
    } else if search.is_some() {
        "scan"
    } else {
        "query"
    };
    if pages && cancel_input {
        return Err("stdin reserved for paging".into());
    }
    if (from.is_some() || to.is_some()) && seen.contains("--minutes")
        || from.zip(to).is_some_and(|(a, b)| a >= b)
    {
        return Err("invalid time range".into());
    }
    for (op, bound) in [(">=", from), ("<", to)] {
        if let Some(dt) = bound {
            // Coarse native bounds, exact comparison below preserves sub-ms precision.
            let edge = if op == "<" {
                dt.checked_add(time::Duration::seconds(1))
                    .ok_or("end overflow")?
            } else {
                dt
            };
            predicates.push(format!(
                "TimeCreated[@SystemTime {op} '{}']",
                event::whole_seconds(edge)?
            ))
        }
    }
    let filter = if predicates.is_empty() {
        "*".into()
    } else {
        format!("*[System[{}]]", predicates.join(" and "))
    };
    if destination.is_some() && pages || full && (destination.is_none() || scope == "first-page") {
        return Err("export requires a single page or --all-matches, without --pages".into());
    }
    let selection = if full {
        "all-matches"
    } else if scope == "first-page" {
        "first-page"
    } else {
        "bounded"
    };
    if let Some(name) = &destination {
        if !seen.contains("--confirm-export") {
            return Err(
                "sensitive data: review scope and add --confirm-export to save locally".into(),
            );
        }
        eprintln!("export start={} format={} selection={selection} count={count} cap={cap} messages={messages} xml={xml_detail} sensitive data: avoid synced folders",OffsetDateTime::now_utc(),name.rsplit('.').next().unwrap_or_default());
    }
    let mut output = destination
        .as_deref()
        .map(export::Export::new)
        .transpose()?;
    let mut out = io::stdout().lock();
    let mut rows = 0usize;
    let cancel = Arc::new(AtomicBool::new(false));
    if cancel_input {
        let flag = cancel.clone();
        std::thread::spawn(move || {
            use std::io::Read;
            let _ = io::stdin().read(&mut [0u8]);
            flag.store(true, Ordering::Release);
        });
    }
    let start = Instant::now();
    let stop = || {
        if cancel.load(Ordering::Acquire) {
            Some("cancelled")
        } else if start.elapsed() >= Duration::from_millis(deadline) {
            Some("deadline")
        } else {
            None
        }
    };
    let (mut scanned, mut missing) = (0usize, 0usize);
    let mut in_window = 0usize;
    let status = local::read(
        &channel,
        file,
        &filter,
        messages,
        cap,
        stop,
        |xml, mut row| {
            scanned += 1;
            if scanned.is_multiple_of(250) {
                eprintln!("scanned={scanned} matched={rows}")
            }
            if messages && row["message"].is_null() {
                missing += 1
            }
            if from.is_some() || to.is_some() || local_time {
                let dt = utc(row["utc"].as_str().ok_or("missing timestamp")?)?;
                if from.is_some_and(|a| dt < a) || to.is_some_and(|b| dt >= b) {
                    return Ok(true);
                }
                if local_time {
                    row["local"] = event::local_timestamp(dt)?.into()
                }
            }
            in_window += 1;
            if let Some(term) = &search {
                if !xml.to_lowercase().contains(term)
                    && !row["message"]
                        .as_str()
                        .is_some_and(|s| s.to_lowercase().contains(term))
                {
                    return Ok(scope != "first-page" || in_window < count);
                }
            }
            if stop().is_some() {
                return Ok(false);
            }
            if xml_detail {
                row["xml"] = xml.into()
            }
            if let Some(writer) = output.as_mut() {
                row["schema"] = 1.into();
                row["scope"] = selection.into();
                row["source_kind"] = if file { "evtx" } else { "channel" }.into();
                writer.row(&row)?;
            } else {
                writeln!(out, "{row}")?;
            }
            rows += 1;
            if full {
                return Ok(true);
            }
            if scope == "first-page" {
                return Ok(in_window < count);
            }
            if !rows.is_multiple_of(count) {
                return Ok(true);
            }
            if !pages {
                return Ok(false);
            }
            out.flush()?;
            eprintln!("{rows} rows. Enter for more, q or EOF to cancel");
            let mut answer = String::new();
            use std::io::{BufRead, Read};
            Ok(io::stdin().lock().take(16).read_line(&mut answer)? > 0 && answer.trim().is_empty())
        },
    )?;
    let status = match stop().unwrap_or(status) {
        "stopped" if pages => "cancelled",
        "stopped" => "page limit",
        s => s,
    };
    eprintln!("{rows} rows ({status}) scanned={scanned} messages={messages} unavailable={missing} scope={scope}");
    if let Some(writer) = output {
        if !matches!(status, "exhausted" | "page limit") {
            return Err("incomplete export discarded".into());
        }
        writer.finish(stop)?;
        eprintln!(
            "export published end={} rows={rows} selection={selection}",
            OffsetDateTime::now_utc()
        );
    }
    Ok(if matches!(status, "exhausted" | "page limit") {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}

#[test]
fn missing_and_zero() {
    let row = summary("<Event><System><Level>0</Level><Provider Name='A&amp;B'/></System></Event>")
        .unwrap();
    assert_eq!(row["level"], 0);
    assert_eq!(row["provider"], "A&B");
    assert!(row["record_id"].is_null());
    assert!(summary("<Event/>").is_err());
}

#[test]
fn utc_precision() {
    assert!(utc("2026-02-29T12:00:00Z").is_err());
    assert!(utc("2026-01-01T00:00:00+02:00").is_err());
    let a = utc("2026-01-01T00:00:00.0000001Z").unwrap();
    assert_eq!(a.nanosecond(), 100);
    assert_eq!(event::whole_seconds(a).unwrap(), "2026-01-01T00:00:00Z");
}

#[test]
#[ignore = "requires Israel Standard Time, compare with Windows TimeZoneInfo"]
fn israel_dst_2026() {
    for (instant, offset) in [
        ("2026-03-26T23:59:59Z", 2),
        ("2026-03-27T00:00:00Z", 3),
        ("2026-10-24T22:59:59Z", 3),
        ("2026-10-24T23:00:00Z", 2),
    ] {
        let time = utc(instant).unwrap();
        let local = OffsetDateTime::parse(
            &event::local_timestamp(time).unwrap(),
            &time::format_description::well_known::Rfc3339,
        )
        .unwrap();
        assert_eq!(local.offset().whole_seconds(), offset * 3600);
        assert_eq!(local, time);
    }
}
