//! Local presentation diagnostics with optional CSV logging. No inputs, pixels or endpoint identifiers.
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

// Keep the chrome cache stable between measurement windows, even when
// cumulative frame counters change on every submission.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Diagnostics {
    pub drawn: Option<u32>,
    pub queue_ms: Option<u64>,
    pub avc: u64,
    pub direct: u64,
    pub restarts: u64,
    pub failures: u64,
}

#[derive(Default)]
pub struct Meter {
    pub diagnostics: Diagnostics,
    last_window: Option<Instant>,
    queue_ms: Option<u64>,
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
        self.last = Some(sample);
        if self.sink.is_some() {
            self.submitted = self.submitted.saturating_add(1);
        }
    }

    pub fn pending(&self) -> bool {
        self.last.is_some()
    }

    pub fn reset_display(&mut self) {
        self.last = None;
        self.queue_ms = None;
        self.last_window = None;
        self.diagnostics = Diagnostics::default();
    }

    pub fn refresh(&mut self, window: Instant, rate: Option<u32>, sample: Sample) -> bool {
        if self.last_window == Some(window) {
            return false;
        }
        self.last_window = Some(window);
        let next = Diagnostics {
            drawn: rate,
            queue_ms: self.queue_ms.take(),
            avc: sample.avc_frames,
            direct: sample.direct_frames,
            restarts: sample.restarts,
            failures: sample.decode_failures,
        };
        let changed = self.diagnostics != next;
        self.diagnostics = next;
        changed
    }

    pub fn drawn(&mut self, now: Instant) {
        let Some(s) = self.last.take() else {
            return;
        };
        let age = s.enqueued.map(|t| now.saturating_duration_since(t));
        self.queue_ms = age.map(|d| d.as_millis() as u64);
        if self.sink.is_none() {
            return;
        }
        let elapsed = now.duration_since(*self.start.get_or_insert(now));
        let latency = age.map_or(0, |d| d.as_micros() as u64);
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
        // Advanced-only counters must not change the motion benchmark schema.
        direct_frames: 10,
        restarts: 2,
        decode_failures: 1,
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

#[test]
fn display_uses_latest_draw_without_csv_and_expires_idle_delay() {
    let mut m = Meter::default();
    let now = Instant::now();
    let s = Sample {
        enqueued: Some(now),
        avc_frames: 120,
        direct_frames: 118,
        restarts: 2,
        decode_failures: 1,
        ..Default::default()
    };
    m.queued(s);
    m.queued(Sample {
        enqueued: Some(now + Duration::from_millis(8)),
        ..s
    });
    m.drawn(now + Duration::from_millis(11));
    m.drawn(now + Duration::from_millis(60));
    assert!(!m.pending());
    assert!(m.refresh(now, Some(42), s));
    assert_eq!(
        m.diagnostics,
        Diagnostics {
            drawn: Some(42),
            queue_ms: Some(3),
            avc: 120,
            direct: 118,
            restarts: 2,
            failures: 1
        }
    );
    assert!(!m.refresh(now, Some(42), Sample::default()));
    assert!(m.refresh(now + Duration::from_secs(1), Some(0), s));
    assert_eq!(m.diagnostics.drawn, Some(0));
    assert_eq!(m.diagnostics.queue_ms, None);
    m.reset_display();
    assert_eq!(m.diagnostics, Diagnostics::default());
}
