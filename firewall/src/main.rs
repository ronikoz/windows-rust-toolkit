#![windows_subsystem = "windows"]
//! Win32 controls and mutable view state stay on the UI thread. Only plain data crosses from COM.
mod filter;
#[path = "../../src/native.rs"]
mod native;
mod view;
use filter::*;
use firewall_viewer::{collect, Snapshot};
use native::*;
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, TryRecvError},
    time::Instant,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

type Load = Receiver<Result<Snapshot, String>>;
#[derive(Default)]
struct State {
    snapshot: Option<Snapshot>,
    rows: Vec<usize>,
    view: usize,
    order: Option<(usize, bool)>,
    worker: Option<(Load, Instant)>,
    summary: String,
    draft: bool,
}
thread_local! {static STATE:RefCell<State>=RefCell::default();}
unsafe fn ctl(h: HWND, id: i32) -> HWND {
    GetDlgItem(h, id)
}
fn main() -> std::io::Result<()> {
    // SAFETY: window procedure and shortcuts have the native signatures.
    unsafe {
        run_native(
            "Firewall Viewer    /    Windows Rust Toolkit",
            Some(proc),
            shortcut,
        )
    }
}
unsafe fn shortcut(h: HWND, m: &MSG) -> bool {
    if m.wParam == VK_F1 as usize {
        key_guide(h,"Ctrl+F    Focus search\r\nEnter    Move from search or port to the results\r\nEsc    Clear the focused search or port field\r\nF5    Read policy again\r\n\r\nUse L:443 for a local port, R:443 for a remote port or 443 for either. A matching rule cannot prove reachability.");
        return true;
    }
    if m.hwnd == ctl(h, 5) || m.hwnd == ctl(h, 6) {
        match m.wParam as u16 {
            VK_ESCAPE => {
                set(m.hwnd, "");
                return true;
            }
            VK_RETURN => {
                if SendMessageW(ctl(h, 30), LVM_GETITEMCOUNT, 0, 0) > 0 {
                    SetFocus(ctl(h, 30));
                }
                return true;
            }
            _ => {}
        }
    }
    if m.wParam == VK_F as usize && GetKeyState(VK_CONTROL as i32) < 0 {
        SetFocus(ctl(h, 5));
        SendMessageW(ctl(h, 5), EM_SETSEL, 0, -1);
        return true;
    }
    if m.wParam == VK_F5 as usize {
        load(h);
        return true;
    }
    false
}

