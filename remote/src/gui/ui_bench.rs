//! Synthetic offscreen redraws. Includes DC readback, excludes layout and presentation.
use std::{ptr::null_mut, time::Instant};
use windows::Win32::{
    Foundation::RECT,
    Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        Gdi::HDC,
    },
};
use windows_sys::Win32::Graphics::Gdi as g;

const W: i32 = 1120;
const H: i32 = 720;
const MINT: u32 = 0x73e4bf;
const PANEL: u32 = 0x22282c;
const TOOLS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "Event Viewer",
        "Events",
        "Warnings",
        "Provider",
        "Application",
    ),
    ("Resource Viewer", "Processes", "CPU %", "Process", "Worker"),
    ("Services", "Services", "Running", "Service", "Scheduler"),
    ("Firewall", "Rules", "Enabled", "Rule", "Inbound"),
    ("Network", "Adapters", "Mbps", "Interface", "Ethernet"),
    (
        "Remote Manager",
        "Hosts",
        "Connected",
        "Session",
        "Workspace",
    ),
];

struct Dib {
    dc: g::HDC,
    bmp: g::HBITMAP,
    old: g::HGDIOBJ,
    bits: *mut u32,
}
impl Dib {
    unsafe fn new() -> Self {
        let mut info: g::BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<g::BITMAPINFOHEADER>() as _;
        info.bmiHeader.biWidth = W;
        info.bmiHeader.biHeight = -H;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let dc = g::CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let bmp = g::CreateDIBSection(dc, &info, g::DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bmp.is_null());
        let old = g::SelectObject(dc, bmp);
        assert!(!old.is_null());
        Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
        }
    }
    unsafe fn pixels(&self) -> Vec<u32> {
        assert_ne!(g::GdiFlush(), 0);
        std::slice::from_raw_parts(self.bits, (W * H) as usize)
            .iter()
            .map(|p| p & 0xffffff)
            .collect()
    }
}
impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            g::SelectObject(self.dc, self.old);
            g::DeleteObject(self.bmp);
            g::DeleteDC(self.dc);
        }
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as _,
        top: y as _,
        right: (x + w) as _,
        bottom: (y + h) as _,
    }
}
fn color(rgb: u32) -> D2D1_COLOR_F {
    let channel = |n: u32| ((rgb >> n) & 255) as f32 / 255.;
    D2D1_COLOR_F {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.,
    }
}

struct Surface {
    rt: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    atlas: ID2D1Bitmap,
    dib: Dib,
}
impl Surface {
    unsafe fn new(factory: &ID2D1Factory, kind: D2D1_RENDER_TARGET_TYPE, mask: &[u32]) -> Self {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: kind,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
            ..Default::default()
        };
        let rt = factory
            .CreateDCRenderTarget(&props)
            .unwrap_or_else(|e| panic!("required D2D target {kind:?} unavailable: {e}"));
        let dib = Dib::new();
        rt.BindDC(
            HDC(dib.dc),
            &RECT {
                left: 0,
                top: 0,
                right: W,
                bottom: H,
            },
        )
        .unwrap();
        assert!(rt.IsSupported(&props).as_bool());
        let brush = rt.CreateSolidColorBrush(&color(MINT), None).unwrap();
        let atlas = rt
            .CreateBitmap(
                D2D_SIZE_U {
                    width: W as _,
                    height: H as _,
                },
                Some(mask.as_ptr().cast()),
                (W * 4) as _,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                        ..props.pixelFormat
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )
            .unwrap();
        Self {
            rt,
            brush,
            atlas,
            dib,
        }
    }
    unsafe fn draw(&self, frame: i32, labels: &[(D2D_RECT_F, D2D_RECT_F)]) {
        let t = &self.rt;
        let fill = |x, y, w, h, c| {
            self.brush.SetColor(&color(c));
            t.FillRectangle(&rect(x, y, w, h), &self.brush);
        };
        t.BeginDraw();
        t.Clear(Some(&color(0x171b1e)));
        fill(0, 0, W, 48, PANEL);
        fill(252, 8, 112, 32, MINT);
        fill(254, 10, 108, 28, 0x25443c);
        for i in 0..3 {
            let x = 16 + i * 364;
            fill(x, 64, 356, 110, PANEL);
            for k in 0..40 {
                let h = 6 + (k * 17 + i * 13 + frame) % 53;
                fill(x + 146 + k * 5, 159 - h, 3, h, MINT);
            }
        }
        fill(16, 190, 1084, 32, PANEL);
        for i in 0..16 {
            let y = 222 + i * 30;
            if i == frame % 16 {
                fill(16, y, 1084, 30, 0x25443c);
                fill(16, y, 3, 30, MINT);
            } else if i % 2 == 0 {
                fill(16, y, 1084, 30, 0x1d2226);
            }
            fill(375, y + 12, 6, 6, MINT);
            fill(845, y + 13, 220, 4, 0x394349);
            fill(845, y + 13, 20 + (i * 19 + frame) % 200, 4, MINT);
        }
        for (src, dst) in labels {
            t.DrawBitmap(
                &self.atlas,
                Some(dst),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                Some(src),
            );
        }
        t.Flush(None, None).unwrap();
        t.EndDraw(None, None).unwrap();
        assert_ne!(g::GdiFlush(), 0);
    }
}

