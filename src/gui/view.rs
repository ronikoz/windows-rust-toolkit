use super::*;
#[path = "../theme.rs"]
mod theme;
pub use theme::*;
pub unsafe fn init(h: HWND) {
    let fonts = init_fonts();
    for id in (1..=7)
        .chain(10..=29)
        .chain(30..=32)
        .chain(101..=107)
        .chain([120, 121])
        .chain(130..=140)
        .chain(40..=52)
    {
        let f = fonts[match id {
            133 => 1,
            130 | 135 | 139 => 4,
            131 | 134 | 137 | 138 => 5,
            132 => 2,
            11 | 120 | 121 => 2,
            _ => 0,
        }];
        if !f.is_null() {
            SendMessageW(ctl(h, id), WM_SETFONT, f as usize, 1);
        }
    }
    for (id, label) in [
        (2, "Any"),
        (3, "0–5"),
        (4, "All providers"),
        (5, "Search events"),
        (6, "YYYY-MM-DDThh:mm:ssZ"),
        (7, "Now"),
    ] {
        SendMessageW(
            ctl(h, id),
            EM_SETCUEBANNER,
            0,
            wide(label).as_ptr() as isize,
        );
    }
    SendMessageW(ctl(h, DETAIL), EM_SETMARGINS, 3, 10 | (10 << 16));
    palette(h);
    set(ctl(h, 46), "Last 24 hours");
    windows_sys::Win32::UI::Shell::SetWindowSubclass(ctl(h, LIST), Some(list_proc), 1, 0);
    workspace::sync(h);
}
pub unsafe fn palette(h: HWND) {
    apply_palette(h, ctl(h, 20), ctl(h, LIST));
}
pub unsafe fn action(h: HWND, id: i32) {
    if id == 25 {
        if selected(h) == usize::MAX && !STATE.with(|s| s.borrow().ticket) {
            set(ctl(h, DETAIL), "Select an event, then choose Ticket draft.");
            return;
        }
        let draft = STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.ticket = !s.ticket;
            s.ticket
        });
        set(
            ctl(h, 25),
            if draft {
                "Back to event"
            } else {
                "Ticket draft"
            },
        );
        let hidden = STATE.with(|s| s.borrow().hide_xml);
        set(
            ctl(h, 121),
            if draft {
                "Draft • Ctrl+C to copy"
            } else if hidden {
                "&Details  /  Message    •    F1 help"
            } else {
                "&Details  /  Message and XML    •    F1 help"
            },
        );
        details(h);
        if draft && selected(h) != usize::MAX {
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(ctl(h, DETAIL));
            SendMessageW(ctl(h, DETAIL), EM_SETSEL, 0, -1);
        }
        workspace::sync(h);
        return;
    }
    if id == 24 {
        let hidden = STATE.with(|state| {
            let mut s = state.borrow_mut();
            s.hide_xml = !s.hide_xml;
            s.hide_xml
        });
        set(ctl(h, 24), if hidden { "Show XML" } else { "Hide XML" });
        set(
            ctl(h, 121),
            if hidden {
                "&Details  /  Message    •    F1 help"
            } else {
                "&Details  /  Message and XML    •    F1 help"
            },
        );
        details(h);
        return;
    }
    if id == 20 {
        PREFER_DARK.set(!PREFER_DARK.get());
        palette(h);
        return;
    }
    let hours = match id {
        21 => 1,
        22 => 24,
        23 => 168,
        _ => return,
    };
    if let Ok(s) =
        event::whole_seconds(time::OffsetDateTime::now_utc() - time::Duration::hours(hours))
    {
        set(ctl(h, 6), &s);
        set(ctl(h, 7), "");
        set(
            ctl(h, 46),
            match id {
                21 => "Last hour",
                22 => "Last 24 hours",
                _ => "Last 7 days",
            },
        );
    }
}
pub unsafe fn erase(h: HWND, dc: HDC) {
    let mut rect = zeroed();
    GetClientRect(h, &mut rect);
    FillRect(dc, &rect, brush(dc, BASE));
    let saved = SaveDC(dc);
    SetViewportOrgEx(dc, desk::RAIL, 0, null_mut());
    rect.right -= desk::RAIL;
    FillRect(dc, &rect, brush(dc, BASE));
    let rail = sidebar(rect.right);
    if rail > 0 {
        let mut side = rect;
        side.right = rail;
        FillRect(dc, &side, brush(dc, RAIL));
        let rule = RECT {
            left: rail - 1,
            right: rail,
            top: 0,
            bottom: rect.bottom,
        };
        FillRect(dc, &rule, brush(dc, EDGE));
        for y in [72, rect.bottom - 65] {
            FillRect(
                dc,
                &RECT {
                    left: 17,
                    right: rail - 17,
                    top: y,
                    bottom: y + 1,
                },
                brush(dc, EDGE),
            );
        }
        rounded(
            dc,
            RECT {
                left: 18,
                top: 21,
                right: 48,
                bottom: 51,
            },
            MINT,
            MINT,
            10,
        );
        for (i, height) in [7, 17, 11].iter().enumerate() {
            let x = 25 + i as i32 * 6;
            FillRect(
                dc,
                &RECT {
                    left: x,
                    right: x + 4,
                    top: 36 - height / 2,
                    bottom: 36 + (height + 1) / 2,
                },
                brush(dc, BASE),
            );
        }
    }
    let search = search_top(rect.bottom);
    let left = rail + margin(rect.right);
    let right = rect.right - margin(rect.right);
    rounded(
        dc,
        RECT {
            left,
            top: search,
            right: right - 278,
            bottom: search + 35,
        },
        PANEL,
        EDGE,
        14,
    );
    label(
        dc,
        RECT {
            left: left + 12,
            top: search,
            right: left + 35,
            bottom: search + 35,
        },
        "\u{e721}",
        3,
        MUTED,
        DT_LEFT,
    );
    FillRect(
        dc,
        &RECT {
            left: rail,
            top: rect.bottom - 48,
            right: rect.right,
            bottom: rect.bottom - 47,
        },
        brush(dc, EDGE),
    );
    RestoreDC(dc, saved);
}
pub unsafe fn colors(dc: HDC, control: HWND, msg: u32) -> isize {
    let id = GetDlgCtrlID(control);
    let field = msg != WM_CTLCOLORSTATIC || id == DETAIL;
    let bg = if field {
        PANEL
    } else if matches!(id, 130..=132 | 137) {
        RAIL
    } else {
        BASE
    };
    SetBkColor(dc, bg);
    SetTextColor(
        dc,
        match id {
            134 | 138 => MINT,
            121 => match text(control).split_whitespace().next() {
                Some("Critical" | "Error") => color(0xff9099),
                Some("Warning") => color(0xffc575),
                Some("Information") => color(0x77d9f5),
                _ => INK,
            },
            120 | 130 | 133 | 135 | 139 | DETAIL => INK,
            _ if field => INK,
            _ => MUTED,
        },
    );
    brush(dc, bg) as isize
}
pub unsafe fn draw(h: HWND, l: isize) -> isize {
    // NM_CUSTOMDRAW supplies a synchronous NMCUSTOMDRAW prefix.
    let draw = &*(l as *const NMCUSTOMDRAW);
    let id = draw.hdr.idFrom as i32;
    if id == LIST && draw.hdr.hwndFrom == ctl(h, LIST) {
        return match draw.dwDrawStage {
            CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as isize,
            CDDS_ITEMPREPAINT => {
                // The list view provides NMLVCUSTOMDRAW for each item. Let Windows paint selection.
                let row = l as *mut NMLVCUSTOMDRAW;
                if draw.uItemState & CDIS_SELECTED == 0 {
                    (*row).clrTextBk = if draw.dwItemSpec.is_multiple_of(2) {
                        color(0x131c26)
                    } else {
                        color(0x101720)
                    };
                    (*row).clrText = INK;
                }
                CDRF_NOTIFYSUBITEMDRAW as isize
            }
            stage if stage == CDDS_ITEMPREPAINT | CDDS_SUBITEM => {
                let row = l as *mut NMLVCUSTOMDRAW;
                if (*row).iSubItem == 1 && draw.uItemState & CDIS_SELECTED == 0 {
                    let severity = STATE.with(|s| {
                        let s = s.try_borrow().ok()?;
                        let r = s.frozen.as_ref().unwrap_or(&s.rows).get(draw.dwItemSpec)?;
                        r.0["level"].as_u64()
                    });
                    (*row).clrText = match severity {
                        Some(1 | 2) => color(0xff9099),
                        Some(3) => color(0xffc575),
                        Some(4) => color(0x77d9f5),
                        _ => INK,
                    }
                } else {
                    (*row).clrText = INK;
                }
                CDRF_DODEFAULT as isize
            }
            _ => CDRF_DODEFAULT as isize,
        };
    }
    if draw.dwDrawStage != CDDS_PREPAINT
        || !matches!(id,10..=29|40..=52)
        || ctl(h, id) != draw.hdr.hwndFrom
    {
        return CDRF_DODEFAULT as isize;
    }
    button(draw, id);
    CDRF_SKIPDEFAULT as isize
}
fn search_top(height: i32) -> i32 {
    if height < 700 {
        76
    } else {
        84
    }
}

