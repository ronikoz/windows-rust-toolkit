//! Direct presentation uses a retained blit-model back buffer. DXGI supplies a
//! GDI DC for chrome changes only; the pane stays on the decoder GPU.
use super::{Renderer, HDC, RECT};
use std::mem::ManuallyDrop;
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, HWND, RECT as Bounds},
        Graphics::{
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
};

pub(super) struct Presenter {
    hwnd: HWND,
    viewport: (i32, i32),
    device: ID3D11Device,
    chain: IDXGISwapChain,
    buffer: ID3D11Texture2D,
    chrome: Option<(String, RECT)>,
    scaler: Option<Scaler>,
}
struct Scaler {
    size: (u32, u32),
    video: ID3D11VideoDevice,
    context: ID3D11VideoContext,
    formats: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    target: ID3D11VideoProcessorOutputView,
}

impl Renderer {
    fn check_device(&self, device: &ID3D11Device) -> Result<()> {
        #[cfg(test)]
        if self.injected_removal.borrow().as_ref() == Some(device) {
            return Err(DXGI_ERROR_DEVICE_REMOVED.into());
        }
        unsafe { device.GetDeviceRemovedReason() }
    }

    // Resources from a removed device cannot be migrated. Discard every
    // presentation path and wait for a healthy decoder texture.
    fn discard_removed(&self) {
        self.device_lost.set(true);
        self.unavailable.set(true);
        self.d2d_retry.set(None);
        if let Ok(mut slot) = self.direct.try_borrow_mut() {
            *slot = None;
        }
        if let Ok(mut slot) = self.surface.try_borrow_mut() {
            *slot = None;
        }
        if let Ok(mut cache) = self.fallback.try_borrow_mut() {
            *cache = None;
        }
    }

    // The normal UI tick invalidates a static desktop once when retry is due.
    pub fn retry_due(&self) -> bool {
        if self
            .retry
            .get()
            .is_some_and(|at| std::time::Instant::now() >= at)
        {
            self.retry.set(None);
            self.d2d_retry.set(None);
            self.unavailable.set(false);
            return true;
        }
        false
    }

