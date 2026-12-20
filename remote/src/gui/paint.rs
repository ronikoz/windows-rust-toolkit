use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;

pub struct Graphics(usize);
impl Graphics {
    pub unsafe fn start() -> Result<Self, &'static str> {
        let mut token = 0;
        let mut cfg = std::mem::zeroed::<gp::GdiplusStartupInput>();
        cfg.GdiplusVersion = 1;
        if gp::GdiplusStartup(&mut token, &cfg, null_mut()) != 0 {
            return Err("Cannot initialize drawing");
        }
        Ok(Self(token))
    }
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe { gp::GdiplusShutdown(self.0) }
    }
}
fn argb(c: u32) -> u32 {
    0xff000000 | (c & 0xff00) | ((c & 255) << 16) | (c >> 16)
}
fn area(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}
unsafe fn round(dc: HDC, r: RECT, radius: i32, color: u32) {
    if CONTRAST.get() {
        rect(dc, r, BG);
        FrameRect(dc, &r, GetSysColorBrush(COLOR_WINDOWTEXT));
        return;
    }
    let mut g = null_mut();
    let mut p = null_mut();
    let mut b = null_mut();
    if gp::GdipCreateFromHDC(dc, &mut g) != 0 {
        return;
    }
    let width = r.right - r.left;
    let height = r.bottom - r.top;
    let d = (2 * radius).min(width).min(height) as f32;
    if d > 0. && gp::GdipCreatePath(gp::FillModeWinding, &mut p) == 0 {
        gp::GdipSetSmoothingMode(g, gp::SmoothingModeAntiAlias);
        let x = r.left as f32;
        let y = r.top as f32;
        let u = r.right as f32 - d - 1.;
        let v = r.bottom as f32 - d - 1.;
        for (a, b, t) in [(x, y, 180.), (u, y, 270.), (u, v, 0.), (x, v, 90.)] {
            gp::GdipAddPathArc(p, a, b, d, d, t, 90.);
        }
        gp::GdipClosePathFigure(p);
        if gp::GdipCreateSolidFill(argb(color), &mut b) == 0 {
            gp::GdipFillPath(g, b.cast(), p);
            gp::GdipDeleteBrush(b.cast());
        }
        gp::GdipDeletePath(p);
    }
    gp::GdipDeleteGraphics(g);
}
struct Face(HFONT);
impl Face {
    unsafe fn new(h: HWND, name: &str, size: i32, weight: i32) -> Self {
        Self(CreateFontW(
            -scale(h, size),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            5,
            0,
            wide(name).as_ptr(),
        ))
    }
}
impl Drop for Face {
    fn drop(&mut self) {
        unsafe {
            if !self.0.is_null() {
                DeleteObject(self.0);
            }
        }
    }
}
struct Painter {
    gpu: bool,
    h: HWND,
    dc: HDC,
    w: i32,
    b: i32,
}
impl Painter {
    unsafe fn r(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        area(
            scale(self.h, x),
            scale(self.h, y),
            scale(self.h, w),
            scale(self.h, h),
        )
    }
    unsafe fn pill(&self, xy: [i32; 4], r: i32, c: u32) {
        let [x, y, w, h] = xy;
        round(self.dc, self.r(x, y, w, h), scale(self.h, r), c)
    }
    unsafe fn write(&self, xy: [i32; 4], s: &str, f: HFONT, c: u32, align: u32) {
        let [x, y, w, h] = xy;
        draw_text(self.dc, self.r(x, y, w, h), s, f, c, align)
    }
    unsafe fn icon(&self, xy: [i32; 4], s: &str, size: i32, c: u32) {
        let [x, y, w, h] = xy;
        if s == "\u{e8b7}" {
            let l = x + (w - size) / 2;
            let t = y + (h - size) / 2;
            self.pill([l, t + 1, size / 2, size / 3], 2, c);
            self.pill([l, t + 4, size, size - 5], 3, c);
            return;
        }
        if s == "\u{e782}" {
            for i in 0..2 {
                for j in 0..2 {
                    self.pill([x + w / 2 - 9 + i * 10, y + h / 2 - 9 + j * 10, 8, 8], 1, c);
                }
            }
            return;
        }
        let face = Face::new(self.h, "Segoe MDL2 Assets", size, 400);
        self.write(xy, s, face.0, c, DT_CENTER)
    }
    unsafe fn tree(&self, desc: &str, selected: bool, font: HFONT) {
        let w = self.w;
        let p = desc.split(" | ").collect::<Vec<_>>();
        if p.len() < 4 {
            return;
        }
        let x = 10 + p[1].parse::<i32>().unwrap_or(0).clamp(0, 8) * 12;
        if selected {
            self.pill([1, 2, w - 2, 35], 5, ACTIVE);
            self.pill([1, 8, 3, 23], 1, ACCENT);
        }
        if p.len() == 4 {
            self.icon(
                [x - 6, 0, 15, 39],
                if p[0] == "Expanded" {
                    "\u{e70d}"
                } else {
                    "\u{e76c}"
                },
                10,
                MUTED,
            );
            self.icon([x + 12, 0, 24, 39], "\u{e8b7}", 17, LILAC);
            self.write(
                [x + 43, 0, w - x - 82, 39],
                p[2].rsplit('/').next().unwrap_or(""),
                font,
                WHITE,
                0,
            );
            self.write([w - 37, 0, 24, 39], p[3], font, MUTED, DT_RIGHT);
        } else if p.len() == 6 {
            let ssh = p[0] == "SSH";
            self.icon(
                [x + 10, 0, 26, 39],
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                17,
                if ssh { MINT } else { LILAC },
            );
            self.write(
                [x + 43, 0, w - x - 79, 39],
                p[2],
                font,
                if selected { WHITE } else { 0xe3d9d2 },
                0,
            );
            if p[5] == "Production" {
                self.pill([w - 24, 16, 8, 8], 4, GOLD);
            }
        }
    }
    unsafe fn button(
        &self,
        id: i32,
        s: &str,
        font: HFONT,
        active: bool,
        down: bool,
        disabled: bool,
    ) {
        let w = self.w;
        let b = self.b;
        if matches!(id, NEW_RDP | NEW_SSH | FROM_FILE) {
            let (icon, caption, tint) = match id {
                NEW_RDP => ("\u{e7f8}", "RDP   ·   Windows PC or server", LILAC),
                NEW_SSH => (
                    "\u{e756}",
                    "SSH   ·   Terminal with host key verification",
                    MINT,
                ),
                _ => (
                    "\u{e8e5}",
                    "Review a desktop address from an existing file",
                    MUTED,
                ),
            };
            self.pill([0, 0, w, b], 11, if down { ACTIVE } else { PANEL });
            self.pill([15, 13, 44, 44], 9, FIELD);
            self.icon([15, 13, 44, 44], icon, 21, tint);
            let heading = Face::new(self.h, "Segoe UI", 17, 600);
            let small = Face::new(self.h, "Segoe UI", 14, 400);
            self.write([76, 9, w - 130, 25], s, heading.0, WHITE, 0);
            self.write([76, 35, w - 130, 23], caption, small.0, MUTED, 0);
            self.icon([w - 49, 0, 39, b], "\u{e76c}", 14, MUTED);
            return;
        }
        let is_tab = (TAB..TAB + 3).contains(&id);
        let is_close = (CLOSE..CLOSE + 3).contains(&id);
        let disconnect = id == CONNECT && matches!(s, "Disconnect" | "Cancel login");
        let primary = matches!(id, ADD | SAVE | CONNECT | 165) && !disabled && !disconnect;
        let filter = (FILTER..FILTER + 4).contains(&id);
        let bg = if down {
            ACTIVE
        } else if primary {
            ACCENT
        } else if active {
            ACTIVE
        } else if filter {
            PANEL
        } else if is_tab || is_close || id == NEXT {
            BG
        } else {
            FIELD
        };
        let fg = if disabled {
            MUTED
        } else if id == REMOVE || disconnect {
            GOLD
        } else if primary && !down {
            BG
        } else if primary || active || !filter && !is_tab && !is_close {
            WHITE
        } else {
            MUTED
        };
        self.pill([0, 0, w, b], 5, bg);
        if active && (filter || is_tab) {
            self.pill([6, b - 3, w - 12, 3], 1, ACCENT);
        }
        if is_tab {
            let ssh = s.starts_with("SSH ");
            self.icon(
                [6, 0, 26, b],
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                15,
                if ssh { MINT } else { LILAC },
            );
            self.write([36, 0, w - 40, b], s.get(4..).unwrap_or(s), font, fg, 0);
        } else if matches!(id, PROTOCOL | PROD) {
            self.icon(
                [10, 0, 28, b],
                if id == PROD {
                    "\u{e72e}"
                } else if s == "SSH" {
                    "\u{e756}"
                } else {
                    "\u{e7f8}"
                },
                16,
                if s == "Production" { GOLD } else { LILAC },
            );
            self.write(
                [46, 0, w - 90, b],
                s,
                font,
                if s == "Production" { GOLD } else { WHITE },
                0,
            );
            self.icon([w - 36, 0, 25, b], "\u{e8ab}", 14, MUTED);
        } else if is_close {
            self.icon([0, 0, w, b], "\u{e711}", 11, fg);
        } else if id == NEXT {
            self.icon([0, 0, w, b], "\u{e76c}", 13, fg);
        } else if id == MODE {
            self.icon([7, 0, 25, b], "\u{e9e9}", 15, LILAC);
            self.write([32, 0, w - 36, b], s, font, fg, DT_CENTER);
        } else if id == ADD {
            self.icon([8, 0, 27, b], "\u{e710}", 14, fg);
            self.write([30, 0, w - 40, b], s, font, fg, DT_CENTER);
        } else {
            self.write([0, 0, w, b], s, font, fg, DT_CENTER);
        }
    }
    unsafe fn brand(&self) {
        let f = Face::new(self.h, "Segoe UI", 19, 650);
        self.pill([1, 6, 35, 35], 7, ACCENT);
        self.icon([1, 6, 35, 35], "\u{e8af}", 20, BG);
        self.write([48, 0, self.w - 48, 47], "Remote Manager", f.0, WHITE, 0);
    }
    unsafe fn canvas(
        &self,
        s: &str,
        #[cfg(feature = "embedded")] session: Option<&sessions::Session>,
        #[cfg(feature = "embedded")] focused: bool,
    ) -> bool {
        let p = s.split(" | ").collect::<Vec<_>>();
        if !(6..=7).contains(&p.len()) {
            return false;
        }
        #[cfg(feature = "embedded")]
        let state = session.map(|v| {
            if !v.ready {
                "Connecting"
            } else if focused {
                "Live · Input"
            } else {
                "Live"
            }
        });
        #[cfg(not(feature = "embedded"))]
        let state: Option<&str> = None;
        let ssh = p[0] == "SSH";
        let prod = p[4] == "Production";
        let advanced = p[5] == "Advanced";
        let w = self.w;
        let b = self.b;
        let title = Face::new(self.h, "Segoe UI", if w < 540 { 21 } else { 26 }, 600);
        let small = Face::new(self.h, "Segoe UI", 14, 400);
        let tag = Face::new(self.h, "Segoe UI", 13, 600);
        self.write(
            [0, 0, w - if w < 540 { 92 } else { 250 }, 38],
            p[1],
            title.0,
            WHITE,
            0,
        );
        #[cfg(feature = "embedded")]
        let show_metrics = session.is_some_and(|s| advanced && s.frame.is_some());
        #[cfg(not(feature = "embedded"))]
        let show_metrics = false;
        if !show_metrics {
            let subtitle = format!("{}   /   {}   /   {}", p[0], p[3], p[2]);
            self.write([0, 41, w - 6, 22], &subtitle, small.0, MUTED, 0);
        }
        if w < 540 {
            self.write(
                [w - 92, 0, 92, 38],
                if prod {
                    match state {
                        Some("Connecting") => "PROD · Wait",
                        Some(_) => "PROD · Live",
                        None => "PROD",
                    }
                } else {
                    state.unwrap_or("Offline")
                },
                tag.0,
                if prod {
                    GOLD
                } else if state.is_some() {
                    MINT
                } else {
                    MUTED
                },
                DT_RIGHT,
            );
        } else {
            if prod {
                self.pill([w - 238, 6, 103, 27], 13, 0x203248);
                self.write([w - 238, 6, 103, 27], "Production", tag.0, GOLD, DT_CENTER)
            }
            self.pill([w - 126, 6, 126, 27], 13, PANEL);
            self.write(
                [w - 126, 6, 126, 27],
                state.unwrap_or("Disconnected"),
                tag.0,
                if state.is_some() { MINT } else { MUTED },
                DT_CENTER,
            );
        }
        let bottom = b - if advanced { 53 } else { 7 };
        #[cfg(not(feature = "embedded"))]
        let focused = false;
        self.pill(
            [0, 82, w, bottom - 82],
            8,
            if focused { ACCENT } else { FIELD },
        );
        self.pill([1, 83, w - 2, bottom - 84], 7, PANEL);
        let l = 2;
        let top = 84;
        let width = w - 4;
        let r = self.r(l, top, width, bottom - top - 2);
        let saved = SaveDC(self.dc);
        let radius = scale(self.h, 26);
        let region = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, radius, radius);
        SelectClipRgn(self.dc, region);
        DeleteObject(region);
        #[cfg(feature = "embedded")]
        if let Some(v) = session {
            let blitted = !self.gpu && self.live(v, focused, top, bottom);
            RestoreDC(self.dc, saved);
            if show_metrics {
                self.diagnostics(v, focused, tag.0, small.0);
            } else if advanced {
                self.write(
                    [0, b - 48, w, 41],
                    if focused {
                        "Remote input   /   Ctrl+Alt+Home to release"
                    } else {
                        "Live session   /   Select left pane for input"
                    },
                    small.0,
                    MINT,
                    0,
                );
            }
            return blitted;
        }
        // A saved profile must never resemble an authenticated desktop.
        let inset = if w < 420 { 16 } else { 30 };
        let width = w - 2 * inset;
        let y = top + 22;
        let heading = Face::new(self.h, "Segoe UI", 18, 600);
        let tint = if ssh { MINT } else { LILAC };
        self.pill([inset, y, 42, 42], 9, FIELD);
        self.icon(
            [inset, y, 42, 42],
            if ssh { "\u{e756}" } else { "\u{e7f8}" },
            21,
            tint,
        );
        self.write(
            [inset + 54, y, width - 54, 42],
            if ssh {
                "SSH terminal"
            } else {
                "Remote Desktop"
            },
            heading.0,
            WHITE,
            0,
        );
        let trust = if ssh {
            "SHA256 host key"
        } else {
            "Trusted certificate + NLA"
        };
        let outcome = p.get(6).copied();
        let rows = [
            ("Destination", p[3]),
            ("Environment", p[4]),
            outcome.map_or(("Verify", trust), |reason| ("Last session", reason)),
            ("Folder", p[2]),
        ];
        let count = if advanced { 4 } else { 3 };
        let stride = ((bottom - y - 75) / count).clamp(40, 62);
        for (i, (label, value)) in rows.into_iter().take(count as usize).enumerate() {
            let pos = y + 60 + i as i32 * stride;
            self.pill([inset, pos, width, 1], 0, FIELD);
            self.write([inset, pos + 4, width, 18], label, tag.0, MUTED, 0);
            self.write(
                [inset, pos + 21, width, 22],
                value,
                small.0,
                if (i == 1 && prod) || (i == 2 && outcome.is_some()) {
                    GOLD
                } else {
                    WHITE
                },
                0,
            );
        }
        let end = y + 60 + count * stride;
        if bottom - end >= 46 {
            self.write(
                [inset, end, width, 40],
                "No session is running.",
                small.0,
                MUTED,
                0,
            );
        }
        RestoreDC(self.dc, saved);
        if advanced {
            self.write(
                [0, b - 45, w, 40],
                if ssh {
                    "Password login   ·   Forwarding off"
                } else {
                    "Clipboard and device sharing off"
                },
                small.0,
                MUTED,
                0,
            );
        }
        false
    }
}