pub(super) fn sidebar(w: i32) -> i32 {
    if !workspace::display().navigation.unwrap_or(w >= 940) {
        return 0;
    }
    if w < 940 {
        182
    } else {
        202
    }
}
fn margin(w: i32) -> i32 {
    if w < 940 {
        14
    } else {
        22
    }
}
unsafe fn button(draw: &NMCUSTOMDRAW, id: i32) {
    let dc = draw.hdc;
    let saved = SaveDC(dc);
    let r = draw.rc;
    let d = workspace::display();
    let hot = draw.uItemState & CDIS_HOT != 0;
    let pressed = draw.uItemState & CDIS_SELECTED != 0;
    let nav = matches!(id, 10 | 17 | 20 | 40..=44 | 50);
    let active = (id == 51 && IsWindowVisible(ctl(GetParent(draw.hdr.hwndFrom), 40)) != 0)
        || id == 40 + d.active as i32
        || (id == 45 && d.advanced);
    let primary = id == 11;
    let fg = if draw.uItemState & CDIS_DISABLED != 0 {
        MUTED
    } else if matches!(id, 26..=28) {
        match id {
            26 => color(0xff94b4),
            27 => color(0xff998e),
            _ => color(0xffcd84),
        }
    } else if primary {
        BASE
    } else if active {
        MINT
    } else {
        INK
    };
    let idle = if primary {
        primary_fill(draw.uItemState & !CDIS_HOT)
    } else if pressed {
        EDGE
    } else if active {
        ACTIVE
    } else if matches!(id, 26..=28) {
        match id {
            26 => color(0x371f30),
            27 => color(0x382427),
            _ => color(0x352d20),
        }
    } else if nav {
        RAIL
    } else {
        PANEL
    };
    let bg = if pressed || draw.uItemState & CDIS_DISABLED != 0 {
        idle
    } else {
        hover_fill(
            draw,
            idle,
            if primary {
                primary_fill(CDIS_HOT)
            } else if active {
                color(0x22505a)
            } else {
                color(0x263a4b)
            },
        )
    };
    FillRect(dc, &r, brush(dc, if nav { RAIL } else { BASE }));
    let edge = if draw.uItemState & CDIS_FOCUS != 0 {
        if primary {
            INK
        } else {
            MINT
        }
    } else if nav || primary || matches!(id, 26..=28) {
        bg
    } else if hot {
        color(0x527381)
    } else {
        EDGE
    };
    let mut face = r;
    InflateRect(&mut face, -1, -1);
    rounded(dc, face, bg, edge, if nav { 12 } else { 16 });
    if nav && active {
        indicator(dc, r);
    }
    let title = text(draw.hdr.hwndFrom).replace('&', "");
    let icon = match id {
        40 => "\u{e71d}",
        41 => "\u{e7f4}",
        42 => "\u{ea18}",
        43 => "\u{e896}",
        44 => "\u{e8fd}",
        10 => "\u{e8e5}",
        17 => "\u{e823}",
        20 => "\u{e790}",
        50 => "\u{e80f}",
        47 => "\u{ea39}",
        48 => "\u{e7ba}",
        49 => "\u{e81c}",
        _ => "",
    };
    if nav {
        label(
            dc,
            RECT {
                left: 14,
                right: 40,
                ..r
            },
            icon,
            3,
            if active { MINT } else { MUTED },
            DT_LEFT,
        );
        label(
            dc,
            RECT {
                left: 42,
                right: r.right - 4,
                ..r
            },
            &title,
            if active { 2 } else { 0 },
            fg,
            DT_LEFT,
        );
    } else if (47..=49).contains(&id) {
        let (tint, shade, body) = match id {
            47 => (
                color(0xff8c94),
                color(0x40272f),
                "Error events from the last 24 hours",
            ),
            48 => (
                color(0xffc572),
                color(0x3d3324),
                "Warning events from the last 24 hours",
            ),
            _ => (
                color(0x77d9f5),
                color(0x183744),
                "All levels from the last 60 minutes",
            ),
        };
        let cy = r.bottom / 2;
        let tile = RECT {
            left: 17,
            top: cy - 19,
            right: 55,
            bottom: cy + 19,
        };
        rounded(dc, tile, shade, shade, 14);
        label(dc, tile, icon, 3, tint, DT_CENTER);
        label(
            dc,
            RECT {
                left: 72,
                top: cy - 24,
                right: r.right - 45,
                bottom: cy + 1,
            },
            &title,
            4,
            INK,
            DT_LEFT,
        );
        label(
            dc,
            RECT {
                left: 72,
                top: cy + 1,
                right: r.right - 45,
                bottom: cy + 23,
            },
            body,
            0,
            MUTED,
            DT_LEFT,
        );
        label(
            dc,
            RECT {
                left: r.right - 42,
                ..r
            },
            "\u{e76c}",
            3,
            MUTED,
            DT_CENTER,
        );
    } else {
        let icon = match id {
            11 => "\u{e768}",
            14 => "\u{e9d9}",
            51 => "\u{e700}",
            46 => "\u{e823}",
            _ => "",
        };
        if !icon.is_empty() {
            label(
                dc,
                RECT {
                    left: 11,
                    right: 32,
                    ..r
                },
                icon,
                3,
                fg,
                DT_LEFT,
            );
        }
        label(
            dc,
            RECT {
                left: if icon.is_empty() { 0 } else { 20 },
                ..r
            },
            &title,
            if primary { 2 } else { 0 },
            fg,
            DT_CENTER,
        );
    }
    RestoreDC(dc, saved);
}

