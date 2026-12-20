use super::*;
// Store the transition step on the native button. A one-shot timer requests
// the next paint only while the fill is changing.
pub unsafe fn hover_fill(draw: &NMCUSTOMDRAW, idle: u32, hot: u32) -> u32 {
    use windows_sys::Win32::UI::Shell::{GetWindowSubclass, SetWindowSubclass};
    const STEPS: usize = 6;
    let h = draw.hdr.hwndFrom;
    let mut step = 0;
    GetWindowSubclass(h, Some(hover_tick), 1, &mut step);
    let target = if draw.uItemState & CDIS_HOT != 0 {
        STEPS
    } else {
        0
    };
    if step != target {
        let mut animate = 0i32;
        if SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            std::ptr::addr_of_mut!(animate).cast(),
            0,
        ) == 0
            || animate == 0
        {
            step = target;
        } else if step < target {
            step += 1;
        } else {
            step -= 1;
        }
        if SetWindowSubclass(h, Some(hover_tick), 1, step) == 0
            || (step != target && SetTimer(h, HOVER_TIMER, 16, None) == 0)
        {
            return if target == 0 { idle } else { hot };
        }
    }
    let t = step as u32;
    let channel = |shift: u32| {
        ((((idle >> shift) & 255) * (6 - t) + ((hot >> shift) & 255) * t + 3) / 6) << shift
    };
    channel(0) | channel(8) | channel(16)
}

const HOVER_TIMER: usize = 0x4856;
unsafe extern "system" fn hover_tick(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_TIMER && w == HOVER_TIMER {
        KillTimer(h, w);
        InvalidateRect(h, null(), 0);
        return 0;
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(h, msg, w, l)
}
