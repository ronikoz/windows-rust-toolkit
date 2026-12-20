//! Bounded hover transitions for native owner-drawn controls.
use super::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, SetWindowSubclass};

const ID: usize = 0x5743;
const HOT: usize = 16;
const STEPS: usize = 5;

unsafe fn state(ctl: HWND) -> usize {
    let mut data = 0;
    GetWindowSubclass(ctl, Some(button), ID, &mut data);
    data
}
pub unsafe fn install(ctl: HWND) {
    SetWindowSubclass(ctl, Some(button), ID, 0);
}
pub unsafe fn hovered(parent: HWND, id: i32) -> bool {
    state(GetDlgItem(parent, id)) & HOT != 0
}
pub unsafe fn tint(parent: HWND, id: i32, base: u32, hot: u32) -> u32 {
    blend(base, hot, state(GetDlgItem(parent, id)) & !HOT)
}
fn blend(base: u32, hot: u32, phase: usize) -> u32 {
    let n = phase.min(STEPS) as u32;
    let count = STEPS as u32;
    [0, 8, 16].into_iter().fold(0, |acc, s| {
        let a = (base >> s) & 255;
        let b = (hot >> s) & 255;
        acc | (((a * (count - n) + b * n) / count) << s)
    })
}
unsafe extern "system" fn button(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    data: usize,
) -> isize {
    let selected = data & HOT != 0;
    let step = data & !HOT;
    let next = match msg {
        WM_MOUSEMOVE if !selected => {
            let mut watch = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            if TrackMouseEvent(&mut watch) == 0 {
                return DefSubclassProc(h, msg, w, l);
            }
            HOT | step
        }
        WM_MOUSELEAVE if selected => step,
        WM_SHOWWINDOW if w == 0 && data != 0 => {
            KillTimer(h, ID);
            SetWindowSubclass(h, Some(button), ID, 0);
            return DefSubclassProc(h, msg, w, l);
        }
        WM_TIMER if w == ID => {
            let phase = if selected {
                (step + 1).min(STEPS)
            } else {
                step.saturating_sub(1)
            };
            if phase == 0 || phase == STEPS {
                KillTimer(h, ID);
            }
            SetWindowSubclass(h, Some(button), ID, (data & HOT) | phase);
            InvalidateRect(h, null(), 0);
            return 0;
        }
        _ => return DefSubclassProc(h, msg, w, l),
    };
    let mut animate = 0i32;
    SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut animate as *mut i32).cast(),
        0,
    );
    let value = if !CONTRAST.get() && animate != 0 && SetTimer(h, ID, 16, None) != 0 {
        next
    } else {
        KillTimer(h, ID);
        if next & HOT != 0 {
            HOT | STEPS
        } else {
            0
        }
    };
    SetWindowSubclass(h, Some(button), ID, value);
    InvalidateRect(h, null(), 0);
    DefSubclassProc(h, msg, w, l)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tint_is_bounded_and_channel_independent() {
        assert_eq!(blend(0x110022, 0x220011, 0), 0x110022);
        assert_eq!(blend(0x110022, 0x220011, 100), 0x220011);
        assert_eq!(blend(0xff0000, 0x0000ff, 2), 0x990066);
    }
}
