//! GPU-only conversion on the MF decoder device. Each result is independently
//! owned so retaining one frame cannot race the next video processor blit.
use std::{cell::RefCell, mem::ManuallyDrop};
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, RECT},
        Graphics::{Direct3D11::*, Dxgi::Common::*},
        Media::MediaFoundation::IMFDXGIBuffer,
    },
};

thread_local! {
 static CACHE: RefCell<Option<Pipeline>> = const { RefCell::new(None) };
}

struct Pipeline {
    device: ID3D11Device,
    video: ID3D11VideoDevice,
    context: ID3D11VideoContext,
    formats: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    size: [u32; 4],
}

/// Call on the decoder thread while the sample is held. The output is a
/// single-slice DEFAULT render target and shader resource on the same device.
pub fn convert(surface: &IMFDXGIBuffer, w: u32, h: u32) -> Result<ID3D11Texture2D> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || (w | h) & 1 != 0 || w * h > 4096 * 2304 {
        return Err(E_INVALIDARG.into());
    }
    // SAFETY: GetResource returns one owned reference for the requested IID.
    unsafe {
        let mut raw = std::ptr::null_mut();
        surface.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
        if raw.is_null() {
            return Err(E_FAIL.into());
        }
        let input = ID3D11Texture2D::from_raw(raw);
        let slice = surface.GetSubresourceIndex()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        input.GetDesc(&mut desc);
        if desc.Format != DXGI_FORMAT_NV12
            || desc.MipLevels != 1
            || desc.SampleDesc.Count != 1
            || slice >= desc.ArraySize
            || w > desc.Width
            || h > desc.Height
        {
            return Err(E_INVALIDARG.into());
        }
        let device = input.GetDevice()?;
        let size = [desc.Width, desc.Height, w, h];
        CACHE
            .try_with(|cell| -> Result<_> {
                let mut cache = cell.try_borrow_mut().map_err(|_| E_FAIL)?;
                if cache
                    .as_ref()
                    .is_none_or(|p| p.device != device || p.size != size)
                {
                    *cache = Some(Pipeline::new(device, size)?);
                }
                cache.as_ref().ok_or(E_FAIL)?.blit(&input, slice)
            })
            .map_err(|_| E_FAIL)?
    }
}

impl Pipeline {
    unsafe fn new(device: ID3D11Device, size: [u32; 4]) -> Result<Self> {
        let [iw, ih, w, h] = size;
        let video = device.cast::<ID3D11VideoDevice>()?;
        let context = device.GetImmediateContext()?.cast::<ID3D11VideoContext>()?;
        let rate = DXGI_RATIONAL {
            Numerator: 60,
            Denominator: 1,
        };
        let formats =
            video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputWidth: iw,
                InputHeight: ih,
                InputFrameRate: rate,
                OutputWidth: w,
                OutputHeight: h,
                OutputFrameRate: rate,
                Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
            })?;
        let processor = video.CreateVideoProcessor(&formats, 0)?;
        // Crop decoder padding instead of scaling it into the visible picture.
        let rect = RECT {
            left: 0,
            top: 0,
            right: w as i32,
            bottom: h as i32,
        };
        context.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&rect));
        context.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&rect));
        context.VideoProcessorSetStreamAutoProcessingMode(&processor, 0, false);
        // Match the CPU decoder's studio-range BT.601 to full-range RGB.
        if let Ok(c) = context.cast::<ID3D11VideoContext1>() {
            c.VideoProcessorSetStreamColorSpace1(
                &processor,
                0,
                DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P601,
            );
            c.VideoProcessorSetOutputColorSpace1(
                &processor,
                DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709,
            );
        } else {
            // D3D11_VIDEO_PROCESSOR_COLOR_SPACE: YCbCr_Matrix=0, Nominal_Range bits 4..5.
            context.VideoProcessorSetStreamColorSpace(
                &processor,
                0,
                &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 1 << 4 },
            );
            context.VideoProcessorSetOutputColorSpace(
                &processor,
                &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 2 << 4 },
            );
        }
        Ok(Self {
            device,
            video,
            context,
            formats,
            processor,
            size,
        })
    }

    unsafe fn blit(&self, input: &ID3D11Texture2D, slice: u32) -> Result<ID3D11Texture2D> {
        let mut source = None;
        self.video.CreateVideoProcessorInputView(
            input,
            &self.formats,
            &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
                FourCC: 0,
                ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPIV {
                        MipSlice: 0,
                        ArraySlice: slice,
                    },
                },
            },
            Some(&mut source),
        )?;
        let mut texture = None;
        self.device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: self.size[2],
                Height: self.size[3],
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut texture),
        )?;
        let texture = texture.ok_or(E_FAIL)?;
        // Drivers can leave coded padding outside the display aperture untouched.
        let mut rtv = None;
        self.device
            .CreateRenderTargetView(&texture, None, Some(&mut rtv))?;
        self.device
            .GetImmediateContext()?
            .ClearRenderTargetView(&rtv.ok_or(E_FAIL)?, &[0.0, 0.0, 0.0, 1.0]);
        let mut target = None;
        self.video.CreateVideoProcessorOutputView(
            &texture,
            &self.formats,
            &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                ..Default::default()
            },
            Some(&mut target),
        )?;
        let target = target.ok_or(E_FAIL)?;
        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(Some(source.ok_or(E_FAIL)?)),
            ..Default::default()
        };
        let result = self.context.VideoProcessorBlt(
            &self.processor,
            &target,
            0,
            std::slice::from_ref(&stream),
        );
        // The binding models the borrowed COM pointer as ManuallyDrop. Release
        // our view on both success and failure after the driver accepts the call.
        ManuallyDrop::drop(&mut stream.pInputSurface);
        result?;
        Ok(texture)
    }
}