pub unsafe fn layout(h: HWND, cw: i32, ch: i32) {
    let cw = cw - desk::RAIL;
    if cw < 1 || ch < 1 {
        return;
    }
    let d = workspace::display();
    let focus = GetFocus();
    let rail = sidebar(cw);
    let left = rail + margin(cw);
    let right = cw - margin(cw);
    let width = right - left;
    let place = |id, x, y, w, height| {
        let c = ctl(h, id);
        if w > 0 && height > 0 {
            MoveWindow(c, x + desk::RAIL, y, w, height, 1);
            ShowWindow(c, SW_SHOWNA);
        } else {
            ShowWindow(c, SW_HIDE);
        }
    };
    let hide = |id| place(id, 0, 0, 0, 0);
    if rail == 0 {
        for id in [130, 131, 132, 137, 40, 41, 42, 43, 44, 50, 10, 17, 20] {
            hide(id);
        }
    } else {
        place(130, if dark() { 57 } else { 18 }, 23, rail - 58, 32);
        place(131, 24, 90, rail - 35, 21);
        for id in 40..=44 {
            place(id, 10, 118 + (id - 40) * 40, rail - 20, 37);
        }
        place(137, 24, 334, rail - 35, 21);
        for (i, id) in [50, 10, 17].into_iter().enumerate() {
            place(id, 10, 359 + i as i32 * 40, rail - 20, 37);
        }
        place(20, 10, (ch - 110).max(480), rail - 20, 37);
        place(132, 22, ch - 42, rail - 23, 26);
    }
    let search = search_top(ch);
    let title = search - 46;
    // Reserve the full metadata row, even when the result actions wrap.
    place(134, left, title - 21, 192, 19);
    if d.started {
        place(120, left + 200, title - 23, width - 200, 22);
    }
    place(51, left, title + 2, 76, 33);
    place(133, left + 86, title, width - 305, 39);
    place(14, right - 211, title + 2, 94, 33);
    place(11, right - 110, title + 2, 110, 33);
    if dark() {
        hide(105);
        place(5, left + 37, search + 7, width - 325, 22);
    } else {
        place(105, left, search + 10, 56, 23);
        place(5, left + 59, search + 4, width - 342, 27);
    }
    place(46, right - 270, search, 140, 35);
    place(45, right - 122, search, 122, 35);
    for id in 21..=23 {
        hide(id)
    }
    let mut y = search + if ch < 700 { 42 } else { 49 };
    if d.advanced {
        let mut x = left;
        for (id, span) in [
            (1, (width - 180) / 2),
            (2, 74),
            (3, 76),
            (4, (width - 180) / 2),
        ] {
            place(id + 100, x, y, span, 20);
            place(id, x, y + 23, span, if id == 1 { 320 } else { 25 });
            x += span + 10;
        }
        y += 54;
        let half = (width - 122) / 2;
        for id in 6..=7 {
            let x = left + (id - 6) * (half + 10);
            place(id + 100, x, y, half, 20);
            place(id, x, y + 22, half, 25);
        }
        place(16, right - 102, y + 17, 102, 32);
        y += 58;
    } else {
        for id in [1, 2, 3, 4, 6, 7] {
            hide(id);
            hide(id + 100);
        }
        hide(16);
    }
    place(STATUS, left, ch - 42, width - 89, 42);
    place(138, right - 73, ch - 31, 73, 22);
    if !d.empty {
        for id in [139, 140, 52] {
            hide(id);
        }
    }
    if !d.started {
        hide(211);
        for id in [
            12, 13, 15, 18, 19, 24, 25, 26, 27, 28, 29, 120, 121, LIST, DETAIL,
        ] {
            hide(id)
        }
        let card_w = width.min(740);
        let x = left + (width - card_w) / 2;
        let gap = ((ch - y - 360) / 4).clamp(0, 68);
        y += gap;
        place(135, x, y, card_w, 27);
        place(136, x, y + 29, card_w, 23);
        y += 60;
        let height = ((ch - y - 70) / 3).clamp(49, 82);
        for id in 47..=49 {
            place(id, x, y + (id - 47) * (height + 9), card_w, height);
        }
    } else {
        for id in [47, 48, 49, 135, 136] {
            hide(id)
        }
        if d.empty {
            for id in [
                12, 13, 15, 18, 19, 24, 25, 26, 27, 28, 29, 121, LIST, DETAIL, 211,
            ] {
                hide(id);
            }
            let x = left + ((width - 480) / 2).max(0);
            let y = y + ((ch - y - 180) / 3).max(0);
            place(139, x, y, width.min(480), 28);
            place(140, x, y + 32, width.min(480), 25);
            place(52, x, y + 70, 196, 34);
        } else {
            let stacked = width < 808;
            let span = if stacked { width } else { width - 360 };
            let gap = 6;
            let bw = (span - 3 * gap) / 4;
            for i in 0..4 {
                place(26 + i, left + i * (bw + gap), y, bw, 32);
            }
            if stacked {
                y += 38;
            }
            for id in [12, 13, 15, 18, 19] {
                hide(id)
            }
            if d.busy {
                place(13, right - 92, y, 92, 32);
                if d.live || d.page {
                    place(19, right - 347, y, 136, 32);
                    place(if d.live { 15 } else { 12 }, right - 205, y, 103, 32);
                }
            } else {
                place(18, right - 292, y, 144, 32);
                place(19, right - 138, y, 138, 32);
            }
            y += 41;
            let bottom = ch - 57;
            let split = desk::split(
                h,
                left + desk::RAIL,
                width,
                y,
                y + ((bottom - y) * 59 / 100).max(73),
                bottom,
            );
            place(LIST, left, y, width, split - y);
            let draft = STATE.with(|s| s.borrow().ticket);
            place(
                121,
                left,
                split + 18,
                width - if draft { 150 } else { 250 },
                23,
            );
            place(25, right - 130, split + 12, 130, 30);
            if draft {
                hide(24)
            } else {
                place(24, right - 242, split + 12, 106, 30);
            }
            place(
                DETAIL,
                left,
                split + 49,
                width,
                (bottom - split - 49).max(35),
            );
        }
    }
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    if IsChild(h, focus) != 0 && IsWindowVisible(focus) == 0 {
        SetFocus(ctl(h, if d.empty { 52 } else { 5 }));
    }
    InvalidateRect(h, null(), 1);
}
const TABLE_HEADER: u32 = color(0x1b2a37);

