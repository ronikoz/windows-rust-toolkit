use super::*;
use std::cell::Cell;

pub const LOGS: [&str; 4] = ["Application", "System", "Security", "Setup"];
const CARDS: [&str; 3] = ["Recent errors", "Recent warnings", "Last hour"];
#[derive(Default, Copy, Clone, PartialEq)]
pub struct Display {
    pub advanced: bool,
    pub started: bool,
    pub live: bool,
    pub busy: bool,
    pub active: usize,
    pub page: bool,
}
thread_local! {static DISPLAY:Cell<Display>=Cell::new(Display::default());}
pub fn display() -> Display {
    DISPLAY.get()
}

pub unsafe fn create(h: HWND) {
    for (id, name) in [
        (133, "Application"),
        (134, "LOCAL COMPUTER"),
        (135, "Quick investigations"),
        (136, "Choose a shortcut or press Ctrl+F to search events."),
        (137, "TOOLS"),
        (138, "Read only"),
    ] {
        child(h, id, "STATIC", name, 0, [0; 4]);
    }
    for (i, name) in LOGS
        .iter()
        .copied()
        .chain(["All channels", "Filters", "Last 24 hours"])
        .chain(CARDS)
        .chain(["Quick start"])
        .enumerate()
    {
        child(h, i + 40, "BUTTON", name, WS_TABSTOP, [0; 4]);
    }
}
pub unsafe fn sync(h: HWND) {
    let proposed = field(h, 1);
    let source = STATE.with(|s| s.borrow().source.clone());
    let source = if source.is_empty() {
        proposed.clone()
    } else {
        source
    };
    set(
        ctl(h, 134),
        if source != proposed {
            "SOURCE CHANGE PENDING"
        } else if source.to_ascii_lowercase().ends_with(".evtx") {
            "SAVED LOG"
        } else {
            "LOCAL COMPUTER"
        },
    );
    let mut d = display();
    d.active = LOGS.iter().position(|&n| n == source).unwrap_or(4);
    let title = source.rsplit('\\').next().unwrap_or_default();
    set(ctl(h, 133), &title.replace('&', "&&"));
    let filtered = (2..=4).filter(|&i| !field(h, i).is_empty()).count();
    let label = if filtered == 0 {
        "Filters".into()
    } else {
        format!("Filters  ({filtered})")
    };
    set(ctl(h, 45), &label);
    if field(h, 6).is_empty() && field(h, 7).is_empty() {
        set(ctl(h, 46), "All time");
    }
    DISPLAY.set(d);
    update_job(h);
    relayout(h);
}
pub unsafe fn update_job(h: HWND) {
    let mut d = display();
    let prev = d;
    STATE.with(|state| {
        let s = state.borrow();
        d.started = !s.source.is_empty();
        d.busy = s.job.is_some() && d.started;
        d.live = d.busy && s.live;
        d.page = d.busy && s.notice.starts_with("Page complete");
    });
    if d != prev {
        set(
            ctl(h, 13),
            if d.page {
                "Finish"
            } else if d.live {
                "Stop"
            } else {
                "Cancel"
            },
        );
        DISPLAY.set(d);
        relayout(h);
    }
}
unsafe fn relayout(h: HWND) {
    let mut rc = zeroed();
    GetClientRect(h, &mut rc);
    view::layout(h, rc.right, rc.bottom);
    RedrawWindow(
        h,
        null(),
        null_mut(),
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
}
pub unsafe fn command(h: HWND, id: i32) {
    let mut d = display();
    if id == 45 {
        d.advanced = !d.advanced;
        DISPLAY.set(d);
        sync(h);
        return;
    }
    if id == 46 {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (key, label) in [
            (21, "Last hour"),
            (22, "Last 24 hours"),
            (23, "Last 7 days"),
            (25, "All time"),
            (26, "Custom UTC range…"),
        ] {
            AppendMenuW(menu, MF_STRING, key, wide(label).as_ptr());
        }
        let mut r = zeroed();
        GetWindowRect(ctl(h, id), &mut r);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            r.left,
            r.bottom,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        match cmd {
            21..=23 => view::action(h, cmd),
            25 => {
                set(ctl(h, 6), "");
                set(ctl(h, 7), "");
            }
            26 => {
                d.advanced = true;
                DISPLAY.set(d);
            }
            _ => return,
        }
        sync(h);
        return;
    }
    if STATE.with(|s| s.borrow().job.is_some()) {
        set(
            ctl(h, STATUS),
            "Finish or cancel the current operation before switching views.",
        );
        return;
    }
    match id {
        40..=43 => {
            set(ctl(h, 1), LOGS[(id - 40) as usize]);
            actions::action(h, 16);
            view::action(h, 22);
            actions::action(h, 11);
        }
        44 => {
            d.advanced = true;
            DISPLAY.set(d);
            sync(h);
            SendMessageW(ctl(h, 1), CB_SHOWDROPDOWN, 1, 0);
            return;
        }
        47..=49 => {
            actions::action(h, 16);
            view::action(h, if id == 49 { 21 } else { 22 });
            if id != 49 {
                set(ctl(h, 3), if id == 47 { "2" } else { "3" });
            }
            actions::action(h, 11);
        }
        50 => {
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.rows.clear();
                s.counts = [0; 3];
                s.source.clear();
                s.frozen = None;
                s.live = false;
            });
            refresh(h, true);
            actions::action(h, 16);
            view::action(h, 22);
            d.advanced = false;
            DISPLAY.set(d);
            set(
                ctl(h, STATUS),
                "Run query to load events from the selected channel.",
            );
        }
        _ => return,
    }
    sync(h);
}
