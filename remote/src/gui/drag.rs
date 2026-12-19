//! In-process mouse gestures only. No shell drops, clipboard or file formats.
use super::{CANVAS, LIST, SECOND, TAB};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

// windows-sys 0.59 gates these common-control functions behind UI_Shell.
type Subclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(h: HWND, proc: Subclass, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(h: HWND, proc: Subclass, id: usize) -> i32;
    fn DefSubclassProc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

const SOURCES: [i32; 4] = [LIST, TAB, TAB + 1, TAB + 2];

/// Install after creating all controls on the owning UI thread.
pub unsafe fn install(h: HWND) -> Result<(), &'static str> {
    #[cfg(feature = "embedded")]
    if SetWindowSubclass(GetDlgItem(h, CANVAS), pane_focus, CANVAS as usize, 0) == 0 {
        return Err("Could not track remote input focus");
    }
    for (n, id) in SOURCES.into_iter().enumerate() {
        let child = GetDlgItem(h, id);
        if child.is_null() || SetWindowSubclass(child, mouse, id as usize, 0) == 0 {
            for &old in &SOURCES[..n] {
                RemoveWindowSubclass(GetDlgItem(h, old), mouse, old as usize);
            }
            return Err("Could not install profile drag controls.");
        }
    }
    Ok(())
}

// LB_ITEMFROMPOINT returns the nearest item even below the final row.
unsafe fn row_at(list: HWND, p: POINT) -> Option<usize> {
    let packed = (p.x as u16 as usize) | ((p.y as u16 as usize) << 16);
    let hit = SendMessageW(list, LB_ITEMFROMPOINT, 0, packed as isize);
    if hit >> 16 != 0 {
        return None;
    }
    let row = hit as usize;
    let mut rect = std::mem::zeroed::<RECT>();
    if SendMessageW(list, LB_GETITEMRECT, row, &mut rect as *mut _ as isize) < 0
        || p.x < rect.left
        || p.x >= rect.right
        || p.y < rect.top
        || p.y >= rect.bottom
    {
        return None;
    }
    Some(row)
}

unsafe fn target(parent: HWND, mut p: POINT) -> Option<(i32, usize)> {
    if ScreenToClient(parent, &mut p) == 0 {
        return None;
    }
    // Include transparent owner-drawn static panes, but only direct children.
    let child = ChildWindowFromPointEx(parent, p, CWP_SKIPINVISIBLE);
    if child.is_null() || child == parent || IsWindowEnabled(child) == 0 {
        return None;
    }
    let id = GetDlgCtrlID(child);
    if id == LIST {
        if ClientToScreen(parent, &mut p) == 0 || ScreenToClient(child, &mut p) == 0 {
            return None;
        }
        return row_at(child, p).map(|row| (id, row));
    }
    (SOURCES.contains(&id) || id == CANVAS || id == SECOND).then_some((id, 0))
}

enum Gesture {
    Click(LPARAM),
    Drop(i32, usize),
    Cancel,
}

// Track like a menu so Escape is handled before the main window's accelerators.
// Never hold an App borrow across dispatch or capture changes.
unsafe fn track(h: HWND, mut start: POINT) -> Gesture {
    let parent = GetParent(h);
    if ClientToScreen(h, &mut start) == 0 || !GetCapture().is_null() {
        return Gesture::Cancel;
    }
    let dx = GetSystemMetrics(SM_CXDRAG).max(1);
    let dy = GetSystemMetrics(SM_CYDRAG).max(1);
    SetCapture(h);
    let mut dragging = false;
    let mut msg = std::mem::zeroed::<MSG>();
    while GetCapture() == h {
        if PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) == 0 {
            if GetCapture() != h || WaitMessage() == 0 {
                break;
            }
            continue;
        }
        if msg.message == WM_QUIT {
            PostQuitMessage(msg.wParam as i32);
            break;
        }
        if GetCapture() != h {
            DispatchMessageW(&msg);
            break;
        }
        match msg.message {
            WM_KEYDOWN | WM_SYSKEYDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_LBUTTONDOWN
            | WM_LBUTTONDBLCLK | WM_CANCELMODE => break,
            WM_MOUSEMOVE | WM_LBUTTONUP if msg.hwnd == h => {
                let mut point = POINT {
                    x: msg.lParam as i16 as i32,
                    y: (msg.lParam >> 16) as i16 as i32,
                };
                if ClientToScreen(h, &mut point) == 0 {
                    break;
                }
                dragging |= (point.x - start.x).abs() >= dx || (point.y - start.y).abs() >= dy;
                let dest = target(parent, point);
                if msg.message == WM_LBUTTONUP {
                    if !dragging {
                        return Gesture::Click(msg.lParam);
                    }
                    return dest.map_or(Gesture::Cancel, |(id, row)| Gesture::Drop(id, row));
                }
                if dragging {
                    SetCursor(LoadCursorW(
                        null_mut(),
                        if dest.is_some() { IDC_SIZEALL } else { IDC_NO },
                    ));
                }
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {}
            _ => {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Gesture::Cancel
}

unsafe extern "system" fn mouse(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // A synthetic button click has no queued mouse-up to finish a drag.
    if msg == BM_CLICK && id as i32 != LIST && IsWindowEnabled(h) != 0 {
        SendMessageW(GetParent(h), WM_COMMAND, id, h as isize);
        return 0;
    }
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(h, mouse, id);
    }
    if msg != WM_LBUTTONDOWN && msg != WM_LBUTTONDBLCLK {
        return DefSubclassProc(h, msg, w, l);
    }
    let p = POINT {
        x: l as i16 as i32,
        y: (l >> 16) as i16 as i32,
    };
    let source = id as i32;
    let row = if source == LIST {
        let Some(row) = row_at(h, p) else {
            return DefSubclassProc(h, msg, w, l);
        };
        row
    } else {
        0
    };
    let gesture = track(h, p);
    if GetCapture() != h {
        return 0;
    }
    ReleaseCapture();
    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
    if IsWindowVisible(h) == 0 || IsWindowEnabled(h) == 0 {
        return 0;
    }
    match gesture {
        Gesture::Click(up) => {
            DefSubclassProc(h, msg, w, l);
            if IsWindow(h) != 0 {
                DefSubclassProc(h, WM_LBUTTONUP, w & !1, up);
            }
        }
        Gesture::Drop(target, dest) => super::with_app(|a| a.drop_item(source, row, target, dest)),
        Gesture::Cancel => {}
    }
    0
}

#[cfg(feature = "embedded")]
unsafe extern "system" fn pane_focus(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match msg {
        WM_NCDESTROY => {
            RemoveWindowSubclass(h, pane_focus, id);
        }
        WM_KILLFOCUS | WM_CANCELMODE | WM_CAPTURECHANGED => super::with_app(|app| app.unfocus()),
        _ => {}
    }
    DefSubclassProc(h, msg, w, l)
}
