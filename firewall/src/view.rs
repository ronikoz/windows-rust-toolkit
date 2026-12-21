use super::*;
#[path = "../../src/theme.rs"]
mod theme;
pub use theme::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

fn content_left() -> i32 {
    STATE.with_borrow(|s| if s.collapsed { 16 } else { 204 })
}

pub unsafe fn resize(h: HWND) {
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    layout(h, r.right, r.bottom);
}
pub unsafe fn init(h: HWND) {
    let fonts = init_fonts();
    for (id, label) in [
        (40, "Firewall Viewer"),
        (41, "RULE VIEWS"),
        (42, "Made by Ron Kozach"),
        (43, "LOCAL COMPUTER    /    READ ONLY"),
        (44, "Windows Firewall"),
        (45, "Search rules   ·   Ctrl+F"),
        (46, "Explicit port"),
        (47, "Rule details"),
        (
            48,
            "Rule inventory only. A match does not establish traffic flow.",
        ),
        (32, ""),
        (33, ""),
        (50, "Domain"),
        (51, "Private"),
        (52, "Public"),
        (53, ""),
        (54, ""),
        (55, ""),
    ] {
        child(h, id, "STATIC", label, 0, [0; 4]);
    }
    for (id, label) in [
        (14, "Hide views"),
        (15, "Advanced"),
        (16, "Inspect"),
        (10, "Refresh  F5"),
        (11, "Clear"),
        (12, "Ticket draft"),
        (13, "System colors"),
    ] {
        child(h, id, "BUTTON", label, WS_TABSTOP, [0; 4]);
    }
    for (i, name) in VIEWS.iter().enumerate() {
        child(h, 20 + i, "BUTTON", name, WS_TABSTOP, [0; 4]);
    }
    child(h, 56, "STATIC", "", 1 | 0x200 | 0x80, [0; 4]); // SS_CENTER | SS_CENTERIMAGE | SS_NOPREFIX
    for id in [5, 6] {
        let c = child(
            h,
            id,
            "EDIT",
            "",
            WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
            [0; 4],
        );
        SendMessageW(c, EM_SETLIMITTEXT, if id == 5 { 240 } else { 8 }, 0);
        let cue = wide(if id == 5 {
            "Name, program, address or protocol"
        } else {
            "443 or L:443"
        });
        SendMessageW(c, EM_SETCUEBANNER, 0, cue.as_ptr() as isize);
    }
    let table = native_table(h, "Firewall rules", 30, &COLUMNS, [0, 0, 400, 200]);
    SetWindowSubclass(table, Some(header), 1, 0);
    child(
        h,
        31,
        "EDIT",
        "",
        WS_TABSTOP | WS_BORDER | WS_VSCROLL | ES_MULTILINE as u32 | ES_READONLY as u32,
        [0; 4],
    );
    for id in (5..=6)
        .chain(10..=16)
        .chain(20..=25)
        .chain(30..=33)
        .chain(40..=48)
        .chain(50..=56)
    {
        let f = match id {
            44 => 1,
            40 => 4,
            41..=43 | 53..=55 | 32 => 5,
            33 | 47 | 50..=52 => 2,
            _ => 0,
        };
        SendMessageW(ctl(h, id), WM_SETFONT, fonts[f] as usize, 1);
    }
    for id in [5, 6, 31] {
        SendMessageW(ctl(h, id), EM_SETMARGINS, 3, 8 | (8 << 16));
    }
    palette(h, false);
}
pub unsafe fn palette(h: HWND, toggle: bool) {
    if toggle {
        PREFER_DARK.set(!PREFER_DARK.get());
    }
    apply_palette(h, ctl(h, 13), ctl(h, 30));
}
// Wide cards can show profile state and policy side by side.
fn profile_height(width: i32) -> i32 {
    if width >= 1260 {
        46
    } else {
        66
    }
}

