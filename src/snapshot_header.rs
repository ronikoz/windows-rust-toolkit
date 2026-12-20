//! Preserve native header behavior and system colors outside the dark theme.
use super::{native::*, theme, HEADERS};
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

pub unsafe fn install(list: HWND) {
    SetWindowSubclass(list, Some(header), 1, 0);
}
const TABLE_HEADER: u32 = theme::color(0x1b2a37);

unsafe extern "system" fn header(
    list: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_NOTIFY && l != 0 && theme::dark() {
        let hdr = &*(l as *const NMHDR);
        if hdr.code == NM_CUSTOMDRAW
            && hdr.hwndFrom == SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND
        {
            let d = &*(l as *const NMCUSTOMDRAW);
            let shade = TABLE_HEADER;
            if d.dwDrawStage == CDDS_PREPAINT {
                if draw_gpu_header(hdr.hwndFrom, d.hdc) {
                    return CDRF_SKIPDEFAULT as isize;
                }
                FillRect(d.hdc, &d.rc, theme::brush(d.hdc, shade));
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize;
            }
            // Common controls paint the unused header strip after item drawing.
            // Use actual header coordinates so hidden and resized columns still work.
            if d.dwDrawStage == CDDS_POSTPAINT {
                let header = hdr.hwndFrom;
                let mut tail: RECT = zeroed();
                GetClientRect(header, &mut tail);
                let count = SendMessageW(header, HDM_GETITEMCOUNT, 0, 0);
                for i in 0..count {
                    let mut item: RECT = zeroed();
                    if SendMessageW(
                        header,
                        HDM_GETITEMRECT,
                        i as usize,
                        std::ptr::addr_of_mut!(item) as isize,
                    ) == 0
                    {
                        return CDRF_DODEFAULT as isize;
                    }
                    tail.left = tail.left.max(item.right);
                }
                if tail.left < tail.right {
                    FillRect(d.hdc, &tail, theme::brush(d.hdc, shade));
                }
                return CDRF_DODEFAULT as isize;
            }
            if d.dwDrawStage == CDDS_ITEMPREPAINT {
                if let Some(&(name, _)) = HEADERS.get(d.dwItemSpec) {
                    let old = SaveDC(d.hdc);
                    FillRect(d.hdc, &d.rc, theme::brush(d.hdc, shade));
                    theme::label(
                        d.hdc,
                        RECT {
                            left: d.rc.left + 6,
                            ..d.rc
                        },
                        name,
                        2,
                        theme::color(0xc8deeb),
                        DT_LEFT,
                    );
                    RestoreDC(d.hdc, old);
                    return CDRF_SKIPDEFAULT as isize;
                }
            }
        }
    }
    DefSubclassProc(list, msg, w, l)
}

// Validate the entire layout before presenting. Header coordinates already
// account for column reordering and the list moves the child when scrolling.
unsafe fn draw_gpu_header(header: HWND, dc: HDC) -> bool {
    let mut client: RECT = zeroed();
    if header.is_null()
        || GetClientRect(header, &mut client) == 0
        || client.right <= 0
        || client.bottom <= 0
    {
        return false;
    }
    let count = SendMessageW(header, HDM_GETITEMCOUNT, 0, 0);
    if count != HEADERS.len() as isize {
        return false;
    }
    let mut items = Vec::with_capacity(count as usize);
    for (idx, &(title, _)) in HEADERS.iter().enumerate() {
        let mut r: RECT = zeroed();
        if SendMessageW(
            header,
            HDM_GETITEMRECT,
            idx,
            std::ptr::addr_of_mut!(r) as isize,
        ) == 0
        {
            return false;
        }
        if r.right <= r.left || r.right <= 0 || r.left >= client.right {
            continue;
        }
        let fg = theme::color(0xc8deeb);
        items.push((r, title, fg));
    }
    crate::gpu_ui::render(header, dc, |canvas| {
        canvas.fill([0, 0, client.right, client.bottom], TABLE_HEADER);
        canvas.fill(
            [0, client.bottom - 1, client.right, 1],
            theme::color(0x344c5d),
        );
        for (r, title, fg) in items {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w > 10 && h > 0 {
                canvas.text([r.left + 6, r.top, w - 10, h], title, 14, true, fg, false);
            }
            if h > 10 {
                canvas.fill([r.right - 1, r.top + 5, 1, h - 10], theme::EDGE);
            }
        }
    })
}
