//! Native window shared only by the service, endpoint and resource snapshots.
use super::{
    details, field, in_view, matches_query, snapshot, HEADERS, HEADING, LIST_NAME, SEARCH, TIP,
    TITLE, VIEWER, VIEWS,
};
#[path = "native.rs"]
mod native;
#[path = "theme.rs"]
#[allow(dead_code)]
mod theme;
unsafe fn palette(h: HWND) {
    theme::apply_palette(h, GetDlgItem(h, 13), GetDlgItem(h, 30));
}
pub use native::desk;
use native::*;
use serde_json::Value;
use std::{
    cell::RefCell,
    sync::mpsc::{channel, Receiver, TryRecvError},
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

type ResultSet = std::io::Result<Vec<Value>>;
#[derive(Default)]
struct View {
    active: usize,
    all: Vec<Value>,
    visible: Vec<usize>,
    pending: Option<Receiver<ResultSet>>,
    ticket: bool,
    err: Option<String>,
}
thread_local! {static VIEW:RefCell<View>=RefCell::default();}
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .collect()
}
pub fn run() -> std::io::Result<()> {
    unsafe { run_native(TITLE, Some(proc), shortcut) }
}
unsafe fn shortcut(h: HWND, m: &MSG) -> bool {
    match m.wParam as u16 {
        VK_F1=>key_guide(h,&format!("Ctrl+F    Focus search\r\nEnter    Move from search to results\r\nEsc    Clear the search text and keep the view\r\nF5    Refresh the snapshot\r\n\r\nView counts follow the search text. Clear resets both.\r\n\r\n{TIP}")),
        VK_ESCAPE if m.hwnd==GetDlgItem(h,5)=>set(m.hwnd,""),
        VK_RETURN if m.hwnd==GetDlgItem(h,5)=>{
            if VIEW.with_borrow(|v| !v.visible.is_empty()){SetFocus(GetDlgItem(h,30));}
        }
        VK_F5 => load(h),
        70 if GetKeyState(VK_CONTROL as i32) < 0 => {
            let edit = GetDlgItem(h, 5);
            SetFocus(edit);
            SendMessageW(edit, EM_SETSEL, 0, -1);
        }
        _ => return false,
    }
    true
}
unsafe fn load(h: HWND) {
    if VIEW.with_borrow(|v| v.pending.is_some()) {
        return;
    }
    let (tx, rx) = channel();
    VIEW.with_borrow_mut(|v| {
        *v = View {
            active: v.active,
            pending: Some(rx),
            ..View::default()
        }
    });
    filter(h);
    // Keep a failed timer or thread allocation from leaving refresh disabled.
    let timer = SetTimer(h, 1, 80, None);
    if timer == 0
        || std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(snapshot());
            })
            .is_err()
    {
        if timer != 0 {
            KillTimer(h, 1);
        }
        VIEW.with_borrow_mut(|v| {
            v.pending = None;
            v.err = Some("Cannot start snapshot. Press F5 to retry.".into());
        });
        filter(h);
    }
}
unsafe fn show(h: HWND) {
    let i = SendMessageW(
        GetDlgItem(h, 30),
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ) as usize;
    let status = VIEW.with_borrow(|v| {
        v.visible
            .get(i)
            .and_then(|k| v.all[*k]["state"].as_str())
            .map(str::to_owned)
    });
    let caption = status
        .as_ref()
        .map(|s| format!("Selection details    /    {s}"))
        .unwrap_or_default();
    let (draft, msg) = VIEW.with_borrow(|v| {
        (
            v.ticket,
            v.visible
                .get(i)
                .map(|&k| details(&v.all[k], v.ticket))
                .unwrap_or_default(),
        )
    });
    set(
        GetDlgItem(h, 12),
        if draft {
            "Show details"
        } else {
            "Ticket draft"
        },
    );
    EnableWindow(GetDlgItem(h, 12), (!msg.is_empty()).into());
    set(
        GetDlgItem(h, 33),
        if draft {
            "Draft selected    •    Ctrl+C to copy"
        } else if msg.is_empty() {
            "No selection"
        } else {
            &caption
        },
    );
    set(GetDlgItem(h, 31), &msg);
    if draft {
        SendMessageW(GetDlgItem(h, 31), EM_SETSEL, 0, -1);
    }
}
// Rank only visible processes. Missing counters cannot win a comparison.
pub(super) fn leaders(rows: &[Value], visible: &[usize]) -> [(String, String); 3] {
    ["CPU", "RAM", "I/O"].map(|metric| {
        let value = |r: &Value| match metric {
            "CPU" => r["cpu_percent"].as_f64(),
            "RAM" => r["working_set_bytes"].as_f64(),
            _ => Some(r["read_bytes_per_sec"].as_f64()? + r["write_bytes_per_sec"].as_f64()?),
        };
        let best = visible
            .iter()
            .filter_map(|&i| value(&rows[i]).map(|n| (n, i)))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        let Some((n, i)) = best else {
            return (format!("Top {metric}    —"), "Unavailable".into());
        };
        if n == 0.0 {
            return (format!("Top {metric}    0"), "No positive reading".into());
        }
        let r = &rows[i];
        let amount = match metric {
            "CPU" => format!("{}%", field(r, 2)),
            "RAM" => format!("{} MiB", field(r, 3)),
            _ if n < 10.24 => "<0.01 KiB/s".into(),
            _ => format!("{:.2} KiB/s", n / 1024.),
        };
        (
            format!("Top {metric}    {amount}"),
            format!("{}   ·   {}", field(r, 1), field(r, 0)),
        )
    })
}

