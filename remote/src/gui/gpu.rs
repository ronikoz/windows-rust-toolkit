//! UI-thread presentation and per-frame compatibility cache.
#[path = "direct.rs"]
mod direct;
use crate::frame::Region;
#[cfg(test)]
pub(crate) use direct::tests::{device, texture};
use std::cell::RefCell;
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{Common::*, *},
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        },
    },
};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::HDC};

type Bitmap = (u16, u16, Vec<u8>);

#[derive(Default)]
pub struct Renderer {
    pub meter: RefCell<crate::motion::Meter>,
    surface: RefCell<Option<Surface>>,
    #[cfg(all(debug_assertions, not(test)))]
    probe: std::cell::Cell<u32>,
    direct: RefCell<Option<direct::Presenter>>,
    fallback: RefCell<Option<(crate::avc::Texture, Bitmap)>>,
    retry: std::cell::Cell<Option<std::time::Instant>>,
    unavailable: std::cell::Cell<bool>,
    damage: std::cell::Cell<Option<Region>>,
    d2d_retry: std::cell::Cell<Option<std::time::Instant>>,
    device_lost: std::cell::Cell<bool>,
    #[cfg(test)]
    injected_removal: RefCell<Option<windows::Win32::Graphics::Direct3D11::ID3D11Device>>,
    draws: std::cell::Cell<DrawRate>,
}
struct Surface {
    hwnd: HWND,
    target: ID2D1HwndRenderTarget,
    bitmap: ID2D1Bitmap,
    chrome: Option<(String, RECT)>,
}
const FORMAT: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT {
    format: DXGI_FORMAT_B8G8R8A8_UNORM,
    alphaMode: D2D1_ALPHA_MODE_IGNORE,
};
#[derive(Default, Clone, Copy)]
struct DrawRate {
    start: Option<std::time::Instant>,
    count: u32,
    last: Option<u32>,
}
impl DrawRate {
    fn advance(&mut self, now: std::time::Instant) {
        let dt = now.duration_since(*self.start.get_or_insert(now));
        if dt.as_secs() >= 1 {
            self.last = Some((f64::from(self.count) / dt.as_secs_f64()).round() as u32);
            self.start = Some(now);
            self.count = 0;
        }
    }
    fn record(&mut self, now: std::time::Instant) {
        self.advance(now);
        self.count = self.count.saturating_add(1);
    }
}
impl Renderer {
    #[cfg(test)]
    pub fn draw_rate(&self) -> Option<u32> {
        self.draws.get().last
    }

    pub fn refresh_diagnostics(
        &mut self,
        now: std::time::Instant,
        sample: crate::quality::Sample,
    ) -> bool {
        let mut rate = self.draws.get();
        rate.advance(now);
        self.draws.set(rate);
        self.meter
            .get_mut()
            .refresh(rate.start.unwrap_or(now), rate.last, sample)
    }

    pub fn gdi_drawn(&self, now: std::time::Instant) {
        // A GPU retry of this sample is a repaint. Drop the stale D2D
        // backing bitmap so the next target always receives a full upload.
        let mut meter = self.meter.borrow_mut();
        if meter.pending() {
            if let Ok(mut surface) = self.surface.try_borrow_mut() {
                *surface = None;
                self.damage.set(None);
            }
            let mut rate = self.draws.get();
            rate.record(now);
            self.draws.set(rate);
            meter.drawn(now);
        }
    }

