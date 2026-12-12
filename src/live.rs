use super::*;
use std::{collections::VecDeque, io::Read, sync::atomic::AtomicU8};
#[derive(Default)]
struct Pending {
    lines: VecDeque<String>,
    bytes: usize,
    dropped: usize,
}
impl Pending {
    fn push(&mut self, line: String) {
        self.bytes += line.len();
        self.lines.push_back(line);
        while self.lines.len() > 10000 || self.bytes > 32 * 1024 * 1024 {
            self.bytes -= self.lines.pop_front().unwrap().len();
            self.dropped += 1;
        }
    }
    fn drain(&mut self, out: &mut impl Write) -> Result<()> {
        while let Some(s) = self.lines.pop_front() {
            writeln!(out, "{s}")?
        }
        self.bytes = 0;
        out.flush()?;
        Ok(())
    }
}
fn ordered(last: Option<u64>, next: Option<u64>) -> Result<u64> {
    let id = next.ok_or("missing record ID")?;
    if last.is_some_and(|p| p >= id) {
        return Err("duplicate or reset record ID".into());
    }
    Ok(id)
}
pub fn run(mut args: impl Iterator<Item = String>) -> Result<()> {
    let channel = args
        .next()
        .ok_or("usage: --live CHANNEL [seconds] [--controls]")?;
    let seconds = args.next().as_deref().unwrap_or("30").parse::<u64>()?;
    let controls = args.next();
    if !(1..=3600).contains(&seconds)
        || controls.as_deref().is_some_and(|s| s != "--controls")
        || args.next().is_some()
    {
        return Err("expected 1..3600 seconds and optional --controls".into());
    }
    let state = Arc::new(AtomicU8::new(b'r'));
    if controls.is_some() {
        let input = state.clone();
        std::thread::spawn(move || {
            for byte in io::stdin().lock().bytes() {
                match byte {
                    Ok(c @ (b'p' | b'r')) => input.store(c, Ordering::Release),
                    Ok(b'q') | Err(_) => break,
                    _ => (),
                }
            }
            input.store(b'q', Ordering::Release);
        });
    }
    let mut out = io::stdout().lock();
    let mut queue = Pending::default();
    let mut last = None;
    let mut paused = false;
    let mut received = 0usize;
    let start = Instant::now();
    let result = local::live::subscribe(&channel, |row| {
        let mode = state.load(Ordering::Acquire);
        if mode != b'q' && (mode == b'p') != paused {
            paused = !paused;
            if !paused {
                queue.drain(&mut out)?
            }
            eprintln!(
                "paused={paused} received={received} dropped={}",
                queue.dropped
            );
        }
        if let Some(row) = row {
            let id = ordered(last, row["record_id"].as_u64())?;
            if last.is_some_and(|p| id - p > 1) {
                return Err("non-contiguous record IDs, coverage uncertain".into());
            }
            last = Some(id);
            received += 1;
            if paused {
                queue.push(row.to_string());
                if queue.dropped == 1 || (queue.dropped > 0 && queue.dropped.is_multiple_of(1000)) {
                    eprintln!("paused view overflow dropped={}", queue.dropped);
                }
            } else {
                writeln!(out, "{row}")?;
                out.flush()?
            }
        }
        Ok(mode != b'q' && start.elapsed() < Duration::from_secs(seconds))
    });
    eprintln!(
        "received={received} dropped={} pending={} gap={}",
        queue.dropped,
        queue.lines.len(),
        if result.is_err() {
            "unknown; restart required"
        } else if queue.dropped > 0 || !queue.lines.is_empty() {
            "incomplete-view"
        } else {
            "none-detected"
        }
    );
    result
}
#[test]
fn overflow_and_gap() {
    let mut queue = Pending::default();
    for i in 0..10003 {
        queue.push(i.to_string())
    }
    assert_eq!(queue.dropped, 3);
    assert_eq!(queue.lines[0], "3");
    queue.drain(&mut io::sink()).unwrap();
    assert_eq!(queue.bytes, 0);
    queue.push("x".repeat(32 * 1024 * 1024 + 1));
    assert_eq!(queue.dropped, 4);
    assert!(queue.lines.is_empty());
    assert!(ordered(Some(10), Some(10)).is_err());
    assert!(ordered(Some(10), Some(1)).is_err());
}
