use super::*;
#[path = "../../src/theme.rs"]
mod theme;
pub use theme::*;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

const LEFT: i32 = 220;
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
        .chain(10..=13)
        .chain(20..=25)
        .chain(30..=33)
        .chain(40..=48)
        .chain(50..=55)
    {
        let f = match id {
            44 => 1,
            40 => 4,
            41..=43 => 5,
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
    if width >= 1100 {
        46
    } else {
        66
    }
}

pub unsafe fn layout(h: HWND, w: i32, height: i32) {
    let right = w - desk::RAIL - 24;
    let width = right - LEFT;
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
    place(43, LEFT, 13, width, 18);
    place(44, LEFT, 33, width - 158, 38);
    place(10, right - 142, 31, 142, 40);
    let card = (width - 20) / 3;
    let profiles = profile_height(width);
    for i in 0..3 {
        let l = LEFT + i * (card + 10) + 10;
        if profiles == 46 {
            place(50 + i, l, 94, card - 184, 22);
            place(53 + i, l + card - 180, 94, 160, 22);
        } else {
            place(50 + i, l, 91, card - 20, 21);
            place(53 + i, l, 114, card - 20, 22);
        }
    }
    let filters = 82 + profiles + 13;
    let port = if width < 720 { 116 } else { 144 };
    let port_x = right - 106 - port;
    place(45, LEFT, filters, port_x - LEFT - 12, 20);
    place(46, port_x, filters, port, 20);
    place(5, LEFT, filters + 23, port_x - LEFT - 12, 32);
    place(6, port_x, filters + 23, port, 32);
    place(11, right - 94, filters + 23, 94, 32);
    let table = filters + 98;
    let heading = if width < 720 { 156 } else { 192 };
    place(33, LEFT, table - 28, heading, 22);
    place(32, LEFT + heading + 8, table - 28, width - heading - 8, 22);
    let bottom = height - 43;
    let split = table + (bottom - table - 50) * 57 / 100;
    let split = desk::split(h, LEFT + desk::RAIL, width, table, split, bottom);
    place(30, LEFT, table, width, split - table);
    place(47, LEFT, split + 18, width - 144, 23);
    place(12, right - 132, split + 12, 132, 31);
    place(31, LEFT, split + 50, width, bottom - split - 50);
    place(48, LEFT, height - 32, width, 25);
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
    FillRect(dc, &RECT { right: 194, ..r }, brush(dc, RAIL));
    let card = (r.right - 24 - LEFT - 20) / 3;
    for i in 0..3 {
        let left = LEFT + (card + 10) * i;
        rounded(
            dc,
            RECT {
                left,
                top: 82,
                right: left + card,
                bottom: 82 + profile_height(r.right - 24 - LEFT),
            },
            PANEL,
            EDGE,
            14,
        );
    }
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
    RestoreDC(dc, saved);
}
pub unsafe fn colors(dc: HDC, c: HWND) -> isize {
    let id = GetDlgCtrlID(c);
    let bg = match id {
        40..=42 => RAIL,
        5 | 6 | 31 | 50..=55 => PANEL,
        _ => BASE,
    };
    let fg = match id {
        43 => MINT,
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
                        PANEL
                    } else {
                        RAIL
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
    if !matches!(id,10..=13|20..=25) || d.dwDrawStage != CDDS_PREPAINT {
        return 0;
    }
    let dc = d.hdc;
    let saved = SaveDC(dc);
    let rail = id >= 20 || id == 13;
    let active = id == 20 + STATE.with(|s| s.borrow().view as i32);
    let bg = if rail { RAIL } else { BASE };
    let hot = d.uItemState & (CDIS_HOT | CDIS_SELECTED) != 0;
    let fill = match () {
        _ if id == 10 => primary_fill(d.uItemState),
        _ if active => ACTIVE,
        _ if hot => EDGE,
        _ if rail => RAIL,
        _ => PANEL,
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
    rounded(
        dc,
        d.rc,
        fill,
        if d.uItemState & CDIS_FOCUS != 0 {
            INK
        } else {
            fill
        },
        8,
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
                FillRect(d.hdc, &d.rc, brush(d.hdc, HEADER));
                return CDRF_NOTIFYITEMDRAW as isize;
            }
            if d.dwDrawStage == CDDS_ITEMPREPAINT {
                if let Some(&(name, _)) = COLUMNS.get(d.dwItemSpec) {
                    let order = STATE.with(|s| s.borrow().order);
                    let arrow = match order {
                        Some((i, true)) if i == d.dwItemSpec => " ↓",
                        Some((i, false)) if i == d.dwItemSpec => " ↑",
                        _ => "",
                    };
                    let save = SaveDC(d.hdc);
                    FillRect(d.hdc, &d.rc, brush(d.hdc, HEADER));
                    label(
                        d.hdc,
                        RECT {
                            left: d.rc.left + 6,
                            ..d.rc
                        },
                        &format!("{name}{arrow}"),
                        2,
                        if arrow.is_empty() { INK } else { MINT },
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
