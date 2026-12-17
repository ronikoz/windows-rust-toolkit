#![windows_subsystem = "windows"]
#[path = "../../src/native.rs"]
mod native;
#[path = "../../src/theme.rs"]
#[allow(dead_code)]
mod theme;
unsafe fn palette(h: HWND) {
    theme::apply_palette(h, GetDlgItem(h, 13), GetDlgItem(h, 30));
}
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
    all: Vec<Value>,
    visible: Vec<usize>,
    pending: Option<Receiver<ResultSet>>,
    ticket: bool,
    err: Option<String>,
}
thread_local! {static VIEW:RefCell<View>=RefCell::default();}
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .collect()
}
fn field(r: &Value, i: usize) -> String {
    if i == 3 {
        return r["pid"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "—".into());
    }
    ["display", "state", "startup", "pid", "name"]
        .get(i)
        .and_then(|k| r[*k].as_str())
        .map(clean)
        .unwrap_or_else(|| "Unavailable".into())
}
fn details(r: &Value, draft: bool) -> String {
    let title = format!("{} ({})", field(r, 0), field(r, 4));
    let status = format!(
        "State: {}    Startup: {}    PID: {}",
        field(r, 1),
        field(r, 2),
        field(r, 3)
    );
    if draft {
        return format!("Service investigation: {title}\r\n{status}\r\nHost and time: [verify]\r\nImpact: [describe]\r\nSystem log evidence: [add record IDs]\r\nNext action: [assign]");
    }
    let deps = match r["dependencies"].as_array() {
        None => "Unavailable".into(),
        Some(v) if v.is_empty() => "None listed".into(),
        Some(v) => v
            .iter()
            .filter_map(Value::as_str)
            .map(clean)
            .collect::<Vec<_>>()
            .join(", "),
    };
    format!("{title}\r\n{status}\r\nDepends on: {deps}\r\n\r\nCheck Event Viewer → System → Service Control Manager around the incident time. A stopped service may start on demand.")
}
fn main() -> std::io::Result<()> {
    unsafe {
        run_native(
            "Service Viewer    /    Windows Rust Toolkit",
            Some(proc),
            shortcut,
        )
    }
}
unsafe fn shortcut(h: HWND, m: &MSG) -> bool {
    match m.wParam as u16 {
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
            pending: Some(rx),
            ..View::default()
        }
    });
    filter(h);
    std::thread::spawn(move || {
        let _ = tx.send(service_viewer::snapshot());
    });
    SetTimer(h, 1, 80, None);
}
unsafe fn show(h: HWND) {
    let i = SendMessageW(
        GetDlgItem(h, 30),
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ) as usize;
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
    set(GetDlgItem(h, 31), &msg);
    if draft {
        SendMessageW(GetDlgItem(h, 31), EM_SETSEL, 0, -1);
    }
}
unsafe fn filter(h: HWND) {
    let query = text(GetDlgItem(h, 5)).to_lowercase();
    let (count,msg)=VIEW.with_borrow_mut(|v|{
 v.ticket=false;
 v.visible=v.all.iter().enumerate().filter(|(_,r)|{
 let line=(0..5).map(|i|field(r,i)).collect::<Vec<_>>().join(" ").to_lowercase();
 query.split_whitespace().all(|w|line.contains(w))
 }).map(|(i,_)|i).collect();
 let n=v.visible.len();
 (n,v.err.clone().unwrap_or_else(||if v.pending.is_some(){"Reading local services…".into()}else{format!("{n} of {} visible services    •    Read only    •    F5 refresh    •    Ctrl+F search",v.all.len())}))
 });
    set(GetDlgItem(h, 32), &msg);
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
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_CREATE => {
            child(
                h,
                1,
                "STATIC",
                "Service Viewer    /    Local computer",
                0,
                [0; 4],
            );
            child(
                h,
                4,
                "STATIC",
                "Search by service, state, startup or PID",
                0,
                [0; 4],
            );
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
            child(h, 32, "STATIC", "", 0, [0; 4]);
            native_table(
                h,
                "Visible services",
                30,
                &[
                    ("Display name", 345),
                    ("State", 125),
                    ("Startup", 130),
                    ("PID", 90),
                    ("Service name", 300),
                ],
                [0; 4],
            );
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
            for id in [1, 2, 4, 5, 6, 7, 12, 13, 30, 31, 32] {
                let font = match id {
                    1 => 4,
                    2 | 4 | 32 => 2,
                    _ => 0,
                };
                SendMessageW(GetDlgItem(h, id), WM_SETFONT, fonts[font] as usize, 1);
            }
            palette(h);
            load(h);
            0
        }
        WM_GETMINMAXINFO => {
            (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 740, y: 520 };
            0
        }
        WM_SIZE => {
            let width = (l as i32 & 65535) - 40;
            let bottom = (l as i32 >> 16) - 18;
            for (id, x, y, cx, cy) in [
                (1, 20, 12, width - 340, 26),
                (2, width - 310, 16, 166, 22),
                (13, width - 130, 8, 150, 30),
                (4, 20, 44, width, 20),
                (5, 20, 67, width - 216, 29),
                (6, width - 187, 66, 94, 31),
                (7, width - 84, 66, 104, 31),
                (32, 20, 106, width, 22),
                (30, 20, 132, width, bottom - 319),
                (12, 20, bottom - 177, 150, 30),
                (31, 20, bottom - 139, width, 139),
            ] {
                MoveWindow(GetDlgItem(h, id), x, y, cx.max(1), cy.max(1), 1);
            }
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
                6 => set(GetDlgItem(h, 5), ""),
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
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).idFrom == 30 => {
            match (*(l as *const NMHDR)).code {
                LVN_GETDISPINFOW => {
                    let item = &(*(l as *const NMLVDISPINFOW)).item;
                    VIEW.with_borrow(|v| {
                        if let Some(&k) = v.visible.get(item.iItem as usize) {
                            fill(item, &field(&v.all[k], item.iSubItem as usize));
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
            let bg = if matches!(id, 5 | 31) {
                theme::PANEL
            } else {
                theme::BASE
            };
            SetTextColor(
                dc,
                match id {
                    1 => theme::MINT,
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
#[test]
fn draft_excludes_dependencies_and_line_breaks() {
    let v = serde_json::json!({"display":"A\nInjected","dependencies":["Secret"]});
    let draft = details(&v, true);
    assert!(draft.contains("AInjected") && !draft.contains("Secret"));
    assert!(details(&v, false).contains("Secret"));
}
