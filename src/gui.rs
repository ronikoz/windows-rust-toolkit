#![windows_subsystem = "windows"]
#[path = "gui/actions.rs"]
mod actions;
mod event;
mod export;
#[path = "gpu_ui.rs"]
mod gpu_ui;
mod local;
#[path = "gui/triage.rs"]
mod triage;
#[path = "gui/view.rs"]
mod view;
#[path = "gui/win.rs"]
mod win;
#[path = "gui/worker.rs"]
mod worker;
#[path = "gui/workspace.rs"]
mod workspace;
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
    counts: [usize; 3],
    frozen: Option<Rows>,
    bytes: usize,
    dropped: usize,
    live: bool,
    paused: bool,
    hide_xml: bool,
    ticket: bool,
    local: bool,
    job: Option<Receiver<Update>>,
    saving: Option<std::thread::JoinHandle<String>>,
    cancel_save: Arc<AtomicBool>,
    save_status: String,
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
    if col == 1 {
        if let Some(n) = row["level"].as_u64() {
            if let Some(label) = [
                "Always",
                "Critical",
                "Error",
                "Warning",
                "Information",
                "Verbose",
            ]
            .get(n as usize)
            {
                return format!("{n}  {label}");
            }
        }
    }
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

unsafe fn link_hint(h: HWND) -> desk::Hint {
    let i = desk::selected(h);
    STATE.with_borrow(|s| {
        let Some((r, _)) = s.frozen.as_ref().unwrap_or(&s.rows).get(i) else {
            return desk::Hint::default();
        };
        let pid = r["xml"].as_str().and_then(|xml| {
            let doc = roxmltree::Document::parse(xml).ok()?;
            let sys = doc
                .root_element()
                .children()
                .find(|n| n.has_tag_name("System"))?;
            sys.children()
                .find(|n| n.has_tag_name("Execution"))?
                .attribute("ProcessID")?
                .parse::<u32>()
                .ok()
        });
        desk::Hint {
            pid,
            ..Default::default()
        }
    })
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if let Some(result) = desk::handle(h, m, w, l, desk::EVENT, view::dark(), link_hint) {
        return result;
    }
    match m {
        WM_CREATE => {
            if SetTimer(h, 1, 15, None) == 0 {
                return -1;
            }
            controls(h);
            view::init(h);
            0
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(l as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 776, y: 650 };
            0
        }
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            view::layout(h, (l & 65535) as i32, ((l >> 16) & 65535) as i32);
            0
        }
        WM_SETTINGCHANGE => {
            view::palette(h);
            DefWindowProcW(h, m, w, l)
        }
        WM_NCDESTROY => {
            view::cleanup();
            DefWindowProcW(h, m, w, l)
        }
        WM_ERASEBKGND if view::dark() => {
            view::erase(h, w as HDC);
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC | WM_CTLCOLORLISTBOX if view::dark() => {
            view::colors(w as HDC, l as HWND, m)
        }
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).code == NM_CUSTOMDRAW && view::dark() => {
            view::draw(h, l)
        }
        WM_COMMAND if (w >> 16) as u32 == EN_CHANGE && matches!(w & 65535, 6 | 7) => {
            set(ctl(h, 46), "Custom UTC");
            0
        }
        WM_COMMAND if w >> 16 == 0 && (40..=52).contains(&w) => {
            workspace::command(h, w as i32);
            0
        }
        WM_COMMAND if w >> 16 == 0 && (26..=29).contains(&w) => {
            triage::jump(h, w as i32);
            0
        }
        WM_COMMAND if w >> 16 == 0 && (20..=25).contains(&w) => {
            view::action(h, w as i32);
            workspace::sync(h);
            0
        }
        WM_COMMAND if l == 0 && w == 2 => {
            actions::action(h, 13);
            0
        }
        WM_COMMAND if w >> 16 == 0 && (10..=19).contains(&w) => {
            actions::action(h, w as i32);
            workspace::sync(h);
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
                s.cancel_save.store(true, Ordering::Release);
                s.job.is_some() || s.saving.is_some()
            });
            if !wait {
                DestroyWindow(h);
            }
            0
        }
        WM_DESTROY => {
            crate::gpu_ui::shutdown();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
fn main() -> io::Result<()> {
    // SAFETY: window class and all UI state live on this thread until WM_DESTROY.
    unsafe { run("Event Viewer    /    Windows Rust Toolkit", Some(proc)) }
}
fn push(s: &mut State, row: Value, size: usize) {
    if let Some(i) = triage::bucket(&row) {
        s.counts[i] += 1;
    }
    s.bytes += size;
    s.rows.push_back((Arc::new(row), size));
    while s.live && (s.rows.len() > 10000 || s.bytes > 32 * 1024 * 1024) {
        if let Some((old, n)) = s.rows.pop_front() {
            if let Some(i) = triage::bucket(&old) {
                s.counts[i] -= 1;
            }
            s.bytes -= n;
            s.dropped += 1
        }
    }
}
#[test]
fn live_retention_under_burst() {
    let mut s = State {
        live: true,
        ..State::default()
    };
    let (tx, rx) = sync_channel(16);
    let sender = std::thread::spawn(move || {
        for id in 1..=100_000u64 {
            tx.send(Update::Row(serde_json::json!({"record_id":id}), 1024))
                .unwrap();
        }
    });
    for (index, msg) in rx.into_iter().enumerate() {
        let Update::Row(row, size) = msg else {
            panic!("expected a row")
        };
        assert_eq!(row["record_id"], index + 1);
        push(&mut s, row, size);
        if index == 9999 {
            s.frozen = Some(s.rows.clone());
        }
        assert!(s.rows.len() <= 10_000);
    }
    sender.join().unwrap();
    assert_eq!(s.dropped, 90_000);
    assert_eq!(s.bytes, 10_000 * 1024);
    let frozen = s.frozen.unwrap();
    assert_eq!(frozen.len(), 10_000);
    for (index, (row, _)) in s.rows.iter().enumerate() {
        assert_eq!(row["record_id"], 90_001 + index);
        assert_eq!(frozen[index].0["record_id"], index + 1);
    }
}

#[test]
fn live_byte_budget_ages_out_oldest_first() {
    let mut s = State {
        live: true,
        ..State::default()
    };
    for id in 1..=2048 {
        push(&mut s, Value::from(id), 64 * 1024);
        assert!(s.bytes <= 32 * 1024 * 1024);
    }
    assert_eq!(s.rows.len(), 512);
    assert_eq!(s.dropped, 1536);
    assert_eq!(s.rows[0].0.as_u64(), Some(1537));
    assert_eq!(s.rows[511].0.as_u64(), Some(2048));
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
fn ticket(row: &Value) -> String {
    // Treat event fields as data. Keep free-form payloads out of the draft.
    let field = |i| {
        cell(row, i, false)
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(256)
            .collect::<String>()
    };
    format!("Subject: [{}] {} - Event {}\r\nTime (UTC): {}\r\nLog: {}\r\nRecord ID: {}\r\nAffected host: [verify]\r\nImpact: [describe symptoms and scope]\r\nInvestigation: [add verified findings]\r\nRequested action: [assign next step]",field(1),field(3),field(2),field(0),field(5),field(4))
}
#[test]
fn ticket_limits_payload() {
    let s = ticket(
        &serde_json::json!({"provider":"Test\nInjected","event_id":5,"record_id":10,"message":"secret","xml":"secret"}),
    );
    assert!(s.contains("TestInjected - Event 5") && s.contains("Record ID: 10"));
    assert!(!s.contains("secret"));
}
unsafe fn details(h: HWND) {
    let index = selected(h);
    let info = STATE.with(|state| {
        if let Ok(s) = state.try_borrow() {
            let info = if let Some((r, _)) = s.frozen.as_ref().unwrap_or(&s.rows).get(index) {
                if s.ticket {
                    let rows=s.frozen.as_ref().unwrap_or(&s.rows);
                    return Some(format!("{}\r\n{}",ticket(r),triage::occurrence_summary(rows,r)));
                }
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
                    if s.hide_xml {
                        ""
                    } else {
                        r["xml"].as_str().unwrap_or("")
                    }
                )
            } else {
                if s.rows.is_empty() && s.job.is_none() {
                    if s.notice.starts_with("Search complete") {
                        "No matching events. Widen the time range or clear the filters.".into()
                    } else {
                        s.notice.clone()
                    }
                } else {
                    "Select a row for details. Press F8 to find the next event with the same provider and ID.".into()
                }
            };
            // Some publisher strings include a trailing NUL before our XML.
            return Some(info);
        }
        None
    });
    if let Some(info) = info {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
        let selected = index != usize::MAX;
        let draft = STATE.with_borrow(|s| s.ticket);
        for id in [18, 25, 29] {
            EnableWindow(ctl(h, id), (selected || (id == 25 && draft)).into());
        }
        let heading = STATE.with_borrow(|s| {
            if s.ticket {
                return "Draft • Ctrl+C to copy".to_owned();
            }
            let level = s
                .frozen
                .as_ref()
                .unwrap_or(&s.rows)
                .get(index)
                .and_then(|r| r.0["level"].as_u64());
            let label = match level {
                Some(1) => "Critical",
                Some(2) => "Error",
                Some(3) => "Warning",
                Some(4) => "Information",
                _ => "Details",
            };
            let mode = if s.hide_xml {
                "Message"
            } else {
                "Message and XML"
            };
            format!("{label}   /   {mode}   •   F1 help")
        });
        set(ctl(h, 121), &heading);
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
    let (n, counts) = STATE.with(|s| {
        let s = s.borrow();
        (s.rows.len(), s.counts)
    });
    for (i, name) in triage::LABELS.iter().enumerate() {
        let button = ctl(h, 26 + i as i32);
        let label = format!("{name}  {}", counts[i]);
        if text(button) != label {
            set(button, &label);
        }
    }
    SendMessageW(list, LVM_SETITEMCOUNT, n, 0);
    set(ctl(h, 120), &format!("&Events   ·   {n}"));
    InvalidateRect(SendMessageW(list, LVM_GETHEADER, 0, 0) as HWND, null(), 1);
    InvalidateRect(list, null(), 0);
    if reset || n == 0 {
        details(h)
    }
}
unsafe fn pick(h: HWND, save: bool) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    if save {
        let name = wide(&format!(
            "events-{}",
            time::OffsetDateTime::now_utc().unix_timestamp()
        ));
        buf[..name.len()].copy_from_slice(&name);
    }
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
    workspace::create(h);
    child(h, 130, "STATIC", "Event Viewer", 0, [0; 4]);
    child(h, 131, "STATIC", "WINDOWS LOGS", 0, [0; 4]);
    child(h, 132, "STATIC", "Made by Ron Kozach", 0, [0; 4]);
    child(h, 20, "BUTTON", "System colors", tab, [0; 4]);
    for (id, label, x, width) in [
        (1, "&Channel", 12, 325),
        (2, "Event &ID", 348, 85),
        (3, "&Level", 444, 65),
        (4, "&Provider", 520, 224),
        (5, "&Search", 755, 316),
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
                if id == 5 {
                    ES_AUTOHSCROLL as u32
                } else {
                    WS_BORDER | ES_AUTOHSCROLL as u32
                }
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
    for (id, label) in [(21, "1 h"), (22, "24 h"), (23, "7 d")] {
        child(h, id, "BUTTON", label, tab, [0; 4]);
    }
    for (id, label, x, y, width) in [
        (10, "&Open EVTX…", 615, 59, 115),
        (11, "&Run query", 740, 59, 105),
        (12, "&Next 500", 855, 59, 100),
        (13, "Cancel", 965, 59, 105),
        (14, "Go live", 12, 96, 94),
        (15, "Pause", 116, 96, 92),
        (16, "Clear filters", 218, 96, 110),
        (17, "Local time", 338, 96, 105),
        (18, "Export selected…", 718, 96, 160),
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
    for (i, label) in triage::LABELS
        .into_iter()
        .chain(["Next similar"])
        .enumerate()
    {
        child(h, 26 + i, "BUTTON", label, tab, [0; 4]);
    }
    child(h, 120, "STATIC", "&Events", 0, [12, 160, 100, 18]);
    table(
        h,
        LIST as usize,
        &[
            ("Time", 246),
            ("Level", 115),
            ("Event ID", 76),
            ("Provider", 268),
            ("Record", 100),
            ("Channel", 185),
        ],
        [12, 180, 1058, 300],
    );
    child(
        h,
        121,
        "STATIC",
        "&Details  /  Message and XML    •    F1 help",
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
    child(h, 25, "BUTTON", "Ticket draft", tab, [0; 4]);
    child(h, 24, "BUTTON", "Hide XML", tab, [0; 4]);
    set(
        ctl(h, DETAIL),
        "Select an event to inspect its message and original XML.",
    );
    SendMessageW(ctl(h, DETAIL), EM_SETLIMITTEXT, 8 * 1024 * 1024, 0);
    set(
        ctl(h, 6),
        &event::whole_seconds(time::OffsetDateTime::now_utc() - time::Duration::hours(24))
            .unwrap_or_default(),
    );
    STATE.with(|s| {
        launch(&mut s.borrow_mut(), |task| {
            let mut names = vec![];
            local::channels(|name| {
                names.push(name);
                Ok(())
            })?;
            let n = names.len();
            task.tx.send(Update::Channels(names))?;
            Ok(format!(
                "{n} channels available    ·    Run query to load events"
            ))
        })
    });
}