thread_local! {
    static STAGING: RefCell<Option<Staging>> = const { RefCell::new(None) };
}

struct Staging {
    device: ID3D11Device,
    size: (u32, u32),
    texture: ID3D11Texture2D,
}

/// Synchronous compatibility path. Copy the top-left w by h visible rectangle
/// from a resident RGBA frame, discarding any driver row padding.
pub fn readback(texture: &ID3D11Texture2D, w: u32, h: u32) -> Result<Vec<u8>> {
    if w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > 4096 * 2304 {
        return Err(E_INVALIDARG.into());
    }
    // SAFETY: validate the source box and texture type before submitting the
    // copy. The staging resource is exclusively borrowed until Unmap.
    unsafe {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        texture.GetDesc(&mut desc);
        if desc.Format != DXGI_FORMAT_R8G8B8A8_UNORM
            || desc.SampleDesc.Count != 1
            || desc.ArraySize != 1
            || desc.MipLevels != 1
            || w > desc.Width
            || h > desc.Height
        {
            return Err(E_INVALIDARG.into());
        }
        let device = texture.GetDevice()?;
        let context = device.GetImmediateContext()?;
        STAGING
            .try_with(|cell| -> Result<_> {
                let mut cache = cell.try_borrow_mut().map_err(|_| E_FAIL)?;
                if cache
                    .as_ref()
                    .is_none_or(|s| s.device != device || s.size != (w, h))
                {
                    let mut staging = None;
                    device.CreateTexture2D(
                        &D3D11_TEXTURE2D_DESC {
                            Width: w,
                            Height: h,
                            Usage: D3D11_USAGE_STAGING,
                            BindFlags: 0,
                            MiscFlags: 0,
                            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                            ..desc
                        },
                        None,
                        Some(&mut staging),
                    )?;
                    *cache = Some(Staging {
                        device,
                        size: (w, h),
                        texture: staging.ok_or(E_FAIL)?,
                    });
                }
                let target = &cache.as_ref().ok_or(E_FAIL)?.texture;
                let region = D3D11_BOX {
                    right: w,
                    bottom: h,
                    back: 1,
                    ..Default::default()
                };
                context.CopySubresourceRegion(target, 0, 0, 0, 0, texture, 0, Some(&region));
                let row = w as usize * 4;
                let mut bytes = Vec::<u8>::with_capacity(row * h as usize);
                let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(target, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
                let pitch = map.RowPitch as usize;
                if map.pData.is_null() || pitch < row {
                    context.Unmap(target, 0);
                    return Err(E_FAIL.into());
                }
                // Every output byte is initialized before set_len. Only the
                // visible bytes of each mapped row are readable pixel data.
                for y in 0..h as usize {
                    std::ptr::copy_nonoverlapping(
                        map.pData.cast::<u8>().add(y * pitch),
                        bytes.as_mut_ptr().add(y * row),
                        row,
                    );
                }
                context.Unmap(target, 0);
                bytes.set_len(row * h as usize);
                Ok(bytes)
            })
            .map_err(|_| E_FAIL)?
    }
}