unsafe fn fit_overview(h: HWND) {
    if VIEWER != desk::RESOURCE || desk::advanced() {
        return;
    }
    let list = GetDlgItem(h, 30);
    let mut rect = zeroed();
    GetClientRect(list, &mut rect);
    let width = rect.right - 2;
    if width < 600 {
        return;
    }
    let extra = width - 600;
    let pid = 72 + extra / 10;
    let cpu = 78 + extra / 8;
    let ram = 98 + extra / 6;
    let state = 120 + extra / 6;
    for (i, size) in [
        (0, width - pid - cpu - ram - state),
        (1, pid),
        (2, cpu),
        (3, ram),
        (7, state),
    ] {
        SendMessageW(list, LVM_SETCOLUMNWIDTH, i, size as isize);
    }
}

unsafe fn filter(h: HWND) {
    let query = text(GetDlgItem(h, 5)).to_lowercase();
    let (count, msg, counts, active) = VIEW.with_borrow_mut(|v| {
        v.ticket = false;
        let mut counts = [0usize; 4];
        v.visible.clear();
        for (index, row) in v.all.iter().enumerate() {
            if !query.trim().is_empty() && !matches_query(row, &query) {
                continue;
            }
            for (i, n) in counts.iter_mut().enumerate() {
                if in_view(row, i) {
                    *n += 1
                }
            }
            if in_view(row, v.active) {
                v.visible.push(index)
            }
        }
        if VIEWER == desk::RESOURCE && v.active == 3 {
            v.visible
                .sort_unstable_by_key(|&i| v.all[i]["tree_order"].as_u64());
        }
        let n = v.visible.len();
        let msg = v.err.clone().unwrap_or_else(|| {
            if v.pending.is_some() {
                "Reading local snapshot…".into()
            } else if v.all.is_empty() {
                "No visible rows. Press F5 to check again.".into()
            } else if counts[0] == 0 {
                "No matches. Check the search text or press Clear to start over.".into()
            } else if n == 0 {
                format!(
                    "Nothing in this view. Choose All to see {} matching rows.",
                    counts[0]
                )
            } else {
                format!(
                    "{n} of {} {}    •    Read only    •    F5 refresh    •    F1 help",
                    v.all.len(),
                    LIST_NAME
                )
            }
        });
        (n, msg, counts, v.active)
    });
    for (i, label) in VIEWS.iter().enumerate() {
        let button = GetDlgItem(h, 40 + i as i32);
        set(button, &format!("{}    {}", label, counts[i]));
        SendMessageW(button, BM_SETCHECK, usize::from(i == active), 0);
    }
    set(GetDlgItem(h, 32), &msg);
    if VIEWER == desk::RESOURCE {
        let summary = VIEW.with_borrow(|v| leaders(&v.all, &v.visible));
        for (i, (title, name)) in summary.iter().enumerate() {
            for (id, label) in [(60, title), (63, name)] {
                set(
                    GetDlgItem(h, id + i as i32),
                    if count == 0 { "" } else { label },
                );
            }
        }
    }
    let list = GetDlgItem(h, 30);
    SendMessageW(list, LVM_SETITEMCOUNT, 0, 0);
    SendMessageW(list, LVM_SETITEMCOUNT, count, 0);
    if count > 0 {
        let flags = LVIS_SELECTED | LVIS_FOCUSED;
        let item = LVITEMW {
            stateMask: flags,
            state: flags,
            ..zeroed()
        };
        SendMessageW(list, LVM_SETITEMSTATE, 0, &item as *const _ as isize);
        SendMessageW(list, LVM_ENSUREVISIBLE, 0, 0);
    }
    show(h);
}
// All HWND operations run on the UI thread. Never hold a View borrow across a message send.