    pub fn label(&self, texture: bool, gpu: bool) -> &'static str {
        match (texture, gpu) {
            (true, _) if self.unavailable.get() => "Display unavailable",
            (true, true) if self.retry.get().is_none() => "Direct GPU",
            (true, true) => "Direct2D fallback",
            (true, false) => "GDI fallback",
            (false, true) => "Direct2D",
            (false, false) => "GDI",
        }
    }

    /// Shared by compatibility D2D and GDI. Never reuse a previous frame
    /// after a failed Map or a removed device.
    pub fn snapshot(
        &self,
        texture: &ID3D11Texture2D,
        size: (u16, u16),
    ) -> Option<std::cell::Ref<'_, super::Bitmap>> {
        if self.unavailable.get() {
            return None;
        }
        let Ok(device) = (unsafe { texture.GetDevice() }) else {
            self.discard_removed();
            return None;
        };
        if self.check_device(&device).is_err() {
            self.discard_removed();
            return None;
        }
        let mut cache = self.fallback.try_borrow_mut().ok()?;
        let (w, h) = size;
        if cache
            .as_ref()
            .is_none_or(|(old, frame)| old != texture || (frame.0, frame.1) != size)
        {
            *cache = crate::resident::readback(texture, w.into(), h.into())
                .ok()
                .map(|mut pixels| {
                    for px in pixels.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                    }
                    (texture.clone(), (w, h, pixels))
                });
        }
        if cache.is_none() {
            drop(cache);
            if self.check_device(&device).is_err() {
                self.discard_removed();
            }
            self.unavailable.set(true);
            return None;
        }
        drop(cache);
        std::cell::Ref::filter_map(self.fallback.borrow(), |opt| {
            opt.as_ref().map(|(_, frame)| frame)
        })
        .ok()
    }

    pub unsafe fn present_texture(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        viewport: (i32, i32),
        texture: &ID3D11Texture2D,
        size: (u16, u16),
        key: String,
        chrome: impl Fn(HDC) -> RECT,
    ) -> bool {
        // A replacement device should bypass the old swap chain's cooldown.
        if self.device_lost.get() || self.retry.get().is_none() || self.retry_due() {
            if self.present_direct(hwnd, viewport, texture, key.clone(), &chrome) {
                if let Ok(mut cache) = self.fallback.try_borrow_mut() {
                    *cache = None;
                }
                self.unavailable.set(false);
                return true;
            }
            self.retry.set(Some(
                std::time::Instant::now() + std::time::Duration::from_secs(2),
            ));
        }
        let Some(frame) = self.snapshot(texture, size) else {
            if let Ok(mut surface) = self.surface.try_borrow_mut() {
                *surface = None;
            }
            return false;
        };
        self.present(hwnd, viewport, &frame, key, chrome)
    }

    /// Call on the window thread with a live HWND and the decoder's
    /// multithread-protected device. A false result selects compatibility painting.
    pub unsafe fn present_direct(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        viewport: (i32, i32),
        texture: &ID3D11Texture2D,
        key: String,
        chrome: impl FnOnce(HDC) -> RECT,
    ) -> bool {
        let (Ok(mut slot), Ok(mut cpu)) =
            (self.direct.try_borrow_mut(), self.surface.try_borrow_mut())
        else {
            return false;
        };
        if hwnd.is_null()
            || !(1..=16384).contains(&viewport.0)
            || !(1..=16384).contains(&viewport.1)
            || viewport.0 * viewport.1 > 4096 * 4096
        {
            *slot = None;
            return false;
        }
        let hwnd = HWND(hwnd);
        let result = (|| -> Result<()> {
            let device = texture.GetDevice()?;
            self.check_device(&device)?;
            self.device_lost.set(false);
            self.unavailable.set(false);
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if desc.Format != DXGI_FORMAT_R8G8B8A8_UNORM
                || desc.ArraySize != 1
                || desc.MipLevels != 1
                || desc.SampleDesc.Count != 1
            {
                return Err(E_INVALIDARG.into());
            }
            // D2D and DXGI must not own competing targets for this HWND.
            *cpu = None;
            if slot
                .as_ref()
                .is_none_or(|p| p.hwnd != hwnd || p.viewport != viewport || p.device != device)
            {
                *slot = None;
                *slot = Some(Presenter::new(hwnd, viewport, device)?);
            }
            slot.as_mut()
                .ok_or(E_FAIL)?
                .draw(texture, (desc.Width, desc.Height), key, chrome)
        })();
        if let Err(error) = result {
            *slot = None;
            drop(slot);
            drop(cpu);
            if matches!(
                error.code(),
                DXGI_ERROR_DEVICE_REMOVED
                    | DXGI_ERROR_DEVICE_RESET
                    | DXGI_ERROR_DEVICE_HUNG
                    | DXGI_ERROR_DRIVER_INTERNAL_ERROR
            ) || texture
                .GetDevice()
                .and_then(|d| self.check_device(&d))
                .is_err()
            {
                self.discard_removed();
            }
            return false;
        }
        self.retry.set(None);
        // Tab exposure and a chrome repaint can reuse the same texture.
        if self.damage.take().is_none() {
            return true;
        }
        let now = std::time::Instant::now();
        let mut rate = self.draws.get();
        rate.record(now);
        self.draws.set(rate);
        self.meter.borrow_mut().drawn(now);
        true
    }
}