// The native header retains sorting, resizing, and UI Automation. Only its paint changes.
unsafe extern "system" fn list_proc(
    list: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _id: usize,
    _data: usize,
) -> isize {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    if msg == WM_NOTIFY && l != 0 && dark() {
        let hdr = &*(l as *const NMHDR);
        if hdr.code == NM_CUSTOMDRAW
            && hdr.hwndFrom == SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND
        {
            let draw = &*(l as *const NMCUSTOMDRAW);
            if draw.dwDrawStage == CDDS_PREPAINT {
                if draw_gpu_header(hdr.hwndFrom, draw.hdc) {
                    return CDRF_SKIPDEFAULT as isize;
                }
                FillRect(draw.hdc, &draw.rc, brush(draw.hdc, HEADER));
                return (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize;
            }
            // Common controls paint the unused header strip after item drawing.
            // Use actual header coordinates so hidden and resized columns still work.
            if draw.dwDrawStage == CDDS_POSTPAINT {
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
                    FillRect(draw.hdc, &tail, brush(draw.hdc, TABLE_HEADER));
                }
                return CDRF_DODEFAULT as isize;
            }
            if draw.dwDrawStage == CDDS_ITEMPREPAINT {
                if let Some((title, fg)) = header_title(draw.dwItemSpec) {
                    let dc = draw.hdc;
                    let saved = SaveDC(dc);
                    FillRect(dc, &draw.rc, brush(dc, TABLE_HEADER));
                    label(
                        dc,
                        RECT {
                            left: draw.rc.left + 6,
                            ..draw.rc
                        },
                        &title,
                        2,
                        fg,
                        DT_LEFT,
                    );
                    RestoreDC(dc, saved);
                    return CDRF_SKIPDEFAULT as isize;
                }
            }
        }
    }
    DefSubclassProc(list, msg, w, l)
}