unsafe fn link_hint(h: HWND) -> desk::Hint {
    let idx = desk::selected(h);
    VIEW.with_borrow(|v| {
        let Some(row) = v.visible.get(idx).and_then(|i| v.all.get(*i)) else {
            return desk::Hint::default();
        };
        desk::Hint {
            pid: row["pid"].as_u64().and_then(|p| u32::try_from(p).ok()),
            port: row["local_port"]
                .as_u64()
                .and_then(|p| u16::try_from(p).ok()),
            term: row["name"]
                .as_str()
                .or(row["process"].as_str())
                .unwrap_or_default()
                .to_owned(),
        }
    })
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if let Some(result) = desk::handle(h, m, w, l, VIEWER, theme::dark(), link_hint) {
        return result;
    }
    match m {
        desk::VIEW_CHANGED => {
            fit_overview(h);
            show(h);
            0
        }
        WM_CREATE => {
            child(h, 1, "STATIC", HEADING, 0, [0; 4]);
            child(h, 4, "STATIC", SEARCH, 0, [0; 4]);
            let edit = child(
                h,
                5,
                "EDIT",
                "",
                WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                [0; 4],
            );
            SendMessageW(edit, EM_SETLIMITTEXT, 240, 0);
            for (id, label) in [(6, "Clear"), (7, "Refresh"), (12, "Ticket draft")] {
                child(h, id, "BUTTON", label, WS_TABSTOP, [0; 4]);
            }
            for (i, name) in VIEWS.iter().enumerate() {
                child(
                    h,
                    40 + i,
                    "BUTTON",
                    name,
                    WS_TABSTOP | (BS_CHECKBOX | BS_PUSHLIKE) as u32,
                    [0; 4],
                );
            }
            child(h, 33, "STATIC", "Selection details", 0, [0; 4]);
            child(h, 32, "STATIC", "", 0, [0; 4]);
            native_table(h, LIST_NAME, 30, HEADERS, [0; 4]);
            child(
                h,
                31,
                "EDIT",
                "",
                WS_TABSTOP | WS_VSCROLL | WS_BORDER | (ES_MULTILINE | ES_READONLY) as u32,
                [0; 4],
            );
            child(h, 2, "STATIC", "Made by Ron Kozach", 0, [0; 4]);
            child(h, 13, "BUTTON", "System colors", WS_TABSTOP, [0; 4]);
            let fonts = theme::init_fonts();
            if VIEWER == desk::RESOURCE {
                for id in 60..66 {
                    // SS_ENDELLIPSIS and SS_NOPREFIX keep long names and ampersands safe.
                    let ctl = child(h, id, "STATIC", "", 0x4000 | 0x80, [0; 4]);
                    SendMessageW(
                        ctl,
                        WM_SETFONT,
                        fonts[if id < 63 { 2 } else { 0 }] as usize,
                        1,
                    );
                }
            }
            for id in [1, 2, 4, 5, 6, 7, 12, 13, 30, 31, 32, 33, 40, 41, 42, 43] {
                let font = match id {
                    1 => 4,
                    2 | 4 | 32 | 33 | 40..=43 => 2,
                    _ => 0,
                };
                SendMessageW(GetDlgItem(h, id), WM_SETFONT, fonts[font] as usize, 1);
            }
            palette(h);
            load(h);
            0
        }
        WM_GETMINMAXINFO => {
            (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 836, y: 570 };
            0
        }
        WM_SIZE => {
            let width = (l as i32 & 65535) - 40 - desk::RAIL;
            let bottom = (l as i32 >> 16) - 18;
            for i in 0..4 {
                let col = (width + 6) / 4;
                MoveWindow(
                    GetDlgItem(h, 40 + i),
                    20 + desk::RAIL + i * col,
                    104,
                    (col - 6).max(1),
                    33,
                    1,
                );
            }
            let top = if VIEWER == desk::RESOURCE {
                for i in 0..3 {
                    let x = i * (width + 6) / 3;
                    for (id, y) in [(60, 169), (63, 191)] {
                        MoveWindow(
                            GetDlgItem(h, id + i),
                            20 + desk::RAIL + x,
                            y,
                            (width / 3 - 4).max(1),
                            22,
                            1,
                        );
                    }
                }
                220
            } else {
                169
            };
            let y = desk::split(h, 20 + desk::RAIL, width, top, bottom - 187, bottom);
            for (id, x, y, cx, cy) in [
                (1, 20, 12, width - 340, 26),
                (2, width - 310, 16, 166, 22),
                (13, width - 130, 8, 150, 30),
                (4, 20, 44, width, 20),
                (5, 20, 67, width - 216, 29),
                (6, width - 187, 66, 94, 31),
                (7, width - 84, 66, 104, 31),
                (32, 20, 145, width, 22),
                (30, 20, top, width, y - top),
                (33, 20, y + 16, width - 170, 23),
                (12, width - 130, y + 10, 150, 30),
                (31, 20, y + 48, width, bottom - y - 48),
            ] {
                MoveWindow(
                    GetDlgItem(h, id),
                    x + desk::RAIL,
                    y,
                    cx.max(1),
                    cy.max(1),
                    1,
                );
            }
            fit_overview(h);
            0
        }
        WM_TIMER => {
            let result = VIEW.with_borrow(|v| v.pending.as_ref().map(Receiver::try_recv));
            match result {
                None | Some(Err(TryRecvError::Empty)) => return 0,
                _ => {}
            }
            KillTimer(h, 1);
            VIEW.with_borrow_mut(|v| {
                v.pending = None;
                match result {
                    Some(Ok(Ok(rows))) => v.all = rows,
                    Some(Ok(Err(e))) => v.err = Some(format!("Snapshot failed: {e}")),
                    _ => v.err = Some("Collector stopped. Press F5 to retry.".into()),
                }
            });
            filter(h);
            0
        }
        WM_COMMAND => {
            match w & 65535 {
                5 if w >> 16 == EN_CHANGE as usize => filter(h),
                6 => {
                    VIEW.with_borrow_mut(|v| v.active = 0);
                    let edit = GetDlgItem(h, 5);
                    if text(edit).is_empty() {
                        filter(h)
                    } else {
                        set(edit, "")
                    }
                    SetFocus(edit);
                }
                id @ 40..=43 if w >> 16 == 0 => {
                    VIEW.with_borrow_mut(|v| v.active = id - 40);
                    filter(h);
                }
                7 => load(h),
                13 => {
                    theme::PREFER_DARK.set(!theme::PREFER_DARK.get());
                    palette(h);
                }
                12 => {
                    let draft = VIEW.with_borrow_mut(|v| {
                        v.ticket = !v.ticket;
                        v.ticket
                    });
                    show(h);
                    if draft {
                        SetFocus(GetDlgItem(h, 31));
                    }
                }
                _ => {}
            }
            0
        }
        WM_NOTIFY
            if l != 0
                && theme::dark()
                && (*(l as *const NMHDR)).code == NM_CUSTOMDRAW
                && matches!((*(l as *const NMHDR)).idFrom, 6 | 7 | 12 | 13 | 40..=43) =>
        {
            // Preserve the native button's focus, keyboard and accessibility behavior.
            let d = &*(l as *const NMCUSTOMDRAW);
            if d.dwDrawStage != CDDS_PREPAINT {
                return CDRF_DODEFAULT as isize;
            }
            let button = d.hdr.hwndFrom;
            let checked = SendMessageW(button, BM_GETCHECK, 0, 0) != 0;
            let hot = d.uItemState & (CDIS_HOT | CDIS_SELECTED) != 0;
            let focus = GetFocus() == button;
            let (bg, edge, fg) = if IsWindowEnabled(button) == 0 {
                (theme::RAIL, theme::EDGE, theme::MUTED)
            } else if checked {
                (theme::color(0x193b40), theme::MINT, theme::MINT)
            } else if hot {
                (theme::EDGE, theme::MUTED, theme::INK)
            } else {
                (theme::PANEL, theme::EDGE, theme::INK)
            };
            FillRect(d.hdc, &d.rc, theme::brush(d.hdc, theme::BASE));
            theme::rounded(d.hdc, d.rc, bg, if focus { theme::INK } else { edge }, 8);
            theme::label(d.hdc, d.rc, &text(button), 2, fg, DT_CENTER);
            if focus {
                let mut r = d.rc;
                InflateRect(&mut r, -3, -3);
                DrawFocusRect(d.hdc, &r);
            }
            CDRF_SKIPDEFAULT as isize
        }
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).idFrom == 30 => {
            match (*(l as *const NMHDR)).code {
                NM_CUSTOMDRAW if theme::dark() => {
                    let d = &*(l as *const NMCUSTOMDRAW);
                    match d.dwDrawStage {
                        CDDS_PREPAINT => return CDRF_NOTIFYITEMDRAW as isize,
                        CDDS_ITEMPREPAINT => return CDRF_NOTIFYSUBITEMDRAW as isize,
                        stage if stage == CDDS_ITEMPREPAINT | CDDS_SUBITEM => {
                            let row = l as *mut NMLVCUSTOMDRAW;
                            if VIEWER == desk::RESOURCE && d.uItemState & CDIS_SELECTED == 0 {
                                (*row).clrTextBk = if d.dwItemSpec.is_multiple_of(2) {
                                    theme::BASE
                                } else {
                                    theme::RAIL
                                };
                                (*row).clrText = match (*row).iSubItem {
                                    2 => theme::MINT,
                                    1 | 6 | 7 => theme::MUTED,
                                    _ => theme::INK,
                                };
                                return CDRF_DODEFAULT as isize;
                            }
                            let column = match VIEWER {
                                desk::NETWORK => 2,
                                desk::SERVICE => 1,
                                _ => -1,
                            };
                            if (*row).iSubItem == column && d.uItemState & CDIS_SELECTED == 0 {
                                (*row).clrText = VIEW.with_borrow(|v| {
                                    match v
                                        .visible
                                        .get(d.dwItemSpec)
                                        .and_then(|i| v.all[*i]["state"].as_str())
                                    {
                                        Some("Established" | "Running") => theme::MINT,
                                        Some("Listen" | "Bound") => theme::color(0x99c5ff),
                                        Some(
                                            "Stopped" | "CloseWait" | "SynSent" | "Start Pending"
                                            | "Stop Pending",
                                        ) => theme::color(0xffc575),
                                        Some("TimeWait" | "Closed") => theme::MUTED,
                                        _ => theme::INK,
                                    }
                                });
                            } else {
                                (*row).clrText = theme::INK;
                            }
                        }
                        _ => {}
                    }
                }
                LVN_GETDISPINFOW => {
                    let item = &(*(l as *const NMLVDISPINFOW)).item;
                    VIEW.with_borrow(|v| {
                        if let Some(&k) = v.visible.get(item.iItem as usize) {
                            let mut label = field(&v.all[k], item.iSubItem as usize);
                            if VIEWER == desk::RESOURCE && v.active == 3 && item.iSubItem == 0 {
                                let depth = v.all[k]["depth"].as_u64().unwrap_or(0).min(12);
                                if depth > 0 {
                                    label = format!("{}↳ {label}", "  ".repeat(depth as usize));
                                }
                            }
                            fill(item, &label);
                        }
                    });
                }
                LVN_ITEMCHANGED => show(h),
                _ => {}
            }
            0
        }
        WM_SETTINGCHANGE => {
            palette(h);
            0
        }
        WM_ERASEBKGND if theme::dark() => {
            let mut rect = zeroed();
            GetClientRect(h, &mut rect);
            FillRect(w as HDC, &rect, theme::brush(w as HDC, theme::BASE));
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC if theme::dark() => {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as HWND);
            let bg = if matches!(id, 5 | 31 | 60..=65) {
                theme::PANEL
            } else {
                theme::BASE
            };
            SetTextColor(
                dc,
                match id {
                    33 => VIEW.with_borrow(|v| {
                        let i = desk::selected(h);
                        match v.visible.get(i).and_then(|k| v.all[*k]["state"].as_str()) {
                            Some("Listen" | "Bound") => theme::color(0x99c5ff),
                            Some("Established" | "Running") => theme::MINT,
                            Some(
                                "Stopped" | "CloseWait" | "SynSent" | "Start Pending"
                                | "Stop Pending",
                            ) => theme::color(0xffc575),
                            _ => theme::INK,
                        }
                    }),
                    1 | 60..=62 => theme::MINT,
                    2 | 32 => theme::MUTED,
                    _ => theme::INK,
                },
            );
            SetBkColor(dc, bg);
            theme::brush(dc, bg) as isize
        }
        WM_DESTROY => {
            theme::cleanup();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