// WM_DRAWITEM supplies a borrowed device context. Compose into a temporary
// compatible bitmap so layout and tab switches never show a half-painted scene.
pub unsafe fn item(h: HWND, d: &DRAWITEMSTRUCT) {
    let id = d.CtlID as i32;
    let r = d.rcItem;
    let w = r.right - r.left;
    let b = r.bottom - r.top;
    if w <= 0 || b <= 0 {
        return;
    }
    #[cfg(feature = "embedded")]
    if matches!(id, CANVAS | SECOND) && GetObjectType(d.hDC) == OBJ_DC as u32 {
        let desc = text(d.hwndItem);
        let mut presented = false;
        with_app(|a| {
            let index = if id == CANVAS {
                a.selected
            } else {
                a.secondary
            };
            let Some(s) = index.and_then(|i| a.pool.active.get(&i)) else {
                return;
            };
            let Some(frame) = &s.frame else {
                return;
            };
            let focused = id == CANVAS && a.focused == index && GetFocus() == d.hwndItem;
            let dpi = GetDpiForWindow(h).max(1) as i32;
            let advanced = desc.split(" | ").nth(5) == Some("Advanced");
            let key = format!(
                "{dpi}/{focused}/{desc}/{}x{}/{:?}",
                frame.0,
                frame.1,
                advanced.then_some((
                    s.sample.udp_gfx_bytes > 0,
                    s.sample.udp,
                    s.sample.gfx,
                    s.sample.cap,
                    s.sample.delivered,
                    s.sample.network,
                    s.gpu.meter.borrow().diagnostics
                ))
            );
            let chrome = |dc| {
                let painter = Painter {
                    gpu: true,
                    h,
                    dc,
                    w: (w * 96 + dpi / 2) / dpi,
                    b: (b * 96 + dpi / 2) / dpi,
                };
                rect(dc, area(0, 0, w, b), BG);
                painter.canvas(&desc, Some(s), focused);
                let bottom = painter.b - if advanced { 53 } else { 7 };
                sessions::fit(
                    painter.r(2, 84, painter.w - 4, bottom - 86),
                    frame.0,
                    frame.1,
                )
            };
            if let Some(texture) = &s.texture {
                presented = s.gpu.present_texture(
                    d.hwndItem,
                    (w, b),
                    texture,
                    (frame.0, frame.1),
                    key,
                    chrome,
                );
            } else {
                presented = s.gpu.present(d.hwndItem, (w, b), frame, key, chrome);
            }
        });
        if presented {
            return;
        }
    }
    let dc = CreateCompatibleDC(d.hDC);
    if dc.is_null() {
        return;
    }
    let bmp = CreateCompatibleBitmap(d.hDC, w, b);
    if bmp.is_null() {
        DeleteDC(dc);
        return;
    }
    let old = SelectObject(dc, bmp);
    let dpi = GetDpiForWindow(h).max(1) as i32;
    let painter = Painter {
        gpu: false,
        h,
        dc,
        w: (w * 96 + dpi / 2) / dpi,
        b: (b * 96 + dpi / 2) / dpi,
    };
    let font = SendMessageW(d.hwndItem, WM_GETFONT, 0, 0) as HFONT;
    let down = d.itemState & ODS_SELECTED != 0;
    let active = !GetPropW(d.hwndItem, wide("Active").as_ptr()).is_null();
    let bounds = area(0, 0, w, b);
    rect(
        dc,
        bounds,
        if matches!(id, 1 | LIST | ADD | RELOAD | 120..=123) {
            PANEL
        } else {
            BG
        },
    );
    #[cfg(feature = "embedded")]
    let mut gdi_session = None;
    match id {
        1 => painter.brand(),
        CANVAS | SECOND => {
            let desc = text(d.hwndItem);
            #[cfg(feature = "embedded")]
            with_app(|a| {
                let index = if id == CANVAS {
                    a.selected
                } else {
                    a.secondary
                };
                if painter.canvas(
                    &desc,
                    index.and_then(|i| a.pool.active.get(&i)),
                    id == CANVAS && a.focused == index && GetFocus() == d.hwndItem,
                ) {
                    gdi_session = index;
                }
            });
            #[cfg(not(feature = "embedded"))]
            painter.canvas(&desc);
        }
        LIST => {
            if d.itemID != u32::MAX {
                let i = d.itemID as usize;
                let n = SendMessageW(d.hwndItem, LB_GETTEXTLEN, i, 0);
                if (1..=2048).contains(&n) {
                    let mut buf = vec![0u16; n as usize + 1];
                    if SendMessageW(d.hwndItem, LB_GETTEXT, i, buf.as_mut_ptr() as isize) == n {
                        painter.tree(&String::from_utf16_lossy(&buf[..n as usize]), down, font);
                    }
                }
            }
        }
        _ => painter.button(
            id,
            &text(d.hwndItem),
            font,
            active,
            down,
            d.itemState & ODS_DISABLED != 0,
        ),
    }
    if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
        let mut focus = bounds;
        InflateRect(&mut focus, -3, -3);
        DrawFocusRect(dc, &focus);
    }
    let copied = BitBlt(d.hDC, r.left, r.top, w, b, dc, 0, 0, SRCCOPY);
    #[cfg(not(feature = "embedded"))]
    let _ = copied;
    #[cfg(feature = "embedded")]
    if let Some(i) = gdi_session.filter(|_| copied != 0 && GetObjectType(d.hDC) == OBJ_DC as u32) {
        with_app(|a| {
            if let Some(s) = a.pool.active.get(&i) {
                s.gpu.gdi_drawn(std::time::Instant::now());
            }
        });
    }
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}
pub unsafe fn base(h: HWND) {
    let mut ps = std::mem::zeroed::<PAINTSTRUCT>();
    let dc = BeginPaint(h, &mut ps);
    let mut r = std::mem::zeroed::<RECT>();
    GetClientRect(h, &mut r);
    let sidebar = scale(h, SIDE);
    rect(dc, r, BG);
    rect(dc, area(0, 0, sidebar, r.bottom), PANEL);
    rect(dc, area(sidebar, 0, 1, r.bottom), FIELD);
    rect(dc, area(sidebar, scale(h, 62), r.right - sidebar, 1), FIELD);
    let frame = area(
        scale(h, 16),
        scale(h, 69),
        scale(h, SIDE - 32),
        scale(h, 38),
    );
    round(dc, frame, scale(h, 5), FIELD);
    let p = Painter {
        gpu: false,
        h,
        dc,
        w: 0,
        b: 0,
    };
    let key = Face::new(h, "Segoe UI", 12, 500);
    p.write([SIDE - 74, 69, 53, 38], "Ctrl+K", key.0, MUTED, DT_CENTER);
    p.icon([23, 69, 23, 38], "\u{e721}", 15, MUTED);
    EndPaint(h, &ps);
}