fn header_title(idx: usize) -> Option<(String, u32)> {
    let (local, order) = STATE.with(|s| {
        s.try_borrow()
            .map(|s| (s.local, s.sort))
            .unwrap_or_default()
    });
    let titles = [
        if local { "Time (local)" } else { "Time (UTC)" },
        "Level",
        "Event ID",
        "Provider",
        "Record",
        "Channel",
    ];
    let name = titles.get(idx)?;
    let mut title = name.to_string();
    if let Some((col, desc)) = order {
        if col == idx {
            title.push_str(if desc { "  ↓" } else { "  ↑" });
        }
    }

    let sorted = order.is_some_and(|(col, _)| col == idx);
    Some((title, if sorted { MINT } else { color(0xc8deeb) }))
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
    if count != 6 {
        return false;
    }
    let mut items = Vec::with_capacity(count as usize);
    for idx in 0..count as usize {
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
        let Some((title, fg)) = header_title(idx) else {
            return false;
        };
        items.push((r, title, fg));
    }
    crate::gpu_ui::render(header, dc, |canvas| {
        canvas.fill([0, 0, client.right, client.bottom], TABLE_HEADER);
        canvas.fill([0, client.bottom - 1, client.right, 1], color(0x344c5d));
        for (r, title, fg) in items {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            if w > 10 && h > 0 {
                if fg == MINT && h >= 2 {
                    canvas.fill([r.left + 1, r.bottom - 2, w - 2, 2], MINT);
                }
                canvas.text([r.left + 6, r.top, w - 10, h], &title, 14, true, fg, false);
            }
            if h > 10 {
                canvas.fill([r.right - 1, r.top + 5, 1, h - 10], EDGE);
            }
        }
    })
}
