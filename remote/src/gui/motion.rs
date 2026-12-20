//! Local, opt-in motion counters. No inputs, pixels or endpoint identifiers.
use crate::quality::Sample;
use std::{
    cell::Cell,
    sync::mpsc::{sync_channel, SyncSender},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const READY: u32 = WM_APP + 27;
thread_local! {static TARGET: Cell<usize> = const {Cell::new(0)};}
pub fn set_target(hwnd: usize) {
    TARGET.set(hwnd);
}
pub fn notify() {
    let target = TARGET.get();
    if target != 0 {
        // No pointers or ownership cross threads. The single-slot channel
        // bounds outstanding updates. WM_TIMER also polls if delivery fails.
        unsafe {
            PostMessageW(target as _, READY, 0, 0);
        }
    }
}

#[derive(Default)]
pub struct Meter {
    sink: Option<SyncSender<String>>,
    start: Option<Instant>,
    submitted: u32,
    draws: u32,
    sum_us: u64,
    peak_us: u64,
    last: Option<Sample>,
}
impl Meter {
    pub fn enable(&mut self, index: usize) {
        if std::env::var_os("WRT_RDP_METRICS").as_deref() != Some(std::ffi::OsStr::new("1")) {
            return;
        }
        let (tx, rx) = sync_channel::<String>(4);
        let path =
            std::env::temp_dir().join(format!("wrt-motion-{}-{index}.csv", std::process::id()));
        if std::thread::Builder::new()
            .name("motion".into())
            .spawn(move || {
                use std::io::Write;
                let Ok(mut file) = std::fs::File::create_new(path) else {
                    return;
                };
                if writeln!(
                    file,
                    "elapsed_ms,queued,drawn,mean_us,peak_us,cap,gfx,udp,udp_gfx_bytes,avc_frames"
                )
                .is_err()
                {
                    return;
                }
                for row in rx.iter().take(1800) {
                    if writeln!(file, "{row}").is_err() {
                        break;
                    }
                }
            })
            .is_ok()
        {
            self.sink = Some(tx);
        }
    }
    pub fn queued(&mut self, sample: Sample) {
        if self.sink.is_some() {
            self.submitted += 1;
            self.last = Some(sample);
        }
    }
    pub fn drawn(&mut self, now: Instant) {
        let Some(s) = self.last.take() else {
            return;
        };
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        let latency = s
            .enqueued
            .map_or(0, |t| now.saturating_duration_since(t).as_micros() as u64);
        self.draws += 1;
        self.sum_us += latency;
        self.peak_us = self.peak_us.max(latency);
        if elapsed >= Duration::from_secs(1) {
            let row = format!(
                "{},{},{},{},{},{},{},{},{},{}",
                elapsed.as_millis(),
                self.submitted,
                self.draws,
                self.sum_us / u64::from(self.draws),
                self.peak_us,
                s.cap,
                s.gfx,
                s.udp,
                s.udp_gfx_bytes,
                s.avc_frames
            );
            if let Some(sink) = &self.sink {
                let _ = sink.try_send(row);
            }
            self.start = Some(now);
            self.submitted = 0;
            self.draws = 0;
            self.sum_us = 0;
            self.peak_us = 0;
        }
    }
}

#[test]
fn coalesces_duplicate_paints_and_measures_latest_submission() {
    let (tx, rx) = sync_channel(1);
    let mut meter = Meter {
        sink: Some(tx),
        ..Meter::default()
    };
    let now = Instant::now();
    let sample = Sample {
        enqueued: Some(now),
        ..Sample::default()
    };
    meter.queued(sample);
    meter.drawn(now);
    meter.drawn(now);
    meter.queued(sample);
    meter.queued(Sample {
        enqueued: Some(now + Duration::from_millis(998)),
        ..sample
    });
    meter.drawn(now + Duration::from_secs(1));
    assert_eq!(
        rx.try_recv().unwrap(),
        "1000,3,2,1000,2000,0,false,false,0,0"
    );
}