#[cfg(all(test, feature = "embedded"))]
pub(crate) unsafe fn live_test_pixel(session: &sessions::Session) -> u32 {
    // Memory DC only. Seed with magenta to catch a skipped or stale blit.
    let h = GetDesktopWindow();
    let screen = GetDC(h);
    let dc = CreateCompatibleDC(screen);
    let side = scale(h, 136);
    let bmp = CreateCompatibleBitmap(screen, side, side);
    ReleaseDC(h, screen);
    assert!(!dc.is_null() && !bmp.is_null());
    let old = SelectObject(dc, bmp);
    let mid = side / 2;
    SetPixel(dc, mid, mid, 0xff00ff);
    Painter {
        gpu: false,
        h,
        dc,
        w: 136,
        b: 136,
    }
    .live(session, false, 0, 136);
    let pixel = GetPixel(dc, mid, mid);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    pixel
}

#[cfg(feature = "embedded")]
impl Painter {
    unsafe fn diagnostics(&self, s: &sessions::Session, focused: bool, tag: HFONT, small: HFONT) {
        let Some((x, y, _)) = &s.frame else { return };
        let (w, b) = (self.w, self.b);
        let data = s.gpu.meter.borrow().diagnostics;
        let sample = s.sample;
        let renderer = s.gpu.label(s.texture.is_some(), self.gpu);
        let transport = match (sample.gfx, sample.udp) {
            _ if sample.udp_gfx_bytes > 0 => "GFX/UDP",
            (true, true) => "EGFX + UDP",
            (true, false) => "EGFX/TCP",
            (false, true) => "RDP + UDP",
            _ => "RDP/TCP",
        };
        let narrow = w < 520;
        let network_width = if narrow { 0 } else { 220 };
        self.write(
            [0, 36, w - network_width, 21],
            &format!("{renderer}  ·  {transport}  ·  {x}×{y}"),
            tag,
            LILAC,
            0,
        );
        if !narrow {
            let network = sample.network.map_or_else(
                || "TCP stats unavailable".to_owned(),
                |(kbps, ms)| format!("TCP {kbps} kb/s in  ·  {ms} ms RTT"),
            );
            self.write(
                [w - network_width, 36, network_width, 21],
                &network,
                tag,
                MUTED,
                DT_RIGHT,
            );
        }
        let drawn = data.drawn.map_or_else(|| "—".into(), |v| v.to_string());
        let delay = data
            .queue_ms
            .map_or_else(|| "—".into(), |v| format!("{v} ms"));
        let divider = if narrow { w * 3 / 5 } else { w / 2 };
        self.write(
            [0, 56, divider, 22],
            &format!("{drawn} FPS drawn  /  {} cap", sample.cap),
            tag,
            WHITE,
            0,
        );
        let queue = match sample.delivered {
            Some(n) if !narrow && data.drawn != Some(0) => {
                format!("{n}/s queued  ·  Last queue {delay}")
            }
            _ => format!("Queue {delay}"),
        };
        self.write([divider, 56, w - divider, 22], &queue, tag, MUTED, DT_RIGHT);

        let counts = format!("AVC {}  ·  Direct {}", data.avc, data.direct);
        let health = format!("Restarts {}  ·  Failures {}", data.restarts, data.failures);
        let health_color = if data.failures > 0 || data.restarts > 0 {
            GOLD
        } else {
            MUTED
        };
        if narrow {
            self.write([0, b - 52, w, 17], &counts, tag, WHITE, 0);
            self.write([0, b - 35, w, 17], &health, tag, health_color, 0);
        } else {
            self.write([0, b - 49, w / 2, 22], &counts, small, WHITE, 0);
            self.write(
                [w / 2, b - 49, w - w / 2, 22],
                &format!("Decoder  ·  {health}"),
                tag,
                health_color,
                DT_RIGHT,
            );
        }
        let hint = if focused {
            "Ctrl+Alt+Home to release input"
        } else {
            "Select left pane for input"
        };
        self.write(
            [
                0,
                b - if narrow { 18 } else { 26 },
                w,
                if narrow { 17 } else { 22 },
            ],
            hint,
            tag,
            MINT,
            0,
        );
    }

