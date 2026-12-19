//! Synthetic wallpaper for the offline desktop. No desktop capture or host data.
use super::*;
use std::sync::OnceLock;
const W: usize = 1440;
const H: usize = 900;
type Rgb = [f32; 3];
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn hash(x: i32) -> f32 {
    let v = (x as u32).wrapping_mul(0x9e3779b9);
    ((v ^ (v >> 16)).wrapping_mul(0x85ebca6b) >> 8) as f32 / 16777216.
}
fn noise(x: f32) -> f32 {
    let a = x.floor() as i32;
    let t = x - a as f32;
    hash(a) + (hash(a + 1) - hash(a)) * t * t * (3. - 2. * t)
}
fn ridge(x: f32, k: i32) -> f32 {
    let u = x + 7.3 * k as f32;
    let mut z = 0.;
    for (f, a) in [
        (4., 0.115),
        (11., 0.048),
        (30., 0.019),
        (63., 0.010),
        (160., 0.005),
        (420., 0.002),
    ] {
        z += (noise(u * f) - 0.5) * a;
    }
    let side = if k % 2 == 0 { x } else { 1. - x };
    0.60 + k as f32 * 0.045 + z - side.powf(2.3) * (0.24 + k as f32 * 0.035)
}
fn wallpaper() -> Vec<u32> {
    let mut pixels = vec![0; W * H];
    for i in 0..W {
        let x = i as f32 / W as f32;
        let peaks: [f32; 6] = std::array::from_fn(|j| ridge(x, j as i32));
        for j in 0..H {
            let y = j as f32 / H as f32;
            let grain = hash((j * W + i) as i32);
            let glow = ((x - 0.61).powi(2) * 2.56 + (y - 0.44).powi(2)).sqrt();
            let mut c = if y < 0.34 {
                mix([31., 36., 86.], [141., 118., 200.], y / 0.34)
            } else {
                mix([141., 118., 200.], [255., 164., 131.], (y - 0.34) / 0.24)
            };
            c = mix(c, [255., 152., 125.], (-4.3 * glow).exp() * 1.2);
            c = mix(c, [255., 215., 160.], (-11. * glow).exp());
            let cloud = noise(y * 55. + x * 1.4 + noise(x * 6.) * 0.8);
            c = mix(c, [255., 194., 175.], (cloud - 0.48) * 0.4 * y);
            if glow < 0.072 {
                c = mix(c, [255., 243., 203.], (0.072 - glow) * 920.)
            }
            if y < 0.32 && grain > 0.99978 {
                c = mix(c, [255.; 3], 0.64)
            }
            if y > 0.685 {
                let ripple = (noise(y * 530. + x * 4.) - 0.5) * 0.17;
                let flare = (1. - (x - 0.61 + ripple).abs() * 6.).max(0.);
                c = mix(
                    [113., 112., 185.],
                    [243., 156., 166.],
                    flare * 0.85 + 0.3 - (y - 0.685) * 4.,
                );
                c = mix(c, [39., 60., 126.], (y - 0.685) * 3.4);
            }
            for (k, color) in [
                [187., 122., 161.],
                [132., 95., 161.],
                [88., 78., 152.],
                [53., 60., 128.],
                [35., 44., 99.],
                [16., 27., 64.],
            ]
            .into_iter()
            .enumerate()
            {
                let shore = 0.685 + (k as f32 - 2.).max(0.) * 0.075;
                let tree = if k > 3 { noise(x * 800.) * 0.014 } else { 0. };
                let height = peaks[k] - tree;
                if y > height
                    && (y <= shore || k == 5 && (x - 0.5).abs() > 0.29 && y > height + 0.06)
                {
                    c = mix(
                        color,
                        [235., 158., 176.],
                        (y - height) * 0.6 * (1. - k as f32 / 5.),
                    );
                }
            }
            let mut px = 0;
            for v in c {
                px = (px << 8) | ((v + 3.6 * (grain - 0.5)).clamp(0., 255.) as u32);
            }
            pixels[j * W + i] = px;
        }
    }
    pixels
}
pub unsafe fn paint(dc: HDC, r: RECT) {
    static PIXELS: OnceLock<Vec<u32>> = OnceLock::new();
    let px = PIXELS.get_or_init(wallpaper);
    let mut info = std::mem::zeroed::<BITMAPINFO>();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = W as i32;
    info.bmiHeader.biHeight = -(H as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let w = r.right - r.left;
    let h = r.bottom - r.top;
    if w < 1 || h < 1 {
        return;
    }
    // Center crop so the sun stays round when the user resizes the workspace.
    let sw = (w as i64 * H as i64 / h as i64).min(W as i64) as i32;
    let sh = (h as i64 * W as i64 / w as i64).min(H as i64) as i32;
    SetStretchBltMode(dc, HALFTONE);
    StretchDIBits(
        dc,
        r.left,
        r.top,
        w,
        h,
        (W as i32 - sw) / 2,
        (H as i32 - sh) / 2,
        sw,
        sh,
        px.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}