impl Presenter {
    unsafe fn new(hwnd: HWND, viewport: (i32, i32), device: ID3D11Device) -> Result<Self> {
        let factory: IDXGIFactory = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
        let mut chain = None;
        factory
            .CreateSwapChain(
                &device,
                &DXGI_SWAP_CHAIN_DESC {
                    BufferDesc: DXGI_MODE_DESC {
                        Width: viewport.0 as _,
                        Height: viewport.1 as _,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        ..Default::default()
                    },
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 1,
                    OutputWindow: hwnd,
                    Windowed: true.into(),
                    SwapEffect: DXGI_SWAP_EFFECT_SEQUENTIAL,
                    Flags: DXGI_SWAP_CHAIN_FLAG_GDI_COMPATIBLE.0 as u32,
                },
                &mut chain,
            )
            .ok()?;
        let chain = chain.ok_or(E_FAIL)?;
        factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
        let buffer = chain.GetBuffer(0)?;
        Ok(Self {
            hwnd,
            viewport,
            device,
            chain,
            buffer,
            chrome: None,
            scaler: None,
        })
    }
    unsafe fn draw(
        &mut self,
        texture: &ID3D11Texture2D,
        size: (u32, u32),
        key: String,
        paint: impl FnOnce(HDC) -> RECT,
    ) -> Result<()> {
        if self.scaler.as_ref().is_none_or(|s| s.size != size) {
            self.scaler = Some(Scaler::new(self, size)?);
        }
        let rect = match &self.chrome {
            Some((old, r)) if old == &key => *r,
            _ => {
                let surface = self.buffer.cast::<IDXGISurface1>()?;
                let dc = surface.GetDC(true)?;
                let r = paint(dc.0);
                surface.ReleaseDC(None)?;
                if r.left < 0
                    || r.top < 0
                    || r.right > self.viewport.0
                    || r.bottom > self.viewport.1
                    || r.left >= r.right
                    || r.top >= r.bottom
                {
                    return Err(E_INVALIDARG.into());
                }
                self.chrome = Some((key, r));
                r
            }
        };
        self.scaler.as_ref().ok_or(E_FAIL)?.draw(
            texture,
            Bounds {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            },
        )?;
        self.chain.Present(0, DXGI_PRESENT(0)).ok()
    }
}