    unsafe fn live(&self, s: &sessions::Session, focused: bool, top: i32, bottom: i32) -> bool {
        let w = self.w;
        let r = self.r(2, top, w - 4, bottom - top - 2);
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        if let Some((x, y, pixels)) = &s.frame {
            let snapshot;
            let pixels = if let Some(texture) = &s.texture {
                snapshot = s.gpu.snapshot(texture, (*x, *y));
                let Some(frame) = snapshot.as_ref() else {
                    rect(self.dc, r, 0);
                    return false;
                };
                &frame.2
            } else {
                pixels
            };
            if pixels.len() != usize::from(*x) * usize::from(*y) * 4 {
                return false;
            }
            let r = sessions::fit(r, *x, *y);
            let width = r.right - r.left;
            let height = r.bottom - r.top;
            let mut info = std::mem::zeroed::<BITMAPINFO>();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = *x as i32;
            info.bmiHeader.biHeight = -(*y as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let lines = StretchDIBits(
                self.dc,
                r.left,
                r.top,
                width,
                height,
                0,
                0,
                *x as i32,
                *y as i32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            return lines > 0;
        } else if let Some(term) = s.terminal.as_ref().filter(|_| s.ready) {
            let scr = term.screen();
            let used = scr
                .rows(0, 80)
                .map(|line| line.chars().count())
                .max()
                .unwrap_or(0)
                .max(scr.cursor_position().1 as usize + 1);
            let columns = if used <= 48 { 48 } else { 80 };
            let cw = ((width - 12) / columns).clamp(1, scale(self.h, 10).max(1));
            let ch = ((height - 10) / 24).max(1);
            let face = Face(CreateFontW(
                -ch.min(cw * 2),
                cw,
                0,
                0,
                400,
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Consolas").as_ptr(),
            ));

            let old = SelectObject(self.dc, face.0);
            SetTextColor(self.dc, WHITE);
            SetBkMode(self.dc, TRANSPARENT as i32);
            for (i, line) in scr.rows(0, 80).enumerate() {
                let buf = wide(&line);
                TextOutW(
                    self.dc,
                    r.left + 6,
                    r.top + 5 + i as i32 * ch,
                    buf.as_ptr(),
                    (buf.len() - 1) as i32,
                );
            }
            SelectObject(self.dc, old);
            if focused {
                let (y, x) = scr.cursor_position();
                rect(
                    self.dc,
                    area(
                        r.left + 6 + x as i32 * cw,
                        r.top + 3 + (y as i32 + 1) * ch,
                        cw,
                        2,
                    ),
                    MINT,
                );
            }
        } else {
            let face = Face::new(self.h, "Segoe UI", 18, 500);
            self.write(
                [0, top, w, bottom - top],
                "Waiting for remote display…",
                face.0,
                MUTED,
                DT_CENTER,
            );
        }
        false
    }
}
