//! Dark nonclient chrome. Windows retains layout, scrolling, hit testing and accessibility.
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::*,
    UI::{
        Controls::STATE_SYSTEM_INVISIBLE,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub unsafe fn install(h: HWND, dark: bool) {
    if !h.is_null() {
        // Repeated palette changes update the same subclass's reference data.
        SetWindowSubclass(h, Some(scroll), 0x5742, dark as usize);
    }
}

unsafe extern "system" fn scroll(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    dark: usize,
) -> isize {
    let result = DefSubclassProc(h, msg, w, l);
    if dark == 0
        || !matches!(
            msg,
            WM_PAINT
                | WM_PRINT
                | WM_NCPAINT
                | WM_NCMOUSEMOVE
                | WM_NCMOUSELEAVE
                | WM_NCLBUTTONUP
                | WM_NCLBUTTONDOWN
                | WM_VSCROLL
                | WM_HSCROLL
                | WM_MOUSEWHEEL
                | WM_KEYDOWN
                | WM_SIZE
        )
        || IsWindow(h) == 0
    {
        return result;
    }
    let style = GetWindowLongW(h, GWL_STYLE) as u32;
    if style & (WS_VSCROLL | WS_HSCROLL) == 0 {
        return result;
    }
    let print = msg == WM_PRINT;
    if print && l as i32 & PRF_NONCLIENT == 0 {
        return result;
    }
    let dc = if print { w as HDC } else { GetWindowDC(h) };
    if dc.is_null() {
        return result;
    }
    let mut win: RECT = std::mem::zeroed();
    let saved = SaveDC(dc);
    if saved != 0 && GetWindowRect(h, &mut win) != 0 {
        for (flag, id) in [(WS_VSCROLL, OBJID_VSCROLL), (WS_HSCROLL, OBJID_HSCROLL)] {
            if style & flag == 0 {
                continue;
            }
            let mut bar: SCROLLBARINFO = std::mem::zeroed();
            bar.cbSize = std::mem::size_of_val(&bar) as u32;
            if GetScrollBarInfo(h, id, &mut bar) == 0
                || bar.rgstate[0] & STATE_SYSTEM_INVISIBLE != 0
            {
                continue;
            }
            let hot = msg == WM_NCMOUSEMOVE
                && w as u32
                    == if flag == WS_VSCROLL {
                        HTVSCROLL
                    } else {
                        HTHSCROLL
                    };
            paint(dc, &win, &bar, flag == WS_VSCROLL, hot);
        }
    }
    if saved != 0 {
        RestoreDC(dc, saved);
    }
    if !print {
        ReleaseDC(h, dc);
    }
    result
}
unsafe fn paint(dc: HDC, win: &RECT, bar: &SCROLLBARINFO, vertical: bool, hot: bool) {
    let mut track = bar.rcScrollBar;
    OffsetRect(&mut track, -win.left, -win.top);
    let (length, width) = if vertical {
        (track.bottom - track.top, track.right - track.left)
    } else {
        (track.right - track.left, track.bottom - track.top)
    };
    if width < 6 || length < width * 2 {
        return;
    }
    let brush = GetStockObject(DC_BRUSH);
    SelectObject(dc, brush);
    SelectObject(dc, GetStockObject(NULL_PEN));
    SetDCBrushColor(dc, 0x29211c);
    FillRect(dc, &track, brush);
    let rect = |a: i32, b: i32, c: i32, d: i32| {
        if vertical {
            RECT {
                left: track.left + a,
                top: track.top + b,
                right: track.left + c,
                bottom: track.top + d,
            }
        } else {
            RECT {
                left: track.left + b,
                top: track.top + a,
                right: track.left + d,
                bottom: track.top + c,
            }
        }
    };
    if bar.xyThumbBottom <= bar.xyThumbTop {
        return;
    }
    let inset = if hot { width / 5 } else { width / 3 };
    let thumb = rect(inset, bar.xyThumbTop, width - inset, bar.xyThumbBottom);
    SetDCBrushColor(dc, if hot { 0xc2d285 } else { 0x847362 });
    RoundRect(
        dc,
        thumb.left,
        thumb.top,
        thumb.right,
        thumb.bottom,
        width,
        width,
    );
    // Paint small chevrons within the real Windows line-button hit boxes.
    let mid = bar.dxyLineButton / 2;
    if mid > 0 {
        for i in 0..(width / 4).max(2) {
            let y = mid - width / 8 + i;
            for pos in [y, length - 1 - y] {
                FillRect(
                    dc,
                    &rect(width / 2 - i, pos, width / 2 + i + 1, pos + 1),
                    brush,
                );
            }
        }
    }
}