#[test]
#[ignore = "manual Direct2D hardware vs software benchmark"]
fn six_tool_redraw() {
    unsafe {
        let factory: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        for (title, total, metric, key, item) in TOOLS {
            // Build the same grayscale glyph mask once for both targets.
            let scratch = Dib::new();
            assert_ne!(g::PatBlt(scratch.dc, 0, 0, W, H, g::BLACKNESS), 0);
            g::SetTextColor(scratch.dc, 0xffffff);
            g::SetBkColor(scratch.dc, 0);
            g::SelectObject(scratch.dc, g::GetStockObject(g::DEFAULT_GUI_FONT));
            let mut labels = Vec::new();
            let mut label = |x, y, s: &str| {
                let n = labels.len() as i32;
                let (u, v) = (n % 5 * 220, n / 5 * 22);
                assert!(v + 22 <= H);
                let text: Vec<_> = s.encode_utf16().collect();
                assert_ne!(
                    g::TextOutW(scratch.dc, u, v, text.as_ptr(), text.len() as _),
                    0
                );
                labels.push((rect(u, v, 220, 22), rect(x, y, 220, 22)));
            };
            for (x, s) in [
                (24, title),
                (276, "Easy  F2"),
                (390, "Advanced  F3"),
                (600, "Refresh  F5"),
                (850, "Find   Ctrl+F"),
            ] {
                label(x, 16, s);
            }
            for (i, s) in [total, metric, "Selected"].iter().enumerate() {
                let x = 32 + 364 * i as i32;
                label(x, 82, s);
                label(x, 124, ["128", "36", "1"][i]);
            }
            for (x, s) in [
                (32, key),
                (396, "State"),
                (600, "Updated"),
                (845, "Activity"),
            ] {
                label(x, 198, s);
            }
            for i in 0..16 {
                let y = 229 + i * 30;
                label(32, y, &format!("{item} {:02}", i + 1));
                label(396, y, if i % 4 == 0 { "Idle" } else { "Active" });
                label(600, y, &format!("12:34:{i:02}"));
            }
            let mask: Vec<_> = scratch
                .pixels()
                .iter()
                .map(|p| (p & 255) * 0x01010101)
                .collect();
            let sw = Surface::new(&factory, D2D1_RENDER_TARGET_TYPE_SOFTWARE, &mask);
            let hw = Surface::new(&factory, D2D1_RENDER_TARGET_TYPE_HARDWARE, &mask);
            let mut samples = [Vec::new(), Vec::new()];
            for frame in 0..68 {
                for index in [frame % 2, 1 - frame % 2] {
                    let i = index as usize;
                    let surface = [&sw, &hw][i];
                    let start = Instant::now();
                    surface.draw(frame, &labels);
                    let elapsed = start.elapsed().as_secs_f64() * 1000.;
                    if frame >= 8 {
                        samples[i].push(elapsed);
                    }
                }
                if frame == 0 || frame == 67 {
                    let a = sw.dib.pixels();
                    let b = hw.dib.pixels();
                    assert_eq!(a[((222 + frame % 16 * 30) * W + 16) as usize], MINT);
                    let diff = a.iter().zip(&b).filter(|(x, y)| x != y).count();
                    println!("{title} frame {frame} RGB mismatched pixels {diff}");
                    assert_eq!(diff, 0, "{title} RGB parity");
                }
            }
            for s in &mut samples {
                s.sort_by(f64::total_cmp);
            }
            let [cpu, gpu] = samples;
            println!(
                "{title} {W}x{H} n=60 p50/p95 ms SW {:.3}/{:.3} HW {:.3}/{:.3} speedup {:.2}x",
                cpu[29],
                cpu[56],
                gpu[29],
                gpu[56],
                cpu[29] / gpu[29]
            );
        }
    }
}
