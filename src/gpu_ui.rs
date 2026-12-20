//! Optional GPU-resident control surfaces. Keep real HWNDs and the native paint path.
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::OnceLock,
    time::{Duration, Instant},
};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::HWND as Window,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        },
    },
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("WRT_GPU_UI").as_deref() == Some(std::ffi::OsStr::new("1"))
    })
}
#[derive(Default)]
struct State {
    factory: Option<(ID2D1Factory, IDWriteFactory)>,
    targets: HashMap<usize, Canvas>,
    retry: Option<Instant>,
}
thread_local! {static UI:RefCell<State>=RefCell::new(State::default());}
type Style = (i32, bool, bool, bool);
struct Label {
    style: Style,
    size: [i32; 2],
    text: String,
    layout: IDWriteTextLayout,
}
impl Label {
    fn matches(&self, style: Style, size: [i32; 2], text: &str) -> bool {
        self.style == style && self.size == size && self.text == text
    }
}
pub struct Canvas {
    labels: Vec<Label>,
    target: ID2D1HwndRenderTarget,
    brush: ID2D1SolidColorBrush,
    write: IDWriteFactory,
    fonts: HashMap<Style, IDWriteTextFormat>,
    failed: bool,
}
fn rgb(c: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: (c & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: ((c >> 16) & 255) as f32 / 255.,
        a: 1.,
    }
}
fn bounds([x, y, w, h]: [i32; 4]) -> D2D_RECT_F {
    D2D_RECT_F {
        left: x as f32,
        top: y as f32,
        right: x.saturating_add(w.max(0)) as f32,
        bottom: y.saturating_add(h.max(0)) as f32,
    }
}
impl Canvas {
    unsafe fn new(
        h: HWND,
        size: D2D_SIZE_U,
        factory: &ID2D1Factory,
        write: &IDWriteFactory,
    ) -> Result<Self> {
        let target = factory.CreateHwndRenderTarget(
            &D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_HARDWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            },
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: Window(h),
                pixelSize: size,
                presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
            },
        )?;
        let brush = target.CreateSolidColorBrush(&rgb(0), None)?;
        Ok(Self {
            target,
            brush,
            write: write.clone(),
            fonts: HashMap::new(),
            labels: Vec::new(),
            failed: false,
        })
    }
    pub fn fill(&mut self, r: [i32; 4], c: u32) {
        unsafe {
            self.brush.SetColor(&rgb(c));
            self.target.FillRectangle(&bounds(r), &self.brush);
        }
    }
    #[allow(dead_code)]
    pub fn rounded(&mut self, r: [i32; 4], radius: i32, c: u32) {
        unsafe {
            self.brush.SetColor(&rgb(c));
            let radius = radius.max(0) as f32;
            self.target.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: bounds(r),
                    radiusX: radius,
                    radiusY: radius,
                },
                &self.brush,
            );
        }
    }
    pub fn text(&mut self, r: [i32; 4], s: &str, size: i32, bold: bool, c: u32, centered: bool) {
        self.label(r, s, (size, bold, centered, false), c)
    }
    pub fn icon(&mut self, r: [i32; 4], s: &str, size: i32, c: u32) {
        self.label(r, s, (size, false, true, true), c)
    }
    unsafe fn format(&self, (size, bold, centered, icon): Style) -> Result<IDWriteTextFormat> {
        let f = self.write.CreateTextFormat(
            if icon {
                w!("Segoe MDL2 Assets")
            } else {
                w!("Segoe UI")
            },
            None,
            if bold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            },
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size.clamp(1, 256) as f32,
            w!(""),
        )?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        if centered {
            f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        }
        if !icon {
            let sign = self.write.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &sign,
            )?;
        }
        Ok(f)
    }
    fn label(&mut self, r: [i32; 4], s: &str, k: Style, c: u32) {
        if r[2] <= 0 || r[3] <= 0 || s.is_empty() {
            return;
        }
        unsafe {
            if !self.fonts.contains_key(&k) {
                let Ok(font) = self.format(k) else {
                    self.failed = true;
                    return;
                };
                if self.fonts.len() >= 48 {
                    self.fonts.clear();
                }
                self.fonts.insert(k, font);
            }
            self.brush.SetColor(&rgb(c));
            let size = [r[2], r[3]];
            let layout = if let Some(label) = self.labels.iter().find(|l| l.matches(k, size, s)) {
                &label.layout
            } else {
                let text: Vec<u16> = s.encode_utf16().collect();
                let Ok(layout) =
                    self.write
                        .CreateTextLayout(&text, &self.fonts[&k], r[2] as f32, r[3] as f32)
                else {
                    self.failed = true;
                    return;
                };
                // Bound retained profile names and geometry during edits and resize.
                if self.labels.len() >= 24 {
                    self.labels.clear();
                }
                self.labels.push(Label {
                    style: k,
                    size,
                    text: s.into(),
                    layout,
                });
                &self.labels.last().unwrap().layout
            };
            self.target.DrawTextLayout(
                windows_numerics::Vector2 {
                    X: r[0] as f32,
                    Y: r[1] as f32,
                },
                layout,
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
    }
}
unsafe extern "system" fn lifetime(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_NCDESTROY {
        let _ = UI.try_with(|slot| {
            if let Ok(mut state) = slot.try_borrow_mut() {
                state.targets.remove(&(h as usize));
            }
        });
    }
    DefSubclassProc(h, msg, w, l)
}

impl State {
    unsafe fn present(
        &mut self,
        h: HWND,
        size: D2D_SIZE_U,
        draw: impl FnOnce(&mut Canvas),
    ) -> Result<()> {
        if self.factory.is_none() {
            self.factory = Some((
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            ));
        }
        let (d2d, dwrite) = self.factory.as_ref().unwrap();
        if let std::collections::hash_map::Entry::Vacant(slot) = self.targets.entry(h as usize) {
            if SetWindowSubclass(h, Some(lifetime), 0x5744, 0) == 0 {
                return Err(windows::core::Error::from_win32());
            }
            slot.insert(Canvas::new(h, size, d2d, dwrite)?);
        }
        let surface = self.targets.get_mut(&(h as usize)).unwrap();
        let current = surface.target.GetPixelSize();
        if current.width != size.width || current.height != size.height {
            surface.target.Resize(&size)?;
        }
        surface.target.BeginDraw();
        surface.target.Clear(Some(&rgb(0x181411)));
        draw(surface);
        surface.target.EndDraw(None, None)?;
        if surface.failed {
            return Err(windows::core::Error::empty());
        }
        Ok(())
    }
}

/// Release Direct2D while the UI thread and the graphics runtime are still active.
pub fn shutdown() {
    UI.with(|slot| {
        if let Ok(mut state) = slot.try_borrow_mut() {
            state.targets.clear();
            state.factory = None;
        }
    });
}
pub unsafe fn render(h: HWND, dc: HDC, draw: impl FnOnce(&mut Canvas)) -> bool {
    if !enabled()
        || h.is_null()
        || GetObjectType(dc) != OBJ_DC as u32
        || WindowFromDC(dc) != h
        || IsWindowVisible(h) == 0
    {
        return false;
    }
    let mut r: RECT = std::mem::zeroed();
    if GetClientRect(h, &mut r) == 0
        || r.right <= 0
        || r.bottom <= 0
        || i64::from(r.right) * i64::from(r.bottom) > 16_777_216
    {
        return false;
    }
    let size = D2D_SIZE_U {
        width: r.right as u32,
        height: r.bottom as u32,
    };
    UI.with(|slot| {
        let Ok(mut state) = slot.try_borrow_mut() else {
            return false;
        };
        if state.retry.is_some_and(|until| Instant::now() < until) {
            return false;
        }
        if state.present(h, size, draw).is_err() {
            state.targets.clear();
            state.factory = None;
            state.retry = Some(Instant::now() + Duration::from_secs(2));
            return false;
        }
        let root = GetAncestor(h, GA_ROOT);
        let key = w!("WRT.GpuFrames").as_ptr();
        let count = (GetPropW(root, key) as usize).saturating_add(1);
        SetPropW(root, key, count as _);
        true
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colorref_and_clipping() {
        let c = rgb(0x0000ff);
        assert_eq!((c.r, c.g, c.b), (1., 0., 0.));
        let r = bounds([2, 3, -5, 14]);
        assert_eq!((r.left, r.right, r.bottom), (2., 2., 17.));
    }
}