pub unsafe fn layout(h: HWND, w: i32, height: i32) {
    let start = content_left();
    let (collapsed, advanced) = STATE.with_borrow(|s| (s.collapsed, s.advanced));
    let show = |id, visible| {
        ShowWindow(ctl(h, id), if visible { SW_SHOWNA } else { SW_HIDE });
    };
    for id in (20..26).chain(40..=42).chain([13]) {
        show(id, !collapsed);
    }
    for id in [6, 46] {
        show(id, advanced);
    }
    let right = w - desk::RAIL - 16;
    let width = right - start;
    let place = |id, x, y, cx, cy| {
        MoveWindow(ctl(h, id), x + desk::RAIL, y, cx, cy, 1);
    };
    place(40, 20, 27, 168, 30);
    place(41, 20, 95, 153, 19);
    for i in 0..6 {
        place(20 + i, 10, 122 + i * 43, 174, 38);
    }
    place(13, 10, height - 111, 174, 38);
    place(42, 20, height - 43, 170, 22);
    place(43, start, 10, width - 244, 18);
    place(14, right - 230, 19, 110, 34);
    place(44, start, 29, width - 244, 38);
    place(10, right - 112, 19, 112, 34);
    let card = (width - 20) / 3;
    let profiles = profile_height(width);
    for i in 0..3 {
        let l = start + i * (card + 10) + 10;
        if profiles == 46 {
            place(50 + i, l, 80, card - 184, 22);
            place(53 + i, l + card - 180, 80, 160, 22);
        } else {
            place(50 + i, l, 77, card - 20, 21);
            place(53 + i, l, 100, card - 20, 22);
        }
    }
    let filters = 68 + profiles + 10;
    let port = if width < 720 { 116 } else { 144 };
    let port_x = right - 188 - if advanced { port + 10 } else { 0 };
    place(15, right - 188, filters + 23, 106, 32);
    place(45, start, filters, port_x - start - 12, 20);
    place(46, port_x, filters, port, 20);
    place(5, start, filters + 23, port_x - start - 12, 32);
    place(6, port_x, filters + 23, port, 32);
    place(11, right - 74, filters + 23, 74, 32);
    let table = filters + 94;
    let heading = if width < 720 { 156 } else { 192 };
    place(33, start, table - 28, heading, 22);
    place(32, start + heading + 8, table - 28, width - heading - 8, 22);
    let bottom = height - 43;
    let split = table + (bottom - table - 50) * 57 / 100;
    let split = desk::split(h, start + desk::RAIL, width, table, split, bottom);
    place(30, start, table, width, split - table);
    place(56, start, table, width, split - table);
    place(47, start, split + 18, width - 242, 23);
    place(16, right - 232, split + 12, 92, 31);
    place(12, right - 132, split + 12, 132, 31);
    place(31, start, split + 50, width, bottom - split - 50);
    place(48, start, height - 32, width, 25);
    InvalidateRect(h, null(), 1);
}
pub unsafe fn erase(h: HWND, dc: HDC) {
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    FillRect(dc, &r, brush(dc, BASE));
    let saved = SaveDC(dc);
    SetViewportOrgEx(dc, desk::RAIL, 0, null_mut());
    r.right -= desk::RAIL;
    FillRect(dc, &r, brush(dc, BASE));
    let start = content_left();
    if start > 16 {
        FillRect(dc, &RECT { right: 190, ..r }, brush(dc, RAIL));
    }
    let card = (r.right - 16 - start - 20) / 3;
    for i in 0..3 {
        let left = start + (card + 10) * i;
        rounded(
            dc,
            RECT {
                left,
                top: 68,
                right: left + card,
                bottom: 68 + profile_height(r.right - 16 - start),
            },
            PANEL,
            EDGE,
            14,
        );
    }
    if start > 16 {
        for y in [75, r.bottom - 62] {
            FillRect(
                dc,
                &RECT {
                    left: 16,
                    top: y,
                    right: 178,
                    bottom: y + 1,
                },
                brush(dc, EDGE),
            );
        }
    }
    RestoreDC(dc, saved);
}
pub unsafe fn colors(dc: HDC, c: HWND) -> isize {
    let id = GetDlgCtrlID(c);
    let bg = match id {
        40..=42 => RAIL,
        5 | 6 | 31 | 50..=56 => PANEL,
        _ => BASE,
    };
    let fg = match id {
        43 | 56 => MINT,
        47 => match text(c).split_whitespace().next() {
            Some("Block") => color(0xff9099),
            Some("Allow") => MINT,
            Some("Disabled") => MUTED,
            _ => INK,
        },
        41 | 42 | 45 | 46 | 48 | 32 | 53..=55 => MUTED,
        50..=52 => STATE.with(|s| {
            let s = s.borrow();
            match s
                .snapshot
                .as_ref()
                .and_then(|snap| snap.profiles.get((id - 50) as usize))
            {
                Some(p) if p.enabled == Some(false) => color(0xff9999),
                Some(p) if p.active => MINT,
                _ => INK,
            }
        }),
        _ => INK,
    };
    SetBkColor(dc, bg);
    SetTextColor(dc, fg);
    brush(dc, bg) as isize
}
pub unsafe fn draw(h: HWND, l: isize) -> isize {
    let d = &*(l as *const NMCUSTOMDRAW);
    let id = d.hdr.idFrom as i32;
    if d.hdr.hwndFrom != ctl(h, id) {
        return 0;
    }
    if id == 30 {
        return match d.dwDrawStage {
            CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as isize,
            CDDS_ITEMPREPAINT => CDRF_NOTIFYSUBITEMDRAW as isize,
            stage if stage == CDDS_ITEMPREPAINT | CDDS_SUBITEM => {
                if d.uItemState & CDIS_SELECTED == 0 {
                    let row = l as *mut NMLVCUSTOMDRAW;
                    (*row).clrTextBk = if d.dwItemSpec.is_multiple_of(2) {
                        color(0x131c26)
                    } else {
                        color(0x101720)
                    };
                    (*row).clrText = STATE.with(|s| {
                        let s = s.borrow();
                        let Some(r) = s
                            .snapshot
                            .as_ref()
                            .and_then(|snap| s.rows.get(d.dwItemSpec).map(|&i| &snap.rules[i]))
                        else {
                            return INK;
                        };
                        match (*row).iSubItem {
                            2 if r.action == "Block" => color(0xff9999),
                            2 if r.action == "Allow" => MINT,
                            _ if r.enabled == Some(false) => MUTED,
                            _ => INK,
                        }
                    });
                }
                0
            }
            _ => 0,
        };
    }
    if !matches!(id,10..=16|20..=25) || d.dwDrawStage != CDDS_PREPAINT {
        return 0;
    }
    let dc = d.hdc;
    let saved = SaveDC(dc);
    let rail = id >= 20 || id == 13;
    let active = STATE.with_borrow(|s| id == 20 + s.view as i32 || (id == 15 && s.advanced));
    let bg = if rail { RAIL } else { BASE };
    let idle = match () {
        _ if id == 10 => primary_fill(d.uItemState & !CDIS_HOT),
        _ if active => ACTIVE,
        _ if d.uItemState & CDIS_SELECTED != 0 => EDGE,
        _ if rail => RAIL,
        _ => PANEL,
    };
    let fill = if d.uItemState & (CDIS_DISABLED | CDIS_SELECTED) != 0 {
        idle
    } else {
        hover_fill(
            d,
            idle,
            if id == 10 {
                primary_fill(CDIS_HOT)
            } else if active {
                color(0x22505a)
            } else {
                color(0x263a4b)
            },
        )
    };
    let fg = if id == 10 && d.uItemState & CDIS_DISABLED == 0 {
        BASE
    } else if active {
        MINT
    } else if d.uItemState & CDIS_DISABLED != 0 {
        MUTED
    } else {
        INK
    };
    FillRect(dc, &d.rc, brush(dc, bg));
    let mut face = d.rc;
    InflateRect(&mut face, -1, -1);
    rounded(
        dc,
        face,
        fill,
        if d.uItemState & CDIS_FOCUS != 0 {
            INK
        } else {
            if rail || id == 10 {
                fill
            } else {
                EDGE
            }
        },
        if rail { 12 } else { 16 },
    );
    if active {
        indicator(dc, d.rc);
    }
    if rail {
        let glyph = match id {
            20 => "\u{e8fd}",
            21 => "\u{e73e}",
            22 => "\u{e896}",
            23 => "\u{e898}",
            24 => "\u{e711}",
            25 => "\u{e738}",
            _ => "\u{e790}",
        };
        label(dc, RECT { left: 12, ..d.rc }, glyph, 3, fg, DT_LEFT);
    }
    label(
        dc,
        RECT {
            left: if rail { 42 } else { 0 },
            ..d.rc
        },
        &text(d.hdr.hwndFrom),
        if id == 10 || active { 2 } else { 0 },
        fg,
        if rail { DT_LEFT } else { DT_CENTER },
    );
    RestoreDC(dc, saved);
    CDRF_SKIPDEFAULT as isize
}
const TABLE_HEADER: u32 = color(0x1b2a37);

