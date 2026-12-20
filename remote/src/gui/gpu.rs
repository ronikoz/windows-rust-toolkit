//! UI-thread-only Direct2D presenter. The CPU image stays authoritative for
//! device loss, unsupported adapters and the original GDI paint path.
use crate::frame::Region;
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

#[derive(Default)]
pub struct Renderer {
    surface: RefCell<Option<Surface>>,
    damage: std::cell::Cell<Option<Region>>,
    failed: std::cell::Cell<bool>,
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
impl Renderer {
    pub fn changed(&mut self, r: Region) {
        self.damage
            .set(Some(self.damage.get().map_or(r, |old| old.union(r))));
    }
    pub fn release(&mut self) {
        *self.surface.get_mut() = None;
    }
    pub unsafe fn present(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        viewport: (i32, i32),
        frame: &(u16, u16, Vec<u8>),
        key: String,
        chrome: impl FnOnce(HDC) -> RECT,
    ) -> bool {
        if self.failed.get() || viewport.0 <= 0 || viewport.1 <= 0 {
            return false;
        }
        let Ok(mut slot) = self.surface.try_borrow_mut() else {
            return false;
        };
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
        let result = (|| -> Result<()> {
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
            self.failed.set(true);
            return false;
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
            renderer.failed.set(true);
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
}