unsafe fn load(h: HWND) {
    if STATE.with(|s| s.borrow().worker.is_some()) || IsWindowEnabled(ctl(h, 10)) == 0 {
        return;
    }
    if SetTimer(h, 1, 40, None) == 0 {
        set(
            ctl(h, 32),
            "Cannot start refresh timer. Any existing snapshot is stale.",
        );
        return;
    }
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    let start = Instant::now();
    if std::thread::Builder::new()
        .name("policy".into())
        .spawn(move || {
            let _ = tx.send(collect());
        })
        .is_err()
    {
        KillTimer(h, 1);
        set(
            ctl(h, 32),
            "Cannot start reader. Any existing snapshot is stale.",
        );
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.worker = Some((rx, start));
        s.summary = "Reading local policy…".into();
        s.snapshot = None;
        s.rows.clear();
    });
    EnableWindow(ctl(h, 10), 0);
    set(ctl(h, 10), "Reading…");
    for i in 0..3 {
        set(ctl(h, 50 + i), firewall_viewer::PROFILES[i as usize]);
        set(ctl(h, 53 + i), "Reading…")
    }
    rebuild(h);
}
unsafe fn tick(h: HWND) {
    let Some((result, ms)) = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let (rx, clock) = s.worker.as_ref()?;
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) if clock.elapsed().as_secs() < 40 => return None,
            Err(TryRecvError::Empty) => Err("Reader timed out. Close and reopen to retry.".into()),
            Err(_) => Err("Policy reader stopped".into()),
        };
        let ms = clock.elapsed().as_millis();
        s.worker = None;
        Some((r, ms))
    }) else {
        return;
    };
    KillTimer(h, 1);
    set(ctl(h, 10), "Refresh  F5");
    if !matches!(&result,Err(e) if e.contains("timed out")) {
        EnableWindow(ctl(h, 10), 1);
    }
    match result {
        Ok(snapshot) => {
            for (i, p) in snapshot.profiles.iter().enumerate() {
                let enabled = match p.enabled {
                    Some(true) => "On",
                    Some(false) => "Off",
                    None => "Unknown",
                };
                set(
                    ctl(h, 50 + i as i32),
                    &format!(
                        "{}  ·  {enabled}{}",
                        p.name,
                        if p.active { "  /  Active" } else { "" }
                    ),
                );
                let inbound = if p.block_all == Some(true) {
                    "Block all"
                } else if p.block_all.is_none() {
                    "Unknown"
                } else {
                    p.inbound
                };
                set(
                    ctl(h, 53 + i as i32),
                    &format!("In: {inbound}   Out: {}", p.outbound),
                );
            }
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.summary = format!(
                    "{}{} rules   ·   {ms} ms   ·   Dynamic rules may be absent",
                    if snapshot.partial {
                        "PARTIAL   ·   "
                    } else {
                        ""
                    },
                    snapshot.rules.len()
                );
                s.snapshot = Some(snapshot);
            })
        }
        Err(e) => {
            for i in 53..56 {
                set(ctl(h, i), "Unavailable")
            }
            STATE.with(|s| s.borrow_mut().summary = e);
        }
    }
    rebuild(h);
}
unsafe fn rebuild(h: HWND) {
    let query = text(ctl(h, 5));
    let port = text(ctl(h, 6));
    let (n, summary, active) = STATE.with(|state| {
        let mut s = state.borrow_mut();
        let mut summary = s.summary.clone();
        s.rows = if let Some(ref snap) = s.snapshot {
            select(&snap.rules, s.view, &query, &port, s.order).unwrap_or_else(|e| {
                summary = e.into();
                vec![]
            })
        } else {
            vec![]
        };
        s.draft = false;
        (s.rows.len(), summary, s.view)
    });
    let list = ctl(h, 30);
    let item = LVITEMW {
        stateMask: LVIS_SELECTED | LVIS_FOCUSED,
        ..zeroed()
    };
    SendMessageW(
        list,
        LVM_SETITEMSTATE,
        usize::MAX,
        &item as *const _ as isize,
    );
    SendMessageW(list, LVM_SETITEMCOUNT, n, 0);
    InvalidateRect(list, null(), 1);
    set(
        ctl(h, 48),
        if port.is_empty() {
            "F1 help    •    Ctrl+F search    •    F5 refresh    •    A rule match cannot prove traffic flow."
        } else {
            "L:443 local, R:443 remote, 443 either. Excludes Any and named ports."
        },
    );
    set(ctl(h, 32), &summary);
    set(ctl(h, 33), &format!("{}   /   {n}", VIEWS[active]));
    set(ctl(h, 47), "Rule details");
    set(ctl(h, 12), "Ticket draft");
    for i in 20..26 {
        InvalidateRect(ctl(h, i), null(), 1);
    }
    if n > 0 {
        let row = LVITEMW {
            state: item.stateMask,
            ..item
        };
        SendMessageW(list, LVM_SETITEMSTATE, 0, &row as *const _ as isize);
        SendMessageW(list, LVM_ENSUREVISIBLE, 0, 0);
    }
    details(h);
}
unsafe fn details(h: HWND) {
    let idx = SendMessageW(
        ctl(h, 30),
        LVM_GETNEXTITEM,
        usize::MAX,
        LVNI_SELECTED as isize,
    ) as usize;
    let body = STATE.with(|s| {
        let s = s.borrow();
        let snap = s.snapshot.as_ref()?;
        let rule = &snap.rules[*s.rows.get(idx)?];
        Some(if s.draft {
            rule.ticket()
        } else {
            rule.details()
        })
    });
    EnableWindow(ctl(h, 12), body.is_some().into());
    let fallback = STATE.with(|s| {
        let s = s.borrow();
        if s.snapshot.is_none() {
            s.summary.clone()
        } else if s.rows.is_empty() {
            "No matching rules. Clear the port first to include wildcards and named ports. Use Clear to reset all filters.".into()
        } else {
            "Select a rule.".into()
        }
    });
    let caption = STATE.with_borrow(|s| {
        if s.draft {
            return "Draft • Ctrl+C to copy";
        }
        let row = s
            .snapshot
            .as_ref()
            .and_then(|snap| s.rows.get(idx).and_then(|k| snap.rules.get(*k)));
        match row {
            Some(r) if r.enabled == Some(false) => "Disabled   /   Rule details",
            Some(r) if r.action == "Block" => "Block   /   Rule details",
            Some(r) if r.action == "Allow" => "Allow   /   Rule details",
            _ => "Rule details",
        }
    });
    set(ctl(h, 47), caption);
    set(ctl(h, 31), body.as_deref().unwrap_or(&fallback));
}
unsafe fn command(h: HWND, id: i32) {
    match id {
        10 => load(h),
        11 => {
            set(ctl(h, 5), "");
            set(ctl(h, 6), "");
            command(h, 20);
        }
        12 => {
            let draft = STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.draft = !s.draft;
                s.draft
            });
            set(
                ctl(h, 12),
                if draft {
                    "Back to rule"
                } else {
                    "Ticket draft"
                },
            );
            set(
                ctl(h, 47),
                if draft {
                    "Ticket draft   /   Ctrl+C to copy"
                } else {
                    "Rule details"
                },
            );
            details(h);
            if draft {
                SetFocus(ctl(h, 31));
                SendMessageW(ctl(h, 31), EM_SETSEL, 0, -1);
            }
        }
        13 => view::palette(h, true),
        20..=25 => {
            STATE.with(|s| s.borrow_mut().view = (id - 20) as usize);
            rebuild(h);
        }
        _ => (),
    }
}

