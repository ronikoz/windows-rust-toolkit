//! Presentation only. All handles are used on the window thread.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};

pub const fn color(rgb: u32) -> u32 {
    (rgb & 255) << 16 | (rgb & 0xff00) | rgb >> 16
}
pub const BASE: u32 = color(0x111418);
pub const RAIL: u32 = color(0x171b21);
pub const PANEL: u32 = color(0x1c2129);
pub const EDGE: u32 = color(0x343c47);
pub const MUTED: u32 = color(0xafb9c7);
pub const MINT: u32 = color(0x85d2c2);
pub const ACTIVE: u32 = color(0x233b3d);
pub const HEADER: u32 = color(0x252c35);

pub const INK: u32 = color(0xedf0f4);
thread_local! {
    static DARK:Cell<bool>=const{Cell::new(false)};
    pub static PREFER_DARK:Cell<bool>=const{Cell::new(true)};
    static FONTS:Cell<[HFONT;6]>=const{Cell::new([null_mut();6])};
}
pub fn dark() -> bool {
    DARK.get()
}

unsafe fn font(size: i32, weight: i32) -> HFONT {
    CreateFontW(
        -size,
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
        CLEARTYPE_QUALITY as u32,
        0,
        wide(if weight == 401 {
            "Segoe MDL2 Assets"
        } else {
            "Segoe UI"
        })
        .as_ptr(),
    )
}
pub unsafe fn init_fonts() -> [HFONT; 6] {
    // Fixed-height controls have room for one extra body pixel and two title pixels.
    // DPI-virtualized windows report 96 and already scale with the desktop.
    let dc = GetDC(null_mut());
    let dpi = if dc.is_null() {
        96
    } else {
        let value = GetDeviceCaps(dc, LOGPIXELSY as i32);
        ReleaseDC(null_mut(), dc);
        value.clamp(96, 192)
    };
    let scaled = |px: i32| (px * dpi + 48) / 96;
    let fonts = [
        font(scaled(15).min(16), 400),
        font(scaled(23).min(25), 600),
        font(scaled(14).min(15), 500),
        font(17, 401),
        font(scaled(17).min(18), 600),
        font(scaled(13).min(14), 500),
    ];
    FONTS.set(fonts);
    fonts
}
pub unsafe fn cleanup() {
    for f in FONTS.replace([null_mut(); 6]) {
        if !f.is_null() {
            DeleteObject(f);
        }
    }
}
pub unsafe fn apply_palette(h: HWND, button: HWND, list: HWND) {
    let mut hc: HIGHCONTRASTW = zeroed();
    hc.cbSize = std::mem::size_of_val(&hc) as u32;
    let ok = SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        hc.cbSize,
        std::ptr::addr_of_mut!(hc).cast(),
        0,
    );
    let system = ok == 0 || hc.dwFlags & HCF_HIGHCONTRASTON != 0;
    DARK.set(PREFER_DARK.get() && !system);
    scroll_chrome::install(list, dark());
    scroll_chrome::install(GetDlgItem(h, 31), dark());
    set(
        button,
        if system {
            "High contrast"
        } else if dark() {
            "System colors"
        } else {
            "Dark theme"
        },
    );
    use windows_sys::Win32::Graphics::Dwm::*;
    let dark_title = i32::from(dark());
    DwmSetWindowAttribute(
        h,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        std::ptr::from_ref(&dark_title).cast(),
        4,
    );

    let bg = if dark() {
        PANEL
    } else {
        GetSysColor(COLOR_WINDOW)
    };
    let fg = if dark() {
        INK
    } else {
        GetSysColor(COLOR_WINDOWTEXT)
    };
    for (msg, val) in [
        (LVM_SETBKCOLOR, bg),
        (LVM_SETTEXTBKCOLOR, bg),
        (LVM_SETTEXTCOLOR, fg),
    ] {
        SendMessageW(list, msg, 0, val as isize);
    }
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
}
pub unsafe fn brush(dc: HDC, c: u32) -> HBRUSH {
    SetDCBrushColor(dc, c);
    GetStockObject(DC_BRUSH)
}
pub unsafe fn rounded(dc: HDC, rect: RECT, fill: u32, edge: u32, radius: i32) {
    let old = SelectObject(dc, brush(dc, fill));
    let pen = SelectObject(dc, GetStockObject(DC_PEN));
    SetDCPenColor(dc, edge);
    RoundRect(
        dc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(dc, pen);
    SelectObject(dc, old);
}
pub unsafe fn label(dc: HDC, mut rect: RECT, s: &str, f: usize, fg: u32, align: u32) {
    let old = SelectObject(dc, FONTS.get()[f]);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, fg);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut rect,
        DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | align,
    );
    SelectObject(dc, old);
}

// Keep the current view identifiable independently of the text color.
pub unsafe fn indicator(dc: HDC, rect: RECT) {
    let bar = RECT {
        left: rect.left + 4,
        right: rect.left + 7,
        top: rect.top + 7,
        bottom: rect.bottom - 7,
    };
    FillRect(dc, &bar, brush(dc, MINT));
}

pub fn primary_fill(state: u32) -> u32 {
    if state & CDIS_DISABLED != 0 {
        EDGE
    } else if state & CDIS_SELECTED != 0 {
        color(0x69b4a5)
    } else if state & CDIS_HOT != 0 {
        color(0xa2f6e3)
    } else {
        color(0x7ae4c9)
    }
}

#[path = "scroll_chrome.rs"]
mod scroll_chrome;
#[path = "hover_fill.rs"]
mod transition;
pub use transition::hover_fill;
