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
        let is_tab = (TAB..TAB + 3).contains(&id);
        let is_close = (CLOSE..CLOSE + 3).contains(&id);
        let primary = matches!(id, ADD | SAVE | CONNECT) && !disabled;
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
        } else if id == REMOVE {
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
    ) {
        let p = s.split(" | ").collect::<Vec<_>>();
        if p.len() != 6 {
            return;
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
        self.write(
            [0, 41, w - 6, 22],
            &format!("{}   /   {}   /   {}", p[0], p[3], p[2]),
            small.0,
            MUTED,
            0,
        );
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
                    state.unwrap_or("Preview")
                },
                tag.0,
                if prod { GOLD } else { MINT },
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
                state.unwrap_or("Offline preview"),
                tag.0,
                MINT,
                DT_CENTER,
            );
        }
        let bottom = b - if advanced { 53 } else { 7 };
        self.pill([0, 82, w, bottom - 82], 8, FIELD);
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
            self.live(v, focused, top, bottom);
            RestoreDC(self.dc, saved);
            if advanced {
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
            return;
        }
        if ssh {
            self.terminal(top, bottom, small.0)
        } else {
            self.desktop(top, bottom, tag.0)
        }
        RestoreDC(self.dc, saved);
        if advanced {
            self.icon([0, b - 45, 24, 40], "\u{e72e}", 16, LILAC);
            self.write(
                [30, b - 45, w - 38, 40],
                if ssh {
                    if cfg!(feature = "embedded") {
                        "SHA256 host key pin required"
                    } else {
                        "Known host required   /   Forwarding off"
                    }
                } else {
                    if cfg!(feature = "embedded") {
                        "Trusted TLS certificate and NLA required"
                    } else {
                        "Check certificate and sharing in MSTSC"
                    }
                },
                small.0,
                MUTED,
                0,
            );
        }
    }

    unsafe fn terminal(&self, top: i32, bottom: i32, small: HFONT) {
        let w = self.w;
        let mono = Face::new(self.h, "Consolas", 16, 400);
        rect(self.dc, self.r(0, top, w, bottom - top), BG);
        rect(self.dc, self.r(0, top, w, 40), PANEL);
        self.icon([14, top, 24, 40], "\u{e756}", 16, MINT);
        self.write([45, top, w - 210, 40], "SSH terminal", small, WHITE, 0);
        self.write(
            [w - 182, top, 162, 40],
            "Sample transcript",
            small,
            MUTED,
            DT_RIGHT,
        );
        let mut y = top + 63;
        let lines = [
            ("#  Preview only · sample output", MUTED),
            ("", WHITE),
            ("demo@lab  ~  $  hostnamectl --static", MINT),
            ("lab", WHITE),
            ("", WHITE),
            ("demo@lab  ~  $  uptime -p", MINT),
            ("up 3 days, 6 hours, 42 minutes", WHITE),
            ("", WHITE),
            ("demo@lab  ~  $  df -h /", MINT),
            ("Device      Size   Used   Free   Use%", LILAC),
            ("/dev/vda1    80G    24G    56G    30%", WHITE),
            ("", WHITE),
            ("demo@lab  ~  $  ▍", MINT),
        ];
        for (line, c) in lines {
            if y + 25 > bottom - 45 {
                break;
            }
            self.write([25, y, w - 50, 24], line, mono.0, c, 0);
            y += 24;
        }
        self.write(
            [25, bottom - 45, w - 44, 36],
            "Read only     /     No shell or transport attached",
            small,
            MUTED,
            0,
        );
    }
    unsafe fn desktop(&self, top: i32, bottom: i32, tag: HFONT) {
        let w = self.w;
        if CONTRAST.get() {
            rect(self.dc, self.r(0, top, w, bottom - top), BG);
        } else {
            wallpaper::paint(self.dc, self.r(0, top, w, bottom - top));
        }
        let clock = Face::new(self.h, "Segoe UI Light", 54, 300);
        let y = top + ((bottom - top) / 7).clamp(12, 75);
        self.write([0, y, w, 67], "09:41", clock.0, WHITE, DT_CENTER);
        self.write([0, y + 67, w, 22], "Desktop preview", tag, WHITE, DT_CENTER);
        for (i, (icon, title)) in [("\u{e7f8}", "This PC"), ("\u{e8b7}", "Projects")]
            .into_iter()
            .enumerate()
        {
            let y = top + 22 + i as i32 * 79;
            self.icon([18, y, 60, 40], icon, 30, WHITE);
            self.write([6, y + 42, 84, 21], title, tag, WHITE, DT_CENTER);
        }
        let y = bottom - 47;
        rect(self.dc, self.r(0, y, w, 48), PANEL);
        for (i, (symbol, c)) in [
            ("\u{e782}", 0xffb661),
            ("\u{e721}", WHITE),
            ("\u{e8b7}", GOLD),
            ("\u{e774}", MINT),
            ("\u{e756}", LILAC),
        ]
        .into_iter()
        .enumerate()
        {
            self.icon([w / 2 - 109 + 44 * i as i32, y, 42, 45], symbol, 21, c);
        }
        self.write([w - 100, y, 80, 44], "09:41", tag, WHITE, DT_RIGHT);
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
                painter.canvas(
                    &desc,
                    index.and_then(|i| a.pool.active.get(&i)),
                    id == CANVAS && a.focused == index && GetFocus() == d.hwndItem,
                );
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
    BitBlt(d.hDC, r.left, r.top, w, b, dc, 0, 0, SRCCOPY);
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
    let p = Painter { h, dc, w: 0, b: 0 };
    let key = Face::new(h, "Segoe UI", 12, 500);
    p.write([SIDE - 74, 69, 53, 38], "Ctrl+K", key.0, MUTED, DT_CENTER);
    p.icon([23, 69, 23, 38], "\u{e721}", 15, MUTED);
    EndPaint(h, &ps);
}

#[cfg(feature = "embedded")]
impl Painter {
    unsafe fn live(&self, s: &sessions::Session, focused: bool, top: i32, bottom: i32) {
        let w = self.w;
        let r = self.r(2, top, w - 4, bottom - top - 2);
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        if let Some((x, y, pixels)) = &s.frame {
            let r = sessions::fit(r, *x, *y);
            let width = r.right - r.left;
            let height = r.bottom - r.top;
            let mut info = std::mem::zeroed::<BITMAPINFO>();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = *x as i32;
            info.bmiHeader.biHeight = -(*y as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            StretchDIBits(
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
    }
}