    pub fn changed(&mut self, r: Region) {
        // Session::poll calls this for every new immutable texture, including
        // same-size replacements and multiple updates consumed in one tick.
        *self.fallback.get_mut() = None;
        self.unavailable.set(false);
        self.damage
            .set(Some(self.damage.get().map_or(r, |old| old.union(r))));
    }
    pub fn release(&mut self) {
        *self.surface.get_mut() = None;
        *self.direct.get_mut() = None;
        *self.fallback.get_mut() = None;
        self.unavailable.set(false);
        self.retry.set(None);
        self.d2d_retry.set(None);
        self.device_lost.set(false);
        self.damage.set(None);
        self.draws.set(DrawRate::default());
        self.meter.get_mut().reset_display();
    }
    pub unsafe fn present(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        viewport: (i32, i32),
        frame: &(u16, u16, Vec<u8>),
        key: String,
        chrome: impl FnOnce(HDC) -> RECT,
    ) -> bool {
        let Ok(mut direct) = self.direct.try_borrow_mut() else {
            return false;
        };
        *direct = None;
        if self
            .d2d_retry
            .get()
            .is_some_and(|until| std::time::Instant::now() < until)
            || viewport.0 <= 0
            || viewport.1 <= 0
        {
            return false;
        }
        self.d2d_retry.set(None);
        let Ok(mut slot) = self.surface.try_borrow_mut() else {
            return false;
        };
        let updated = self.damage.get().is_some();
        let hwnd = HWND(hwnd);
        let size = D2D_SIZE_U {
            width: viewport.0 as u32,
            height: viewport.1 as u32,
        };
        let image = D2D_SIZE_U {
            width: frame.0.into(),
            height: frame.1.into(),
        };
        if frame.0 == 0 || frame.1 == 0 || frame.2.len() != frame.0 as usize * frame.1 as usize * 4
        {
            return false;
        }
        // Only a developer build can simulate a lost render target. Count
        // fresh frames, never incidental repaints or initialization attempts.
        #[cfg(all(debug_assertions, not(test)))]
        let probe = if updated
            && std::env::var("WRT_LAB_D2D_LOSS").as_deref() == Ok("1")
            && std::env::var("WRT_RDP_METRICS").as_deref() == Ok("1")
        {
            self.probe.set(self.probe.get().saturating_add(1));
            self.probe.get()
        } else {
            0
        };
        let result = (|| -> Result<()> {
            #[cfg(all(debug_assertions, not(test)))]
            if probe == 40 && slot.is_some() {
                probe_marker("injected");
                return Err(windows::Win32::Foundation::E_FAIL.into());
            }
            if slot
                .as_ref()
                .is_none_or(|s| s.hwnd != hwnd || s.bitmap.GetPixelSize() != image)
            {
                *slot = None;
                *slot = Some(Surface::new(hwnd, size, image)?);
                self.damage.set(Some(Region::full(frame.0, frame.1)));
            }
            let s = slot.as_mut().unwrap();
            if s.target.GetPixelSize() != size {
                s.target.Resize(&size)?;
                s.chrome = None;
            }
            if let Some(r) = self.damage.take() {
                // The complete image is retained locally. Upload only the union of
                // updates consumed since the last paint, with the full image pitch.
                let pitch = frame.0 as usize * 4;
                let full = Region::full(frame.0, frame.1);
                let r = if r.w == 0
                    || r.h == 0
                    || r.x.checked_add(r.w).is_none_or(|end| end > full.w)
                    || r.y.checked_add(r.h).is_none_or(|end| end > full.h)
                {
                    full
                } else {
                    r
                };
                let dst = D2D_RECT_U {
                    left: r.x as _,
                    top: r.y as _,
                    right: (r.x + r.w) as _,
                    bottom: (r.y + r.h) as _,
                };
                s.bitmap.CopyFromMemory(
                    Some(&dst),
                    frame.2[r.offset(pitch)..].as_ptr().cast(),
                    pitch as u32,
                )?;
            }
            s.target.BeginDraw();
            let draw = s.draw(key, chrome);
            let finish = s.target.EndDraw(None, None);
            draw.and(finish)
        })();
        if result.is_err() {
            *slot = None;
            self.damage.set(Some(Region::full(frame.0, frame.1)));
            self.d2d_retry.set(Some(
                std::time::Instant::now() + std::time::Duration::from_secs(2),
            ));
            return false;
        }
        #[cfg(all(debug_assertions, not(test)))]
        if probe == 41 {
            probe_marker("resumed");
        }
        if updated && self.meter.borrow().pending() {
            let mut rate = self.draws.get();
            let now = std::time::Instant::now();
            self.meter.borrow_mut().drawn(now);
            rate.record(now);
            self.draws.set(rate);
        }
        true
    }
}
impl Surface {
    unsafe fn new(hwnd: HWND, size: D2D_SIZE_U, image: D2D_SIZE_U) -> Result<Self> {
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let rt = factory.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_HARDWARE,
                pixelFormat: FORMAT,
                dpiX: 96.,
                dpiY: 96.,
                usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: size,
                presentOptions: D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS
                    | D2D1_PRESENT_OPTIONS_IMMEDIATELY,
            },
        )?;
        let bitmap = rt.CreateBitmap(
            image,
            None,
            0,
            &D2D1_BITMAP_PROPERTIES {
                pixelFormat: FORMAT,
                dpiX: 96.,
                dpiY: 96.,
            },
        )?;
        Ok(Self {
            hwnd,
            target: rt,
            bitmap,
            chrome: None,
        })
    }
    unsafe fn draw(&mut self, key: String, paint: impl FnOnce(HDC) -> RECT) -> Result<()> {
        let r = match &self.chrome {
            Some((previous, r)) if previous == &key => *r,
            _ => {
                let interop: ID2D1GdiInteropRenderTarget = self.target.cast()?;
                let dc = interop.GetDC(D2D1_DC_INITIALIZE_MODE_CLEAR)?;
                let r = paint(dc.0);
                interop.ReleaseDC(None)?;
                self.chrome = Some((key, r));
                r
            }
        };
        let dest = D2D_RECT_F {
            left: r.left as _,
            top: r.top as _,
            right: r.right as _,
            bottom: r.bottom as _,
        };
        let size = self.bitmap.GetPixelSize();
        let mode =
            if r.right - r.left == size.width as i32 && r.bottom - r.top == size.height as i32 {
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR
            } else {
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR
            };
        self.target
            .DrawBitmap(&self.bitmap, Some(&dest), 1., mode, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gdi_counts_new_frames_only_and_idle_timer_reports_zero() {
        use std::time::{Duration, Instant};
        let mut renderer = Renderer::default();
        let start = Instant::now();
        let sample = crate::quality::Sample {
            enqueued: Some(start),
            ..Default::default()
        };
        renderer.refresh_diagnostics(start, sample);
        renderer.meter.get_mut().queued(sample);
        renderer.changed(Region::full(64, 64));
        renderer.gdi_drawn(start + Duration::from_millis(7));
        assert!(
            renderer.damage.get().is_none(),
            "GPU retry would count twice"
        );
        renderer.gdi_drawn(start + Duration::from_millis(8));
        assert!(renderer.refresh_diagnostics(start + Duration::from_secs(1), sample));
        assert_eq!(renderer.meter.borrow().diagnostics.drawn, Some(1));
        assert_eq!(renderer.meter.borrow().diagnostics.queue_ms, Some(7));
        assert!(renderer.refresh_diagnostics(start + Duration::from_secs(2), sample));
        assert_eq!(renderer.meter.borrow().diagnostics.drawn, Some(0));
        assert!(!renderer.refresh_diagnostics(start + Duration::from_secs(3), sample));
    }

    #[test]
    fn draw_rate_counts_elapsed_time_and_resets() {
        let mut r = Renderer::default();
        let mut draws = DrawRate::default();
        let base = std::time::Instant::now();
        for i in 0..=60 {
            draws.record(base + std::time::Duration::from_nanos(i * 1_000_000_000 / 60));
        }
        r.draws.set(draws);
        assert_eq!(r.draw_rate(), Some(60));
        draws.record(base + std::time::Duration::from_secs(3));
        assert_eq!(draws.last, Some(1));
        r.release();
        assert_eq!(r.draw_rate(), None);
    }
    use windows_sys::Win32::{Graphics::Gdi::GetPixel, UI::WindowsAndMessaging::*};
    #[test]
    #[ignore = "requires an interactive Windows session with hardware Direct2D"]
    fn hardware_pixels_resize_and_fallback() {
        unsafe {
            let h = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                64,
                64,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!h.is_null());
            let mut renderer = Renderer::default();
            let mut frame = (64, 64, vec![0; 64 * 64 * 4]);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 64,
                bottom: 64,
            };
            let read = |renderer: &Renderer, x, y| {
                let slot = renderer.surface.borrow();
                let t = &slot.as_ref().unwrap().target;
                t.BeginDraw();
                let interop: ID2D1GdiInteropRenderTarget = t.cast().unwrap();
                let dc = interop.GetDC(D2D1_DC_INITIALIZE_MODE_COPY).unwrap();
                let c = GetPixel(dc.0, x, y);
                interop.ReleaseDC(None).unwrap();
                t.EndDraw(None, None).unwrap();
                c
            };
            assert!(renderer.present(h, (64, 64), &frame, "a".into(), |_| bounds));
            assert_eq!(read(&renderer, 5, 5), 0);
            let patch = Region {
                x: 61,
                y: 61,
                w: 3,
                h: 3,
            };
            patch.apply(&mut None, 64, 64, vec![0; 36]).unwrap_err();
            for y in 61..64 {
                for x in 61..64 {
                    frame.2[(y * 64 + x) * 4 + 2] = 255;
                }
            }
            renderer.changed(patch);
            assert!(
                renderer.present(h, (64, 64), &frame, "a".into(), |_| panic!(
                    "unexpected repaint"
                ))
            );
            assert_eq!(read(&renderer, 63, 63), 255);
            assert_eq!(read(&renderer, 60, 60), 0);
            assert!(renderer.present(h, (32, 32), &frame, "b".into(), |_| RECT {
                right: 32,
                bottom: 32,
                ..bounds
            }));
            assert_eq!(read(&renderer, 31, 31), 255);
            renderer.release();
            renderer.d2d_retry.set(Some(
                std::time::Instant::now() + std::time::Duration::from_secs(2),
            ));
            assert!(!renderer.present(h, (64, 64), &frame, "a".into(), |_| bounds));
            DestroyWindow(h);
        }
    }
    #[test]
    #[ignore = "requires an interactive Windows session with hardware Direct2D"]
    fn hardware_submission_budget() {
        unsafe {
            let h = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                1920,
                1080,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!h.is_null());
            let mut renderer = Renderer::default();

            let mut frame = (1920, 1080, vec![0; 1920 * 1080 * 4]);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            for height in [360, 1080] {
                let mut samples = Vec::new();
                for i in 0..310 {
                    let start = std::time::Instant::now();
                    frame.2[..1920 * height * 4].fill(i as u8);
                    renderer.changed(Region {
                        x: 0,
                        y: 0,
                        w: 1920,
                        h: height,
                    });
                    assert!(
                        renderer.present(h, (1920, 1080), &frame, "benchmark".into(), |_| bounds)
                    );
                    if i >= 10 {
                        samples.push(start.elapsed());
                    }
                }
                samples.sort();
                eprintln!(
                    "1920x{height} hidden submissions p50 {:?} p95 {:?} over budget {}/300",
                    samples[149],
                    samples[284],
                    samples.iter().filter(|t| t.as_nanos() > 16_666_667).count()
                );
            }
            renderer.release();
            DestroyWindow(h);
        }
    }
    #[test]
    #[ignore = "requires WRT_TEST_AVC and Direct3D video support"]
    fn native_avc_to_direct2d() {
        unsafe {
            let h = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                1920,
                1080,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!h.is_null());
            let mut renderer = Renderer::default();

            let mut frame = (1920, 1080, vec![0; 1920 * 1080 * 4]);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            };
            let mut decoder = crate::avc::Decoder::create().expect("D3D11 AVC unavailable");
            let path =
                std::env::var_os("WRT_TEST_AVC").expect("provide the 300-frame Annex B test clip");
            let bytes = std::fs::read(path).unwrap();
            let mut starts: Vec<usize> = bytes
                .windows(5)
                .enumerate()
                .filter_map(|(i, w)| (w == [0, 0, 0, 1, 9]).then_some(i))
                .collect();
            assert_eq!(starts.len(), 300);
            starts.push(bytes.len());
            let mut times = Vec::new();
            let mut first = None;
            let mut different = false;
            let epoch = std::time::Instant::now();
            for span in starts.windows(2) {
                let tick = std::time::Instant::now();
                let pic = decoder.decode(&bytes[span[0]..span[1]]).unwrap();
                assert_eq!(pic.width(), 1920);
                assert!((1080..=1088).contains(&pic.height()));
                let len = frame.2.len();
                frame.2.copy_from_slice(&pic.data()[..len]);
                for pixel in frame.2.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
                renderer.changed(Region::full(1920, 1080));
                assert!(renderer.present(h, (1920, 1080), &frame, "avc".into(), |_| bounds));
                times.push(tick.elapsed());
                if let Some(ref old) = first {
                    different |= *old != frame.2;
                } else {
                    first = Some(frame.2.clone());
                }
            }
            assert!(different);
            let elapsed = epoch.elapsed();
            times.sort();
            eprintln!("300 decoded and submitted in {elapsed:?}, {:.1}/s, p50 {:?}, p95 {:?}, over 16.67ms {}",300.0/elapsed.as_secs_f64(),times[149],times[284],times.iter().filter(|t|t.as_nanos()>16_666_667).count());
            renderer.release();
            DestroyWindow(h);
        }
    }
}

#[cfg(all(debug_assertions, not(test)))]
fn probe_marker(event: &str) {
    let name = format!("wrt-d2d-{}-{event}", std::process::id());
    let _ = std::fs::File::create_new(std::env::temp_dir().join(name));
}