impl Scaler {
    unsafe fn new(p: &Presenter, size: (u32, u32)) -> Result<Self> {
        let video = p.device.cast::<ID3D11VideoDevice>()?;
        let context = p
            .device
            .GetImmediateContext()?
            .cast::<ID3D11VideoContext>()?;
        let rate = DXGI_RATIONAL {
            Numerator: 60,
            Denominator: 1,
        };
        let formats =
            video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: rate,
                InputWidth: size.0,
                InputHeight: size.1,
                OutputFrameRate: rate,
                OutputWidth: p.viewport.0 as _,
                OutputHeight: p.viewport.1 as _,
                Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
            })?;
        let processor = video.CreateVideoProcessor(&formats, 0)?;
        context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        let mut target = None;
        video.CreateVideoProcessorOutputView(
            &p.buffer,
            &formats,
            &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                ..Default::default()
            },
            Some(&mut target),
        )?;
        Ok(Self {
            size,
            video,
            context,
            formats,
            processor,
            target: target.ok_or(E_FAIL)?,
        })
    }
    unsafe fn draw(&self, texture: &ID3D11Texture2D, rect: Bounds) -> Result<()> {
        let mut source = None;
        self.video.CreateVideoProcessorInputView(
            texture,
            &self.formats,
            &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                ..Default::default()
            },
            Some(&mut source),
        )?;
        self.context
            .VideoProcessorSetOutputTargetRect(&self.processor, true, Some(&rect));
        self.context
            .VideoProcessorSetStreamDestRect(&self.processor, 0, true, Some(&rect));
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(Some(source.ok_or(E_FAIL)?)),
            ..Default::default()
        };
        let status = self.context.VideoProcessorBlt(
            &self.processor,
            &self.target,
            0,
            std::slice::from_ref(&stream),
        );
        ManuallyDrop::drop(&mut stream.pInputSurface);
        status
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows_sys::Win32::{
        Graphics::Gdi::{GetPixel, SetPixel},
        UI::WindowsAndMessaging::*,
    };
    pub(crate) unsafe fn device() -> ID3D11Device {
        let mut device = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            Default::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
        .unwrap();
        device.unwrap()
    }
    pub(crate) unsafe fn texture(device: &ID3D11Device, color: [u8; 4]) -> ID3D11Texture2D {
        let mut tex = None;
        let mut pixels = vec![color; 128 * 128];
        pixels[..128 * 16].fill([0, 255, 255, 255]);
        device
            .CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: 128,
                    Height: 128,
                    ArraySize: 1,
                    MipLevels: 1,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: pixels.as_ptr().cast(),
                    SysMemPitch: 512,
                    SysMemSlicePitch: 0,
                }),
                Some(&mut tex),
            )
            .unwrap();
        tex.unwrap()
    }

    #[test]
    #[ignore = "requires D3D11 hardware and an interactive desktop"]
    fn hardware_injected_device_loss_recovery() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                128,
                128,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            let mut renderer = Renderer::default();
            let original = device();
            let red = texture(&original, [255, 0, 0, 255]);
            let blue = texture(&device(), [0, 0, 255, 255]);
            let full = crate::frame::Region::full(128, 128);
            let draw = |r: &Renderer, tex: &ID3D11Texture2D| {
                r.present_texture(hwnd, (128, 128), tex, (128, 128), "same".into(), |_| RECT {
                    left: 0,
                    top: 0,
                    right: 128,
                    bottom: 128,
                })
            };
            renderer.changed(full);
            assert!(draw(&renderer, &red));
            assert!(renderer.snapshot(&red, (128, 128)).is_some());
            *renderer.injected_removal.borrow_mut() = Some(original);
            assert!(!draw(&renderer, &red));
            assert!(renderer.direct.borrow().is_none());
            assert!(renderer.surface.borrow().is_none());
            assert!(renderer.fallback.borrow().is_none());
            assert!(renderer.snapshot(&red, (128, 128)).is_none());
            assert_eq!(renderer.label(true, false), "Display unavailable");
            renderer.changed(full);
            assert!(!draw(&renderer, &red));
            assert!(renderer.retry.get().is_some());
            renderer.changed(full);
            assert!(draw(&renderer, &blue));
            assert!(renderer.retry.get().is_none());
            assert_eq!(renderer.label(true, true), "Direct GPU");
            {
                let slot = renderer.direct.borrow();
                let presenter = slot.as_ref().unwrap();
                assert_eq!(presenter.device, blue.GetDevice().unwrap());
                let surface = presenter.buffer.cast::<IDXGISurface1>().unwrap();
                let dc = surface.GetDC(false).unwrap();
                let pixel = GetPixel(dc.0, 64, 64);
                surface.ReleaseDC(None).unwrap();
                assert_eq!(pixel, 0xff0000);
            }
            renderer.release();
            DestroyWindow(hwnd);
        }
    }

    #[test]
    #[ignore = "requires D3D11 and Direct2D hardware"]
    fn hardware_fallback_retry() {
        use windows::Win32::Graphics::Direct2D::{
            ID2D1GdiInteropRenderTarget, D2D1_DC_INITIALIZE_MODE_COPY,
        };
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                128,
                128,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            let device = device();
            let red = texture(&device, [255, 0, 0, 255]);
            let blue = texture(&device, [0, 0, 255, 255]);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: 128,
                bottom: 128,
            };
            let mut renderer = Renderer::default();
            let full = crate::frame::Region::full(128, 128);
            let read = |r: &Renderer| {
                let slot = r.surface.borrow();
                let target = &slot.as_ref().unwrap().target;
                target.BeginDraw();
                let interop: ID2D1GdiInteropRenderTarget = target.cast().unwrap();
                let dc = interop.GetDC(D2D1_DC_INITIALIZE_MODE_COPY).unwrap();
                let pixel = GetPixel(dc.0, 32, 64);
                interop.ReleaseDC(None).unwrap();
                target.EndDraw(None, None).unwrap();
                pixel
            };
            renderer.changed(full);
            // Deliberately reject the direct pane, then supply valid D2D chrome.
            let first = std::cell::Cell::new(true);
            assert!(renderer.present_texture(
                hwnd,
                (128, 128),
                &red,
                (128, 128),
                "a".into(),
                |_| if first.replace(false) {
                    RECT {
                        right: 129,
                        ..bounds
                    }
                } else {
                    bounds
                }
            ));
            assert_eq!(renderer.label(true, true), "Direct2D fallback");
            assert!(!renderer.retry_due());
            assert_eq!(read(&renderer), 255);
            renderer.changed(full);
            assert!(renderer.present_texture(
                hwnd,
                (128, 128),
                &blue,
                (128, 128),
                "a".into(),
                |_| panic!("unexpected chrome recreation")
            ));
            assert_eq!(read(&renderer), 0xff0000);
            // A bad readback must not reuse the preceding blue frame.
            renderer.changed(full);
            assert!(!renderer.present_texture(
                hwnd,
                (128, 128),
                &red,
                (129, 128),
                "a".into(),
                |_| bounds
            ));
            assert!(renderer.surface.borrow().is_none() && renderer.fallback.borrow().is_none());
            assert_eq!(renderer.label(true, false), "Display unavailable");
            renderer.changed(full);
            renderer.d2d_retry.set(Some(
                std::time::Instant::now() + std::time::Duration::from_secs(2),
            ));
            assert!(!renderer.present_texture(
                hwnd,
                (128, 128),
                &red,
                (128, 128),
                "a".into(),
                |_| bounds
            ));
            assert_eq!(renderer.label(true, false), "GDI fallback");
            assert_eq!(
                &renderer.snapshot(&red, (128, 128)).unwrap().2[32768..32772],
                &[0, 0, 255, 255]
            );
            renderer.retry.set(Some(std::time::Instant::now()));
            assert!(renderer.retry_due());
            assert!(renderer.present_texture(
                hwnd,
                (128, 128),
                &red,
                (128, 128),
                "a".into(),
                |_| bounds
            ));
            assert_eq!(renderer.label(true, true), "Direct GPU");
            assert!(renderer.direct.borrow().is_some() && renderer.fallback.borrow().is_none());
            renderer.release();
            DestroyWindow(hwnd);
        }
    }

    #[test]
    #[ignore = "requires a hardware D3D11 device and an interactive desktop"]
    fn hardware_direct() {
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                windows_sys::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                256,
                192,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            let device = device();
            let mut renderer = Renderer::default();
            let texture = |color| texture(&device, color);
            let red = texture([255, 0, 0, 255]);
            let blue = texture([0, 0, 255, 255]);
            let paint = |dc| {
                SetPixel(dc, 4, 4, 0x00ff00);
                RECT {
                    left: 16,
                    top: 24,
                    right: 240,
                    bottom: 180,
                }
            };
            let check = |r: &Renderer, x, y, expected| {
                let slot = r.direct.borrow();
                let surface = slot
                    .as_ref()
                    .unwrap()
                    .buffer
                    .cast::<IDXGISurface1>()
                    .unwrap();
                let dc = surface.GetDC(false).unwrap();
                let pixel = GetPixel(dc.0, x, y);
                surface.ReleaseDC(None).unwrap();
                assert_eq!(pixel, expected, "pixel {x},{y}");
            };
            renderer.changed(crate::frame::Region::full(128, 128));
            assert!(renderer.present_direct(hwnd, (256, 192), &red, "a".into(), paint));
            assert_eq!(renderer.draws.get().count, 1);
            assert!(renderer.present_direct(hwnd, (256, 192), &red, "a".into(), paint));
            assert_eq!(renderer.draws.get().count, 1);
            check(&renderer, 4, 4, 0xff00);
            check(&renderer, 220, 160, 255);
            check(&renderer, 220, 30, 0xffff00);
            assert!(
                renderer.present_direct(hwnd, (256, 192), &blue, "a".into(), |_| panic!(
                    "chrome cache miss"
                ))
            );
            check(&renderer, 4, 4, 0xff00);
            check(&renderer, 32, 72, 0xff0000);
            assert!(
                renderer.present_direct(hwnd, (192, 160), &red, "b".into(), |_| RECT {
                    left: 8,
                    top: 8,
                    right: 136,
                    bottom: 136
                })
            );
            check(&renderer, 130, 130, 255);
            let bounds = RECT {
                left: 11,
                top: 13,
                right: 177,
                bottom: 142,
            };
            assert!(
                renderer.present_direct(hwnd, (192, 160), &blue, "c".into(), |dc| {
                    SetPixel(dc, 4, 4, 0x00ff00);
                    bounds
                })
            );
            check(&renderer, 4, 4, 0xff00);
            check(&renderer, 150, 100, 0xff0000);
            assert!(renderer.present(
                hwnd,
                (192, 160),
                &(128, 128, vec![0; 128 * 128 * 4]),
                "cpu".into(),
                |_| bounds
            ));
            assert!(renderer.direct.borrow().is_none());
            assert!(renderer.present_direct(hwnd, (192, 160), &red, "d".into(), |_| bounds));
            assert!(renderer.surface.borrow().is_none());
            assert!(!renderer.present_direct(hwnd, (0, 0), &red, "".into(), paint));
            assert!(renderer.direct.borrow().is_none());
            renderer.release();
            DestroyWindow(hwnd);
        }
    }
}
