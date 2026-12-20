//! Immutable, device-local AVC420 composition. No retained surface history.
use crate::avc::Texture;
use ironrdp_pdu::geometry::ExclusiveRectangle as Rect;
use windows::{
    core::Result,
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::{Direct3D11::*, Dxgi::Common::*},
    },
};

const MAX_REGIONS: usize = 4096;

fn describe(texture: &Texture) -> Result<D3D11_TEXTURE2D_DESC> {
    let mut d = D3D11_TEXTURE2D_DESC::default();
    unsafe { texture.GetDesc(&mut d) };
    if d.Format != DXGI_FORMAT_R8G8B8A8_UNORM
        || d.MipLevels != 1
        || d.ArraySize != 1
        || d.SampleDesc.Count != 1
        || d.SampleDesc.Quality != 0
    {
        return Err(E_INVALIDARG.into());
    }
    Ok(d)
}

/// Supply None for a new or reset surface. Explicit regions are absolute in
/// both textures. Only the no-region fallback translates the source origin.
pub fn compose(
    previous: Option<&Texture>,
    decoded: &Texture,
    width: u32,
    height: u32,
    dest: &Rect,
    regions: &[Rect],
) -> Result<Texture> {
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || width * height > 4096 * 2304
        || regions.len() > MAX_REGIONS
        || dest.left >= dest.right
        || dest.top >= dest.bottom
        || u32::from(dest.right) > width
        || u32::from(dest.bottom) > height
    {
        return Err(E_INVALIDARG.into());
    }
    let src = describe(decoded)?;
    let dw = u32::from(dest.right - dest.left);
    let dh = u32::from(dest.bottom - dest.top);
    if src.Width < dw || src.Height < dh {
        return Err(E_INVALIDARG.into());
    }

    // Mirror paint_avc420 clipping. Validate the entire batch before issuing
    // any GPU commands. Bound overlapping copies as well as command count.
    let clip = |r: &Rect| D3D11_BOX {
        left: r.left.into(),
        top: r.top.into(),
        right: u32::from(r.right).min(width).min(src.Width),
        bottom: u32::from(r.bottom).min(height).min(src.Height),
        back: 1,
        front: 0,
    };
    let mut full = regions.is_empty() && (dw, dh) == (width, height);
    let mut budget = 4 * width * height;
    for r in regions {
        if r.left > r.right || r.top > r.bottom {
            return Err(E_INVALIDARG.into());
        }
        let b = clip(r);
        let area = b.right.saturating_sub(b.left) * b.bottom.saturating_sub(b.top);
        budget = budget.checked_sub(area).ok_or(E_INVALIDARG)?;
        full |= area == width * height;
    }
    if full && (src.Width, src.Height) == (width, height) {
        return Ok(decoded.clone());
    }

    // SAFETY: all resources have matching single-sample RGBA formats. Every
    // box is bounded above and the destination is always a fresh allocation.
    unsafe {
        let device = decoded.GetDevice()?;
        let context = device.GetImmediateContext()?;
        let base = previous.filter(|_| !full);
        if let Some(old) = base {
            let d = describe(old)?;
            if (d.Width, d.Height) != (width, height) || old.GetDevice()? != device {
                return Err(E_INVALIDARG.into());
            }
        }
        let mut output = None;
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: src.Format,
                SampleDesc: src.SampleDesc,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut output),
        )?;
        let output = output.ok_or(E_FAIL)?;
        if let Some(old) = base {
            context.CopyResource(&output, old);
        } else if !full {
            let mut view = None;
            device.CreateRenderTargetView(&output, None, Some(&mut view))?;
            context.ClearRenderTargetView(&view.ok_or(E_FAIL)?, &[0., 0., 0., 1.]);
        }
        if regions.is_empty() {
            let b = D3D11_BOX {
                right: dw,
                bottom: dh,
                back: 1,
                ..Default::default()
            };
            context.CopySubresourceRegion(
                &output,
                0,
                dest.left.into(),
                dest.top.into(),
                0,
                decoded,
                0,
                Some(&b),
            );
        } else {
            for r in regions {
                let b = clip(r);
                if b.left < b.right && b.top < b.bottom {
                    context.CopySubresourceRegion(
                        &output,
                        0,
                        b.left,
                        b.top,
                        0,
                        decoded,
                        0,
                        Some(&b),
                    );
                }
            }
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;

    fn rect(left: u16, top: u16, right: u16, bottom: u16) -> Rect {
        Rect {
            left,
            top,
            right,
            bottom,
        }
    }

    fn device() -> ID3D11Device {
        let mut device = None;
        unsafe {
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
        }
        device.unwrap()
    }

    fn image(device: &ID3D11Device, w: u32, h: u32, tag: u8) -> Texture {
        let pixels: Vec<_> = (0..w * h)
            .map(|i| [(i % w) as u8, (i / w) as u8, tag, 255])
            .collect();
        let mut image = None;
        unsafe {
            device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                        ..Default::default()
                    },
                    Some(&D3D11_SUBRESOURCE_DATA {
                        pSysMem: pixels.as_ptr().cast(),
                        SysMemPitch: w * 4,
                        SysMemSlicePitch: 0,
                    }),
                    Some(&mut image),
                )
                .unwrap();
        }
        image.unwrap()
    }

    fn check(tex: &Texture, expected: impl Fn(u8, u8) -> [u8; 4]) {
        let bytes = crate::resident::readback(tex, 64, 48).unwrap();
        for (i, pixel) in bytes.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = ((i % 64) as u8, (i / 64) as u8);
            assert_eq!(*pixel, expected(x, y), "at {x},{y}");
        }
    }

    #[test]
    #[ignore = "requires D3D11 hardware"]
    fn hardware_absolute_regions_and_reset() {
        let dev = device();
        let old = image(&dev, 64, 48, 1);
        let next = image(&dev, 64, 48, 2);
        let dest = rect(7, 9, 64, 48);
        let regions = [
            rect(7, 9, 21, 18),
            rect(55, 31, 70, 58),
            rect(70, 65, 84, 90),
        ];
        let merged = compose(Some(&old), &next, 64, 48, &dest, &regions).unwrap();
        let dirty = |x, y| ((7..21).contains(&x) && (9..18).contains(&y)) || (x >= 55 && y >= 31);
        check(&merged, |x, y| [x, y, if dirty(x, y) { 2 } else { 1 }, 255]);
        let reset = compose(None, &next, 64, 48, &dest, &regions).unwrap();
        check(&reset, |x, y| {
            if dirty(x, y) {
                [x, y, 2, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let patch = image(&dev, 9, 5, 3);
        let changed = compose(Some(&merged), &patch, 64, 48, &rect(12, 10, 21, 15), &[]).unwrap();
        check(&changed, |x, y| {
            if (12..21).contains(&x) && (10..15).contains(&y) {
                [x - 12, y - 10, 3, 255]
            } else {
                [x, y, if dirty(x, y) { 2 } else { 1 }, 255]
            }
        });
        check(&old, |x, y| [x, y, 1, 255]);
        check(&next, |x, y| [x, y, 2, 255]);
        check(&merged, |x, y| [x, y, if dirty(x, y) { 2 } else { 1 }, 255]);
    }

    #[test]
    #[ignore = "requires D3D11 hardware"]
    fn hardware_fast_path_and_limits() {
        let dev = device();
        let frame = image(&dev, 64, 48, 1);
        let full = rect(0, 0, 64, 48);
        assert_eq!(compose(None, &frame, 64, 48, &full, &[]).unwrap(), frame);
        assert_eq!(
            compose(None, &frame, 64, 48, &full, std::slice::from_ref(&full)).unwrap(),
            frame
        );
        let padded = image(&dev, 80, 64, 4);
        check(
            &compose(None, &padded, 64, 48, &full, &[]).unwrap(),
            |x, y| [x, y, 4, 255],
        );
        let small = rect(0, 0, 8, 8);
        let other = image(&device(), 64, 48, 5);
        for bad in [&other, &padded] {
            assert!(compose(Some(bad), &frame, 64, 48, &small, &[]).is_err());
        }
        assert!(compose(
            None,
            &frame,
            64,
            48,
            &full,
            &[full.clone(), rect(9, 9, 2, 2)]
        )
        .is_err());
        assert!(compose(
            None,
            &frame,
            64,
            48,
            &full,
            &vec![small.clone(); MAX_REGIONS + 1]
        )
        .is_err());
        assert!(compose(None, &frame, 64, 48, &full, &vec![full.clone(); 5]).is_err());
        assert!(compose(None, &frame, 64, 48, &rect(0, 0, 65, 48), &[]).is_err());
        assert!(compose(None, &frame, 4096, 4096, &full, &[]).is_err());
    }
}
