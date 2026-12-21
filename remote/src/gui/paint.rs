use super::*;
#[path = "dashboard.rs"]
mod dashboard;
use windows_sys::Win32::Graphics::GdiPlus as gp;

// Win32 COLORREF values. Keep protocol cues consistent across all surfaces.
const CYAN: u32 = 0xf2d26a;
const SEAFOAM: u32 = 0xc9e47a;
const GRAPHITE: u32 = 0x251e18;
const SELECTED: u32 = 0x42392a;
const HOVER: u32 = 0x463c30;

fn protocol_color(ssh: bool) -> u32 {
    if ssh {
        SEAFOAM
    } else {
        CYAN
    }
}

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
    // Avoid supersampling entire large, solid dashboard surfaces.
    if r.right - r.left > 180 && r.bottom - r.top > 100 {
        let old = SaveDC(dc);
        if old != 0 {
            SelectObject(dc, GetStockObject(DC_BRUSH));
            SelectObject(dc, GetStockObject(NULL_PEN));
            SetDCBrushColor(dc, color);
            RoundRect(dc, r.left, r.top, r.right, r.bottom, 2 * radius, 2 * radius);
            RestoreDC(dc, old);
            return;
        }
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
        if w <= 0 || h <= 0 {
            return;
        }
        draw_text(self.dc, self.r(x, y, w, h), s, f, c, align)
    }
    unsafe fn icon(&self, xy: [i32; 4], s: &str, size: i32, c: u32) {
        let [x, y, w, h] = xy;
        if s == "\u{e8b7}" && !CONTRAST.get() {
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
        let depth = p[1].parse::<i32>().unwrap_or(0).clamp(0, 8);
        let x = 10 + depth * 12.min(((w - 162) / 8).max(4));
        if selected {
            self.pill([1, 2, w - 2, 35], 6, SELECTED);
            self.pill([2, 10, 3, 19], 1, SEAFOAM);
        }
        if depth > 0 && !CONTRAST.get() {
            rect(
                self.dc,
                self.r(x - 9, 0, 1, 39),
                if selected { SEAFOAM } else { HOVER },
            );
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
            self.icon(
                [x + 12, 0, 24, 39],
                "\u{e8b7}",
                16,
                if p[0] == "Expanded" { SEAFOAM } else { MUTED },
            );
            self.write(
                [x + 43, 0, w - x - 82, 39],
                p[2].rsplit('/').next().unwrap_or(""),
                font,
                WHITE,
                0,
            );
            if !CONTRAST.get() && p[3].len() <= 3 {
                self.pill([w - 38, 10, 32, 19], 5, GRAPHITE);
            }
            let count = Face::new(self.h, "Segoe UI", 12, 600);
            self.write([w - 40, 0, 36, 39], p[3], count.0, MUTED, DT_CENTER);
        } else if p.len() == 6 {
            let ssh = p[0] == "SSH";
            self.icon(
                [x + 10, 0, 26, 39],
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                17,
                protocol_color(ssh),
            );
            self.write(
                [
                    x + 43,
                    0,
                    w - x - if p[5] == "Production" { 85 } else { 51 },
                    39,
                ],
                p[2],
                font,
                WHITE,
                0,
            );
            if p[5] == "Production" {
                let badge = Face::new(self.h, "Segoe UI", 11, 600);
                self.write([w - 39, 0, 36, 39], "PROD", badge.0, GOLD, DT_CENTER);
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
        let hot = !disabled && super::hovered(self.h, id);
        let hover_fill = HOVER;
        let tint_fill = |base, highlight| {
            if disabled || down || CONTRAST.get() {
                base
            } else {
                super::hover::tint(self.h, id, base, highlight)
            }
        };
        if matches!(id, NEW_RDP | NEW_SSH | FROM_FILE) {
            let compact = w < 420;
            let (icon, caption, tint) = match id {
                NEW_RDP => (
                    "\u{e7f8}",
                    if compact {
                        "Use a PC name or IP address"
                    } else {
                        "Enter a Windows PC name or IP address for RDP"
                    },
                    LILAC,
                ),
                NEW_SSH => (
                    "\u{e756}",
                    if compact {
                        "Enter the SSH host address"
                    } else {
                        "Enter a host and verify its key at sign-in"
                    },
                    MINT,
                ),
                _ => (
                    "\u{e8e5}",
                    if compact {
                        "Review the saved address"
                    } else {
                        "Choose an .rdp file and review its address"
                    },
                    MUTED,
                ),
            };
            let tint = if disabled { MUTED } else { tint };
            let tile = if compact { 34 } else { 42 };
            let pad = if compact { 10 } else { 16 };
            let left = pad + tile + pad;
            let content = w - left - 36;
            let box_xy = [pad, (b - tile) / 2, tile, tile];
            self.pill([0, 0, w, b], 9, if down { ACCENT } else { FIELD });
            self.pill(
                [1, 1, w - 2, b - 2],
                8,
                if down {
                    ACTIVE
                } else {
                    tint_fill(PANEL, hover_fill)
                },
            );
            self.pill(box_xy, 8, BG);
            self.icon(box_xy, icon, if compact { 17 } else { 20 }, tint);
            let heading = Face::new(self.h, "Segoe UI", if compact { 15 } else { 17 }, 600);
            let small = Face::new(self.h, "Segoe UI", 13, 400);
            let mid = b / 2;
            self.write(
                [left, mid - 23, content, 24],
                s,
                heading.0,
                if disabled { MUTED } else { WHITE },
                0,
            );
            self.write([left, mid + 1, content, 21], caption, small.0, MUTED, 0);
            self.icon(
                [w - 34, 0, 26, b],
                "\u{e76c}",
                12,
                if down || hot { ACCENT } else { MUTED },
            );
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
        } else if filter || matches!(id, IMPORT | SIDEBAR | ONLY | 181 | 182) {
            PANEL
        } else if disabled || is_tab || is_close || id == NEXT {
            BG
        } else {
            0x342b23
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
        // Extend the adjoining corners into the bitmap clip for a single tab surface.
        if (is_tab || is_close) && !CONTRAST.get() {
            self.pill(
                [if is_close { -7 } else { 0 }, 1, w + 7, b - 2],
                7,
                if down {
                    ACTIVE
                } else {
                    let base = if active { SELECTED } else { GRAPHITE };
                    if is_tab {
                        tint_fill(base, hover_fill)
                    } else {
                        base
                    }
                },
            );
            if is_close && (down || hot) {
                self.pill(
                    [1, (b - 22) / 2, 22, 22],
                    5,
                    if down {
                        BG
                    } else {
                        tint_fill(if active { SELECTED } else { GRAPHITE }, hover_fill)
                    },
                );
            }
        } else {
            let fill = tint_fill(
                if primary && !down { SEAFOAM } else { bg },
                if primary { 0xe3f6a2 } else { hover_fill },
            );
            let edge =
                if primary || filter || disabled || matches!(id, SIDEBAR | IMPORT | ONLY | NEXT) {
                    fill
                } else if hot || active {
                    0x817351
                } else {
                    0x483b30
                };
            self.pill([0, 1, w, b - 2], 9, edge);
            if edge != fill {
                self.pill([1, 2, w - 2, b - 4], 8, fill);
            }
        }
        if active && is_tab {
            self.pill(
                [7, b - 4, w - 14, 2],
                1,
                protocol_color(s.starts_with("SSH ")),
            );
        } else if active && filter {
            self.pill([6, b - 3, w - 12, 3], 1, ACCENT);
        }
        // Center the icon and caption as a single unit, falling back to text at narrow widths.
        let glyph = match id {
            ADD => "\u{e710}",
            NEW_FOLDER => "\u{e8f4}",
            CHILD_FOLDER => "\u{e8b7}",
            IMPORT => "\u{e8e5}",
            EDIT => "\u{e70f}",
            SPLIT => "\u{e89f}",
            SWAP => "\u{e8ab}",
            STAR | ONLY if s.starts_with('★') => "\u{e735}",
            STAR | ONLY => "\u{e734}",
            CONNECT | 165 if s == "Connect" => "\u{e768}",
            _ => "",
        };
        if !glyph.is_empty() && !CONTRAST.get() {
            let label = s.trim_start_matches(['+', '☆', '★']).trim_start();
            let face = Face::new(self.h, "Segoe UI", 14, if primary { 600 } else { 500 });
            let old = SelectObject(self.dc, face.0);
            let mut size = std::mem::zeroed();
            let t = wide(label);
            let ok = GetTextExtentPoint32W(self.dc, t.as_ptr(), t.len() as i32 - 1, &mut size);
            SelectObject(self.dc, old);
            let dpi = GetDpiForWindow(self.h).max(1) as i32;
            let width = (size.cx * 96 + dpi - 1) / dpi;
            let left = (w - width - 23) / 2;
            if ok != 0 && left >= 4 {
                let ink = if primary || disabled {
                    fg
                } else if s.starts_with('★') {
                    GOLD
                } else {
                    CYAN
                };
                self.icon([left, 0, 16, b], glyph, 14, ink);
                self.write([left + 23, 0, w - left - 23, b], label, face.0, fg, 0);
                return;
            }
        }
        if is_tab {
            let ssh = s.starts_with("SSH ");
            let left = if w < 80 { 6 } else { 32 };
            let tab_font = Face::new(self.h, "Segoe UI", 14, if active { 600 } else { 400 });
            if left > 6 {
                self.icon(
                    [6, 0, 26, b],
                    if ssh { "\u{e756}" } else { "\u{e7f8}" },
                    15,
                    protocol_color(ssh),
                );
            }
            self.write(
                [left, 0, w - left - 2, b],
                s.strip_prefix("SSH ")
                    .or_else(|| s.strip_prefix("RDP "))
                    .unwrap_or(s),
                tab_font.0,
                fg,
                0,
            );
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
        } else if id == CONNECT && s == "Connect" && w >= 115 {
            self.icon([12, 0, 26, b], "\u{e768}", 14, fg);
            self.write([36, 0, w - 50, b], s, font, fg, DT_CENTER);
        } else if id == MODE && w >= 110 {
            self.icon([7, 0, 25, b], "\u{e9e9}", 15, LILAC);
            self.write([32, 0, w - 36, b], s, font, fg, DT_CENTER);
        } else if id == ADD && w >= 110 {
            self.icon([8, 0, 27, b], "\u{e710}", 14, fg);
            self.write([30, 0, w - 40, b], s, font, fg, DT_CENTER);
        } else {
            self.write([0, 0, w, b], s, font, fg, DT_CENTER);
        }
    }
    unsafe fn brand(&self) {
        let f = Face::new(self.h, "Segoe UI", if self.w < 210 { 16 } else { 18 }, 600);
        self.pill([1, 6, 35, 35], 9, ACTIVE);
        self.icon([1, 6, 35, 35], "\u{e7f8}", 19, ACCENT);
        self.write([48, 0, self.w - 48, 47], "Remote Manager", f.0, WHITE, 0);
    }
    unsafe fn canvas(
        &self,
        s: &str,
        secondary: bool,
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
        let title = Face::new(self.h, "Segoe UI", if w < 540 { 19 } else { 22 }, 600);
        let small = Face::new(self.h, "Segoe UI", 14, 400);
        let tag = Face::new(self.h, "Segoe UI", 13, 600);
        self.write(
            [
                0,
                0,
                w - if w < 540 {
                    98
                } else if prod {
                    250
                } else {
                    138
                },
                38,
            ],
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
            let subtitle = if state.is_none() {
                format!("{}   /   {}", p[0], p[2])
            } else {
                format!("{}   /   {}   /   {}", p[0], p[3], p[2])
            };
            self.write([0, 41, w - 6, 22], &subtitle, small.0, MUTED, 0);
        }
        if w < 540 {
            self.write(
                [w - 92, 0, 92, 38],
                if prod {
                    match state {
                        Some("Connecting") => "PROD · Wait",
                        Some(_) => "PROD · Live",
                        None => "PROD · Idle",
                    }
                } else {
                    state.unwrap_or("Idle")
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
        let height = bottom - top;
        let width = (w - if w < 400 { 28 } else { 56 }).min(720);
        let left = (w - width) / 2;
        let tint = protocol_color(ssh);
        let outcome = p.get(6).copied();
        let heading = Face::new(self.h, "Segoe UI", if width < 320 { 18 } else { 22 }, 600);
        let label = Face::new(self.h, "Segoe UI", 12, 600);
        let trust = if ssh {
            "SHA256 host key"
        } else {
            "Certificate + NLA"
        };
        let hint = if secondary {
            "F6 to activate this pane"
        } else if text(GetDlgItem(self.h, CONNECT)) == "Demo only" {
            "Demo profile · View only"
        } else if !cfg!(feature = "embedded") {
            "Open in the external client"
        } else if prod {
            "Check the production host first"
        } else if advanced && width >= 350 {
            "Ctrl+E to edit   ·   Ctrl+\\ to toggle split view"
        } else {
            "Select Connect to sign in"
        };

        // Reserve the outcome row before sizing the illustration in short split panes.
        let rows = 3 + i32::from(advanced) + i32::from(outcome.is_some());
        let grid = width >= 500 && height >= 310;
        let details = if grid {
            76 + 44 * (rows - 2)
        } else {
            rows * ((height - 124) / rows).clamp(29, 52)
        };
        let art = (height - details - 88).clamp(0, 132);
        let y = top + ((height - details - art - 64) / 2).max(0);
        let mid = w / 2;
        if art >= 46 {
            let cy = y + art / 2;
            let side = (art - 8).clamp(36, 62);
            let span = (width / 2 - side / 2 - 4).clamp(64, 146);
            // Broken route between the workstation and host indicates no active link.
            for sign in [-1, 1] {
                let node = [mid + sign * span - side / 2, cy - side / 2, side, side];
                self.pill(node, 13, if sign < 0 { FIELD } else { ACTIVE });
                if sign < 0 {
                    self.icon(node, "\u{e7f8}", side / 2, MUTED);
                } else if ssh {
                    self.icon(node, "\u{e756}", side / 2, tint);
                } else {
                    for dy in [-6, 6] {
                        self.pill([mid + span - 14, cy + dy - 5, 28, 10], 3, tint);
                        self.pill([mid + span + 6, cy + dy - 2, 4, 4], 2, PANEL);
                    }
                }
                if !CONTRAST.get() {
                    for dx in (23..span - side / 2 - 6).step_by(10) {
                        rect(self.dc, self.r(mid + sign * dx - 2, cy - 1, 5, 2), MUTED);
                    }
                }
            }
            self.pill([mid - 16, cy - 16, 32, 32], 16, FIELD);
            self.icon([mid - 16, cy - 16, 32, 32], "\u{e72e}", 15, MUTED);
        }
        let title_y = y + if art >= 46 { art } else { 0 };
        self.write(
            [left, title_y, width, 30],
            if ssh {
                "SSH terminal"
            } else {
                "Remote Desktop"
            },
            heading.0,
            WHITE,
            DT_CENTER,
        );
        self.write(
            [left, title_y + 31, width, 22],
            hint,
            tag.0,
            if prod { GOLD } else { MINT },
            DT_CENTER,
        );
        let start = title_y + 62;
        let fields = [
            ("Environment", p[4], if prod { GOLD } else { WHITE }),
            ("Verify", trust, WHITE),
            ("Folder", p[2], WHITE),
            ("Last session", outcome.unwrap_or_default(), GOLD),
        ];
        // Keep the endpoint full width so split comparisons retain the port.
        let destination = if p[3].is_empty() { "Unavailable" } else { p[3] };
        self.pill(
            [left, start, width, if grid { 68 } else { details / rows }],
            6,
            FIELD,
        );
        let stride = if grid { 44 } else { details / rows };
        if grid {
            self.icon(
                [left + 8, start, 40, 68],
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                21,
                tint,
            );
            self.write(
                [left + 54, start + 9, width - 68, 19],
                "DESTINATION",
                label.0,
                MUTED,
                0,
            );
            self.write(
                [left + 54, start + 27, width - 68, 30],
                destination,
                heading.0,
                WHITE,
                0,
            );
        } else {
            self.write(
                [left + 8, start, width - 16, stride],
                destination,
                tag.0,
                WHITE,
                DT_CENTER,
            );
        }
        let mut pos = start + if grid { 76 } else { stride };
        for (i, (key, value, color)) in fields.into_iter().enumerate() {
            if (i == 2 && !advanced) || (i == 3 && outcome.is_none()) {
                continue;
            }
            if grid && i < 2 {
                let x = left + i as i32 * width / 2;
                self.write([x + 8, pos, 100, stride], key, label.0, MUTED, 0);
                self.write(
                    [x + 108, pos, width / 2 - 114, stride],
                    value,
                    tag.0,
                    color,
                    0,
                );
                if i == 0 {
                    continue;
                }
            } else {
                let stacked = width < 340 && stride >= 46;
                let offset = if stacked { 0 } else { 96.min(width * 2 / 5) };
                self.write(
                    [
                        left + 4,
                        pos,
                        if stacked { width - 8 } else { offset - 6 },
                        if stacked { 20 } else { stride },
                    ],
                    key,
                    label.0,
                    MUTED,
                    0,
                );
                let dy = if stacked { 19 } else { 0 };
                self.write(
                    [left + 4 + offset, pos + dy, width - offset - 8, stride - dy],
                    if value.is_empty() { "—" } else { value },
                    small.0,
                    color,
                    0,
                );
            }
            pos += stride;
            if pos < start + details {
                rect(self.dc, self.r(left, pos, width, 1), FIELD);
            }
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

unsafe fn gpu_tab(h: HWND, d: &DRAWITEMSTRUCT, w: i32, b: i32) -> bool {
    let id = d.CtlID as i32;
    let title = text(d.hwndItem);
    let ssh = title.starts_with("SSH ");
    let label = title
        .strip_prefix("SSH ")
        .or_else(|| title.strip_prefix("RDP "))
        .unwrap_or(&title);
    let active = !GetPropW(d.hwndItem, wide("Active").as_ptr()).is_null();
    let disabled = d.itemState & ODS_DISABLED != 0;
    let down = d.itemState & ODS_SELECTED != 0;
    let base = if active { SELECTED } else { GRAPHITE };
    let surface = if down {
        ACTIVE
    } else if disabled {
        base
    } else {
        super::hover::tint(d.hwndItem, id, base, HOVER)
    };
    let px = |n| scale(h, n);
    let left = px(if w < px(80) { 6 } else { 32 });
    if !active || w <= left + px(2) {
        return false;
    }
    crate::gpu_ui::render(d.hwndItem, d.hDC, |c| {
        c.fill([0, 0, w, b], BG);
        // The separate close button completes the right corners.
        c.rounded([0, px(1), w + px(7), b - 2 * px(1)], px(7), surface);
        if active {
            c.rounded(
                [px(7), b - px(4), w - 2 * px(7), px(2)],
                px(1),
                protocol_color(ssh),
            );
        }
        if w >= px(80) {
            c.icon(
                [px(6), 0, px(26), b],
                if ssh { "\u{e756}" } else { "\u{e7f8}" },
                px(15),
                protocol_color(ssh),
            );
        }
        c.text(
            [left, 0, w - left - px(2), b],
            label,
            px(14),
            active,
            if active && !disabled { WHITE } else { MUTED },
            false,
        );
        if d.itemState & (ODS_FOCUS | ODS_NOFOCUSRECT) == ODS_FOCUS {
            let pad = px(2);
            for line in [
                [pad, pad, w - 2 * pad, 1],
                [pad, b - pad - 1, w - 2 * pad, 1],
                [pad, pad, 1, b - 2 * pad],
                [w - pad - 1, pad, 1, b - 2 * pad],
            ] {
                c.fill(line, ACCENT);
            }
        }
    })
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
                painter.canvas(&desc, id == SECOND, Some(s), focused);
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
    if !CONTRAST.get() && GetObjectType(d.hDC) == OBJ_DC as u32 {
        if matches!(id, CANVAS | SECOND) && dashboard::idle(h, d, w, b, None) {
            return;
        }
        if (TAB..TAB + 3).contains(&id) && gpu_tab(h, d, w, b) {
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
        if matches!(
            id,
            LIST | ADD | NEW_FOLDER | CHILD_FOLDER | ONLY | IMPORT | RELOAD | 120..=123
        ) || (matches!(id, 1 | SIDEBAR) && sidebar_width(h) > 0)
        {
            PANEL
        } else {
            BG
        },
    );
    #[cfg(feature = "embedded")]
    let mut gdi_session = None;
    match id {
        1 => painter.brand(),
        CANVAS | SECOND if !CONTRAST.get() && dashboard::idle(h, d, w, b, Some(&painter)) => {}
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
                    id == SECOND,
                    index.and_then(|i| a.pool.active.get(&i)),
                    id == CANVAS && a.focused == index && GetFocus() == d.hwndItem,
                ) {
                    gdi_session = index;
                }
            });
            #[cfg(not(feature = "embedded"))]
            painter.canvas(&desc, id == SECOND);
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
        if !CONTRAST.get() && !matches!(id, CANVAS | SECOND) {
            let mut ring = bounds;
            InflateRect(&mut ring, -2, -2);
            let old = SaveDC(dc);
            if old != 0 {
                SelectObject(dc, GetStockObject(NULL_BRUSH));
                SelectObject(dc, GetStockObject(DC_PEN));
                SetDCPenColor(
                    dc,
                    if matches!(id, ADD | SAVE | CONNECT | 165)
                        && !down
                        && d.itemState & ODS_DISABLED == 0
                    {
                        BG
                    } else {
                        CYAN
                    },
                );
                let diameter = scale(h, 14);
                RoundRect(
                    dc,
                    ring.left,
                    ring.top,
                    ring.right,
                    ring.bottom,
                    diameter,
                    diameter,
                );
                RestoreDC(dc, old);
            }
        } else {
            let mut focus = bounds;
            InflateRect(&mut focus, -3, -3);
            DrawFocusRect(dc, &focus);
        }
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
    let rail = sidebar_width(h);
    let sidebar = scale(h, rail);
    rect(dc, r, BG);
    if rail > 0 {
        rect(dc, area(0, 0, sidebar, r.bottom), PANEL);
        rect(dc, area(sidebar, 0, 1, r.bottom), FIELD);

        let frame = area(
            scale(h, 16),
            scale(h, 69),
            scale(h, rail - 32),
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
        p.write([rail - 74, 69, 53, 38], "Ctrl+K", key.0, MUTED, DT_CENTER);
        p.icon([23, 69, 23, 38], "\u{e721}", 15, MUTED);
    }
    rect(dc, area(sidebar, scale(h, 62), r.right - sidebar, 1), FIELD);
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