unsafe fn link_hint(h: HWND) -> desk::Hint {
    let idx = desk::selected(h);
    STATE.with_borrow(|s| {
        let Some(rule) = s
            .snapshot
            .as_ref()
            .and_then(|snap| s.rows.get(idx).and_then(|i| snap.rules.get(*i)))
        else {
            return desk::Hint::default();
        };
        let term = if !matches!(rule.service.as_str(), "" | "*" | "—" | "Any") {
            rule.service.clone()
        } else {
            rule.program
                .rsplit('\\')
                .next()
                .filter(|v| v.to_ascii_lowercase().ends_with(".exe"))
                .unwrap_or("")
                .to_owned()
        };
        desk::Hint {
            term,
            port: rule.local_ports.parse().ok(),
            ..Default::default()
        }
    })
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    if let Some(result) = desk::handle(h, m, w, l, desk::FIREWALL, view::dark(), link_hint) {
        return result;
    }
    match m {
        WM_CREATE => {
            view::init(h);
            load(h);
        }
        WM_TIMER => tick(h),
        WM_GETMINMAXINFO => {
            (*(l as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: 936, y: 640 };
        }
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            view::layout(h, (l & 65535) as i32, ((l >> 16) & 65535) as i32)
        }
        WM_COMMAND if (w >> 16) as u32 == EN_CHANGE && matches!(w & 65535, 5 | 6) => rebuild(h),
        WM_COMMAND if w >> 16 == 0 => command(h, w as i32),
        WM_NOTIFY if l != 0 => {
            let hdr = &*(l as *const NMHDR);
            if hdr.code == NM_CUSTOMDRAW && view::dark() {
                return view::draw(h, l);
            }
            if hdr.hwndFrom == ctl(h, 30) {
                match hdr.code {
                    LVN_GETDISPINFOW => {
                        let item = &(*(l as *const NMLVDISPINFOW)).item;
                        STATE.with(|s| {
                            let s = s.borrow();
                            if let Some(snap) = &s.snapshot {
                                if let Some(&i) = s.rows.get(item.iItem as usize) {
                                    if let Some(v) =
                                        snap.rules[i].fields().get(item.iSubItem as usize)
                                    {
                                        fill(item, v);
                                    }
                                }
                            }
                        });
                    }
                    LVN_ITEMCHANGED => details(h),
                    LVN_COLUMNCLICK => {
                        let c = (*(l as *const NMLISTVIEW)).iSubItem as usize;
                        if c < COLUMNS.len() {
                            STATE.with(|s| {
                                let mut s = s.borrow_mut();
                                s.order = Some((c, s.order == Some((c, false))))
                            });
                            rebuild(h);
                        }
                    }
                    _ => (),
                }
            }
        }
        WM_SETTINGCHANGE => view::palette(h, false),
        WM_ERASEBKGND if view::dark() => {
            view::erase(h, w as HDC);
            return 1;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT if view::dark() => {
            return view::colors(w as HDC, l as HWND)
        }
        WM_DESTROY => {
            view::cleanup();
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
