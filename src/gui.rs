#![windows_subsystem = "windows"]
#[path = "gui/actions.rs"]
mod actions;
mod event;
mod export;
mod local;
#[path = "gui/win.rs"]
mod win;
#[path = "gui/worker.rs"]
mod worker;
use event::{summary, utc, Result};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::{self, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc,
    },
};
use win::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use worker::*;
type Rows = VecDeque<(Arc<Value>, usize)>;
#[derive(Default)]
struct State {
    rows: Rows,
    frozen: Option<Rows>,
    bytes: usize,
    dropped: usize,
    live: bool,
    paused: bool,
    local: bool,
    job: Option<Receiver<Update>>,
    stop: Arc<AtomicBool>,
    more: Arc<AtomicBool>,
    closing: bool,
    source: String,
    sort: Option<(usize, bool)>,
    notice: String,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
const LIST: i32 = 30;
const DETAIL: i32 = 31;
const STATUS: i32 = 32;
const FIELDS: [&str; 6] = [
    "utc",
    "level",
    "event_id",
    "provider",
    "record_id",
    "channel",
];
fn cell(row: &Value, col: usize, local: bool) -> String {
    let key = if col == 0 && local {
        "local"
    } else {
        FIELDS[col]
    };
    match &row[key] {
        Value::String(s) => s.clone(),
        Value::Null => "—".into(),
        v => v.to_string(),
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_CREATE => {
            if SetTimer(h, 1, 15, None) == 0 {
                return -1;
            }
            controls(h);
            0
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(l as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 660, y: 580 };
            0
        }
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            let width = (l & 65535) as i32 - 24;
            let height = (l >> 16) as i32;
            let split = (height * 7 / 10).max(315);
            let usable = width - 32;
            let mut x = 12;
            for (id, span) in [(1, 30), (2, 10), (3, 8), (4, 23), (5, 29)] {
                let size = usable * span / 100;
                MoveWindow(ctl(h, 100 + id), x, 10, size, 17, 1);
                MoveWindow(ctl(h, id), x, 29, size, if id == 1 { 350 } else { 24 }, 1);
                x += size + 8;
            }
            for id in 6..=7 {
                let x = 12 + (id - 6) * (width + 8) / 2;
                MoveWindow(ctl(h, 100 + id), x, 65, 68, 20, 1);
                MoveWindow(ctl(h, id), x + 70, 61, (width - 8) / 2 - 70, 24, 1);
            }
            for id in 10..20 {
                let size = (width + 8) / 5;
                MoveWindow(
                    ctl(h, id),
                    12 + (id - 10) % 5 * size,
                    94 + (id - 10) / 5 * 34,
                    size - 8,
                    28,
                    1,
                );
            }
            MoveWindow(ctl(h, 120), 12, 198, 100, 18, 1);
            MoveWindow(ctl(h, LIST), 12, 216, width, split - 221, 1);
            MoveWindow(ctl(h, 121), 12, split, 450, 20, 1);
            MoveWindow(
                ctl(h, DETAIL),
                12,
                split + 21,
                width,
                height - split - 33,
                1,
            );
            MoveWindow(ctl(h, STATUS), 12, 163, width, 34, 1);
            0
        }
        WM_COMMAND if l == 0 && w == 2 => {
            actions::action(h, 13);
            0
        }
        WM_COMMAND if w >> 16 == 0 && (10..=19).contains(&w) => {
            actions::action(h, w as i32);
            0
        }
        WM_TIMER => {
            actions::tick(h);
            0
        }
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).idFrom == LIST as usize => {
            match (*(l as *const NMHDR)).code {
                LVN_GETDISPINFOW => {
                    let item = &(*(l as *const NMLVDISPINFOW)).item;
                    STATE.with(|s| {
                        if let Ok(s) = s.try_borrow() {
                            if let Some((row, _)) = s
                                .frozen
                                .as_ref()
                                .unwrap_or(&s.rows)
                                .get(item.iItem as usize)
                            {
                                if (0..6).contains(&item.iSubItem) {
                                    fill(item, &cell(row, item.iSubItem as usize, s.local))
                                }
                            }
                        }
                    });
                }
                LVN_COLUMNCLICK => actions::sort(h, (*(l as *const NMLISTVIEW)).iSubItem as usize),
                LVN_ITEMCHANGED => details(h),
                _ => (),
            }
            0
        }
        WM_CLOSE => {
            let wait = STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.closing = true;
                s.stop.store(true, Ordering::Release);
                s.job.is_some()
            });
            if !wait {
                DestroyWindow(h);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
fn main() -> io::Result<()> {
    // SAFETY: window class and all UI state live on this thread until WM_DESTROY.
    unsafe { run("Event Viewer • Local beta", Some(proc)) }
}
fn push(s: &mut State, row: Value, size: usize) {
    s.bytes += size;
    s.rows.push_back((Arc::new(row), size));
    while s.live && (s.rows.len() > 10000 || s.bytes > 32 * 1024 * 1024) {
        if let Some((_, n)) = s.rows.pop_front() {
            s.bytes -= n;
            s.dropped += 1
        }
    }
}
fn launch(s: &mut State, f: impl FnOnce(&Task) -> Result<String> + Send + 'static) {
    let (tx, rx) = sync_channel(16);
    s.job = Some(rx);
    s.stop = Arc::default();
    s.more = Arc::default();
    let task = Task {
        tx,
        stop: s.stop.clone(),
        more: s.more.clone(),
    };
    std::thread::spawn(move || {
        let message = f(&task).unwrap_or_else(|e| format!("Incomplete • {e}"));
        let _ = task.tx.send(Update::Done(message));
    });
}
// All HWND operations are confined to the message loop. Windows copies control
// strings synchronously. Callback pointers are used only during WM_NOTIFY.
unsafe fn ctl(h: HWND, id: i32) -> HWND {
    GetDlgItem(h, id)
}
unsafe fn field(h: HWND, id: i32) -> String {
    text(ctl(h, id)).trim().into()
}
unsafe fn selected(h: HWND) -> usize {
    SendMessageW(
        ctl(h, LIST),
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ) as usize
}
unsafe fn details(h: HWND) {
    let index = selected(h);
    let info = STATE.with(|state| {
        if let Ok(s) = state.try_borrow() {
            let info = if let Some((r, _)) = s.frozen.as_ref().unwrap_or(&s.rows).get(index) {
                let msg = r["message"]
                    .as_str()
                    .or(r["message_error"].as_str())
                    .unwrap_or("Live summary • reopen history for message and XML");
                format!(
                    "{}   •   ID {}   •   Record {}   •   {}\r\n{}\r\n\r\n{}",
                    cell(r, 3, false),
                    cell(r, 2, false),
                    cell(r, 4, false),
                    cell(r, 0, s.local),
                    msg,
                    r["xml"].as_str().unwrap_or("")
                )
            } else {
                "Select a row to inspect its message and XML.".into()
            };
            // Some publisher strings include a trailing NUL before our XML.
            return Some(info);
        }
        None
    });
    if let Some(info) = info {
        set(ctl(h, DETAIL), &info.replace('\0', "␀"));
    }
}
unsafe fn refresh(h: HWND, reset: bool) {
    let list = ctl(h, LIST);
    if reset {
        let mut item: LVITEMW = zeroed();
        item.stateMask = LVIS_SELECTED | LVIS_FOCUSED;
        SendMessageW(list, LVM_SETITEMSTATE, usize::MAX, &item as *const _ as _);
    }
    let n = STATE.with(|s| s.borrow().rows.len());
    SendMessageW(list, LVM_SETITEMCOUNT, n, 0);
    InvalidateRect(list, null(), 0);
    if reset {
        details(h)
    }
}
unsafe fn pick(h: HWND, save: bool) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let filter = wide(if save {
        "JSON Lines\0*.jsonl\0CSV\0*.csv\0"
    } else {
        "Event archive\0*.evtx\0"
    });
    let mut dlg: OPENFILENAMEW = zeroed();
    dlg.lStructSize = std::mem::size_of_val(&dlg) as u32;
    dlg.hwndOwner = h;
    dlg.lpstrFile = buf.as_mut_ptr();
    dlg.nMaxFile = buf.len() as u32;
    dlg.lpstrFilter = filter.as_ptr();
    dlg.Flags = OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | OFN_DONTADDTORECENT
        | OFN_NOTESTFILECREATE
        | if save { 0 } else { OFN_FILEMUSTEXIST };
    let ok = if save {
        GetSaveFileNameW(&mut dlg)
    } else {
        GetOpenFileNameW(&mut dlg)
    };
    if ok == 0 {
        return None;
    }
    let mut path = String::from_utf16(&buf[..buf.iter().position(|c| *c == 0)?]).ok()?;
    if save && !path.ends_with(".csv") && !path.ends_with(".jsonl") {
        path.push_str(if dlg.nFilterIndex == 2 {
            ".csv"
        } else {
            ".jsonl"
        })
    }
    Some(path)
}
unsafe fn controls(h: HWND) {
    let tab = WS_TABSTOP;
    for (id, label, x, width) in [
        (1, "&Channel or local EVTX", 12, 325),
        (2, "Event &ID", 348, 85),
        (3, "&Level", 444, 65),
        (4, "&Provider", 520, 224),
        (5, "&Search XML + messages", 755, 316),
    ] {
        child(h, 100 + id, "STATIC", label, 0, [x, 10, width, 17]);
        child(
            h,
            id,
            if id == 1 { "COMBOBOX" } else { "EDIT" },
            "",
            tab | if id == 1 {
                CBS_DROPDOWN as u32 | WS_VSCROLL | CBS_AUTOHSCROLL as u32
            } else {
                WS_BORDER | ES_AUTOHSCROLL as u32
            },
            [x, 29, width, if id == 1 { 350 } else { 24 }],
        );
    }
    set(ctl(h, 1), "Application");
    for (id, label, x) in [(6, "&From UTC", 12), (7, "&To UTC", 313)] {
        child(h, 100 + id, "STATIC", label, 0, [x, 65, 68, 20]);
        child(
            h,
            id,
            "EDIT",
            "",
            WS_BORDER | tab | ES_AUTOHSCROLL as u32,
            [x + 70, 61, 218, 24],
        );
    }
    for (id, label, x, y, width) in [
        (10, "&Open EVTX…", 615, 59, 115),
        (11, "&Run query", 740, 59, 105),
        (12, "&Next 500", 855, 59, 100),
        (13, "Cancel", 965, 59, 105),
        (14, "Live tail", 12, 96, 94),
        (15, "Pause", 116, 96, 92),
        (16, "Clear filters", 218, 96, 110),
        (17, "Local time", 338, 96, 105),
        (18, "Export selection…", 718, 96, 160),
        (19, "Export loaded…", 888, 96, 182),
    ] {
        child(h, id, "BUTTON", label, tab, [x, y, width, 29]);
    }
    child(
        h,
        STATUS as usize,
        "STATIC",
        "Loading channels…",
        0,
        [12, 136, 1058, 22],
    );
    child(h, 120, "STATIC", "&Events", 0, [12, 160, 100, 18]);
    table(
        h,
        LIST as usize,
        &[
            ("Time", 246),
            ("Level", 60),
            ("Event ID", 76),
            ("Provider", 268),
            ("Record", 100),
            ("Channel", 295),
        ],
        [12, 180, 1058, 300],
    );
    child(
        h,
        121,
        "STATIC",
        "&Details • message and raw XML",
        0,
        [12, 490, 420, 20],
    );
    child(
        h,
        DETAIL as usize,
        "EDIT",
        "",
        WS_TABSTOP | WS_BORDER | WS_VSCROLL | ES_READONLY as u32 | ES_MULTILINE as u32,
        [12, 510, 1058, 175],
    );
    SendMessageW(ctl(h, DETAIL), EM_SETLIMITTEXT, 8 * 1024 * 1024, 0);
    set(
        ctl(h, 6),
        &event::whole_seconds(time::OffsetDateTime::now_utc() - time::Duration::hours(24))
            .unwrap_or_default(),
    );
    STATE.with(|s|launch(&mut s.borrow_mut(),|task|{
 let mut names=vec![];
 local::channels(|name|{names.push(name);Ok(())})?;
 let n=names.len();task.tx.send(Update::Channels(names))?;
 Ok(format!("{n} channels • Run query to load history • UTC example 2026-01-01T00:00:00Z • blank dates include all history"))
 }));
}