unsafe extern "system" fn header(
    list: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if msg == WM_NOTIFY && l != 0 && dark() {
        let hdr = &*(l as *const NMHDR);
        if hdr.code == NM_CUSTOMDRAW
            && hdr.hwndFrom == SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND
        {
            let d = &*(l as *const NMCUSTOMDRAW);
            if d.dwDrawStage == CDDS_PREPAINT {
                if draw_gpu_header(hdr.hwndFrom, d.hdc) {
                    return CDRF_SKIPDEFAULT as isize;
                }
                FillRect(d.hdc, &d.rc, brush(d.hdc, HEADER));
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
                    FillRect(d.hdc, &tail, brush(d.hdc, TABLE_HEADER));
                }
                return CDRF_DODEFAULT as isize;
            }
            if d.dwDrawStage == CDDS_ITEMPREPAINT {
                if let Some((title, fg)) = header_title(d.dwItemSpec) {
                    let save = SaveDC(d.hdc);
                    FillRect(d.hdc, &d.rc, brush(d.hdc, TABLE_HEADER));
                    label(
                        d.hdc,
                        RECT {
                            left: d.rc.left + 6,
                            ..d.rc
                        },
                        &title,
                        2,
                        fg,
                        DT_LEFT,
                    );
                    RestoreDC(d.hdc, save);
                    return CDRF_SKIPDEFAULT as isize;
                }
            }
        }
    }
    DefSubclassProc(list, msg, w, l)
}

fn header_title(idx: usize) -> Option<(String, u32)> {
    let &(name, _) = COLUMNS.get(idx)?;
    let order = STATE.with(|s| s.try_borrow().ok().and_then(|s| s.order));
    let arrow = match order {
        Some((i, true)) if i == idx => " ↓",
        Some((i, false)) if i == idx => " ↑",
        _ => "",
    };

    Some((
        format!("{name}{arrow}"),
        if arrow.is_empty() {
            color(0xc8deeb)
        } else {
            MINT
        },
    ))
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
    if count != COLUMNS.len() as isize {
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
