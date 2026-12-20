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
    /// Call on the window thread with a live HWND and the decoder's
    /// multithread-protected device. A false result requires reconnecting with Auto GPU.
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
        if result.is_err() {
            *slot = None;
            return false;
        }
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
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows_sys::Win32::{
        Graphics::Gdi::{GetPixel, SetPixel},
        UI::WindowsAndMessaging::*,
    };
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
            let device = device.unwrap();
            let mut renderer = Renderer::default();
            let texture = |color: [u8; 4]| {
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
                            BindFlags: (D3D11_BIND_SHADER_RESOURCE | D3D11_BIND_RENDER_TARGET).0
                                as u32,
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
            };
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
