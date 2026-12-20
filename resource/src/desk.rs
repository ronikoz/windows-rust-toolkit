//! Window-thread navigation. No collector access except for a snapshot of the selected row.
use super::*;
use std::cell::Cell;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
pub const RAIL: i32 = 76;
pub const EVENT: usize = 0;
pub const FIREWALL: usize = 1;
pub const SERVICE: usize = 2;
pub const NETWORK: usize = 3;
// A source for confirmed searches only. The existing four destinations stay fixed.
pub const RESOURCE: usize = 4;
const NAMES: [&str; 6] = [
    "Events", "Firewall", "Services", "Network", "Ctrl+K", "Help",
];
const FILES: [&str; 4] = [
    "event-viewer.exe",
    "firewall-viewer.exe",
    "service-viewer.exe",
    "network-viewer.exe",
];
const DIVIDER: i32 = 211;
const PANEL: i32 = 219;
const INPUT: i32 = 221;
const LIST: i32 = 222;
const COMMANDS: [&str; 13] = [
    "Investigate in Event Viewer",
    "Investigate in Firewall Viewer",
    "Investigate in Service Viewer",
    "Investigate in Network Viewer",
    "Focus search     Ctrl+F",
    "Run query or refresh",
    "Ticket draft / details",
    "Larger inspector",
    "Smaller inspector",
    "Reset inspector",
    "Keyboard help     F1",
    "Use Overview",
    "Use Advanced",
];
thread_local! {
 static ADVANCED:Cell<bool>=const{Cell::new(false)};
 static WIDTHS:Cell<[i32; 8]>=const{Cell::new([0;8])};
 static PALETTE_FONT:Cell<(i32, HFONT)>=const{Cell::new((0, null_mut()))};
 static APP:Cell<usize>=const{Cell::new(0)};
 static SHADE:Cell<bool>=const{Cell::new(false)};
 static HEIGHT:Cell<i32>=const{Cell::new(0)};
 static BOTTOM:Cell<i32>=const{Cell::new(0)};
 static CURRENT:Cell<i32>=const{Cell::new(0)};
 static LAST:Cell<HWND>=const{Cell::new(null_mut())};
 static FONTS:Cell<[HFONT;2]>=const{Cell::new([null_mut();2])};
}
#[derive(Default)]
pub struct Hint {
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub term: String,
}
fn safe_term(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 120
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
impl Hint {
    fn lookup(&self, target: usize) -> String {
        if matches!(target, EVENT | SERVICE | NETWORK) {
            if let Some(pid) = self.pid.filter(|p| *p > 0) {
                return format!("PID:{pid}");
            }
        }
        if matches!(target, NETWORK | FIREWALL) {
            if let Some(port) = self.port {
                return format!("L:{port}");
            }
        }
        if safe_term(&self.term) {
            self.term.trim().to_owned()
        } else {
            String::new()
        }
    }
}
pub fn selected(h: HWND) -> usize {
    // SAFETY: the list belongs to this window and the call carries no pointers.
    unsafe {
        SendMessageW(
            GetDlgItem(h, 30),
            LVM_GETNEXTITEM,
            usize::MAX,
            LVNI_SELECTED as isize,
        ) as usize
    }
}
unsafe fn launch(h: HWND, target: usize, hint: Hint) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let path = exe.with_file_name(FILES[target]);
    let q = hint.lookup(target);
    let title = wide("Investigate in another viewer");
    if !path.is_file() {
        let msg=format!("{} is missing.\r\n\r\nExtract the complete toolkit ZIP into one new folder, or place the verified viewer executables together.\r\n\r\nSuggested search: {}",FILES[target],if q.is_empty(){"None"}else{&q});
        MessageBoxW(
            h,
            wide(&msg).as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONINFORMATION,
        );
        return;
    }
    let msg=format!("Open this local executable?\r\n{}\r\n\r\nSearch: {}\r\n\r\nThis is a search hint. PIDs can be reused and a port or name can match unrelated records. Check timestamps and identity. Continue only if you trust this file.",path.display(),if q.is_empty(){"No filter"}else{&q});
    if MessageBoxW(
        h,
        wide(&msg).as_ptr(),
        title.as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
    ) != IDYES
    {
        return;
    }
    // Only a fixed sibling may be launched. No shell, URL or search through PATH.
    let mut command = std::process::Command::new(&path);
    if !q.is_empty() {
        command.arg("--lookup").arg(q);
    }
    if let Err(e) = command.spawn() {
        MessageBoxW(
            h,
            wide(&format!("Could not start viewer: {e}")).as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}
pub const VIEW_CHANGED: u32 = WM_APP + 114;
pub fn advanced() -> bool {
    ADVANCED.get()
}

fn overview_widths(app: usize) -> &'static [i32] {
    match app {
        EVENT => &[224, 110, 84, 300, 0, 0],
        SERVICE => &[390, 148, 155, 0, 0],
        FIREWALL => &[232, 94, 74, 78, 138, 72, 100, 0],
        NETWORK => &[115, 184, 130, 151, 83, 222],
        RESOURCE => &[280, 90, 90, 116, 0, 0, 0, 144],
        _ => &[],
    }
}
unsafe fn mode(h: HWND, advanced: bool, initial: bool) {
    if !initial && advanced == ADVANCED.get() {
        return;
    }
    let table = GetDlgItem(h, 30);
    let widths = overview_widths(APP.get());
    if initial || ADVANCED.get() {
        let mut saved = WIDTHS.get();
        for (i, _) in widths.iter().enumerate() {
            saved[i] = SendMessageW(table, LVM_GETCOLUMNWIDTH, i, 0) as i32;
        }
        WIDTHS.set(saved);
    }
    ADVANCED.set(advanced);
    for (id, on) in [(206, !advanced), (207, advanced)] {
        SendMessageW(GetDlgItem(h, id), BM_SETCHECK, on as usize, 0);
    }
    for (i, &width) in widths.iter().enumerate() {
        let n = if advanced { WIDTHS.get()[i] } else { width };
        SendMessageW(table, LVM_SETCOLUMNWIDTH, i, n as isize);
    }
    SendMessageW(h, VIEW_CHANGED, advanced as usize, 0);
    InvalidateRect(table, null(), 1);
}
pub unsafe fn startup(h: HWND) {
    let initial =
        std::env::var("WRT_DEFAULT_VIEW").is_ok_and(|s| s.eq_ignore_ascii_case("advanced"));
    mode(h, initial, true);
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new("--lookup")) {
        return;
    }
    let Some(q) = args
        .next()
        .and_then(|a| a.into_string().ok())
        .filter(|v| safe_term(v))
    else {
        return;
    };
    if args.next().is_some() {
        return;
    }
    let port = APP.get() == FIREWALL
        && q.strip_prefix("L:")
            .is_some_and(|p| p.parse::<u16>().is_ok());
    let edit = GetDlgItem(h, if port { 6 } else { 5 });
    set(edit, &q);
    SetFocus(edit);
}
// Only snapshot windows opt in. Read the child style even before the parent is shown.
#[allow(dead_code)]
pub unsafe fn rail_width(h: HWND) -> i32 {
    if GetWindowLongW(GetDlgItem(h, 200), GWL_STYLE) as u32 & WS_VISIBLE != 0 {
        RAIL
    } else {
        0
    }
}

#[allow(dead_code)]
pub unsafe fn toggle_rail(h: HWND) {
    let hide = rail_width(h) != 0;
    let toggle = GetDlgItem(h, 15);
    let focus = GetFocus();
    if hide && GetParent(focus) == h && (200..=207).contains(&GetDlgCtrlID(focus)) {
        SetFocus(toggle);
    }
    for id in 200..=207 {
        ShowWindow(GetDlgItem(h, id), if hide { SW_HIDE } else { SW_SHOWNA });
    }
    set(
        toggle,
        if hide {
            "Show rail   Ctrl+B"
        } else {
            "Hide rail   Ctrl+B"
        },
    );
    layout(h);
}

unsafe fn layout(h: HWND) {
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    SendMessageW(h, WM_SIZE, 0, ((r.bottom << 16) | r.right) as isize);
}
pub unsafe fn split(h: HWND, x: i32, width: i32, top: i32, base: i32, end: i32) -> i32 {
    let desired = if HEIGHT.get() == 0 {
        base
    } else {
        end - HEIGHT.get()
    };
    let y = desired.clamp(top + 64, (end - 105).max(top + 64));
    CURRENT.set(end - y);
    BOTTOM.set(end);
    let bar = GetDlgItem(h, DIVIDER);
    MoveWindow(bar, x, y, width.max(1), 8, 1);
    ShowWindow(bar, SW_SHOWNA);
    y
}
unsafe extern "system" fn bar(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            let mut r = zeroed();
            GetClientRect(h, &mut r);
            let stock = GetStockObject(DC_BRUSH);
            SetDCBrushColor(
                dc,
                if SHADE.get() {
                    0x17110d
                } else {
                    GetSysColor(COLOR_BTNFACE)
                },
            );
            FillRect(dc, &r, stock);
            let mid = r.right / 2;
            r.left = mid - 34;
            r.right = mid + 34;
            r.top = 2;
            r.bottom = 6;
            SetDCBrushColor(
                dc,
                if SHADE.get() {
                    0xd9eb79
                } else {
                    GetSysColor(COLOR_BTNTEXT)
                },
            );
            FillRect(dc, &r, stock);
            EndPaint(h, &ps);
            0
        }
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_SIZENS));
            1
        }
        WM_LBUTTONDOWN => {
            SetCapture(h);
            0
        }
        WM_LBUTTONUP if GetCapture() == h => {
            ReleaseCapture();
            0
        }
        WM_MOUSEMOVE if GetCapture() == h => {
            let parent = GetParent(h);
            let mut pt = POINT {
                x: 0,
                y: ((l >> 16) as i16) as i32,
            };
            MapWindowPoints(h, parent, &mut pt, 1);
            HEIGHT.set((BOTTOM.get() - pt.y + 4).clamp(105, 5000));
            layout(parent);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
thread_local! { static HOT_RAIL: Cell<HWND> = const { Cell::new(null_mut()) }; }

unsafe extern "system" fn rail_mouse(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    if m == WM_MOUSEMOVE && HOT_RAIL.get() != h {
        let mut tracking = TRACKMOUSEEVENT {
            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        if TrackMouseEvent(&mut tracking) != 0 {
            HOT_RAIL.set(h);
            InvalidateRect(h, null(), 0);
        }
    } else if matches!(m, WM_MOUSELEAVE | WM_NCDESTROY) && HOT_RAIL.get() == h {
        HOT_RAIL.set(null_mut());
        if m == WM_MOUSELEAVE {
            InvalidateRect(h, null(), 0);
        }
    }
    windows_sys::Win32::UI::Shell::DefSubclassProc(h, m, w, l)
}

unsafe fn setup(h: HWND) {
    let class = wide("ToolkitInspectorDivider");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(bar),
        lpszClassName: class.as_ptr(),
        hInstance: GetModuleHandleW(null()),
        ..zeroed()
    };
    RegisterClassW(&wc);
    child(
        h,
        DIVIDER as usize,
        "ToolkitInspectorDivider",
        "Resize details",
        0,
        [0; 4],
    );
    let font = |size: i32, weight, name: &str| {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide(name).as_ptr(),
        )
    };
    let dc = GetDC(h);
    // Keep the longest caption inside the fixed 68px button at higher DPI.
    let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32).max(96);
    ReleaseDC(h, dc);
    let scaled = |px: i32, limit| ((px * dpi + 48) / 96).min(limit);
    FONTS.set([
        font(scaled(13, 14), 600, "Segoe UI"),
        font(scaled(20, 22), 400, "Segoe MDL2 Assets"),
    ]);
    for (i, name) in NAMES.iter().enumerate() {
        let button = child(
            h,
            200 + i,
            "BUTTON",
            name,
            WS_TABSTOP | BS_OWNERDRAW as u32,
            [0; 4],
        );
        windows_sys::Win32::UI::Shell::SetWindowSubclass(button, Some(rail_mouse), 1, 0);
    }
    for (id, label) in [(206, "Overview"), (207, "Advanced")] {
        let ctrl = child(
            h,
            id,
            "BUTTON",
            label,
            WS_TABSTOP | (BS_CHECKBOX | BS_PUSHLIKE) as u32,
            [0; 4],
        );
        SendMessageW(ctrl, WM_SETFONT, FONTS.get()[0] as usize, 1);
    }
    let pc = wide("ToolkitCommandPanel");
    let panel_class = WNDCLASSW {
        lpfnWndProc: Some(panel_proc),
        lpszClassName: pc.as_ptr(),
        hInstance: GetModuleHandleW(null()),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..zeroed()
    };
    RegisterClassW(&panel_class);
    let panel = child(
        h,
        PANEL as usize,
        "ToolkitCommandPanel",
        "Command palette",
        WS_CLIPCHILDREN | WS_BORDER,
        [0; 4],
    );
    ShowWindow(panel, SW_HIDE);
    for (id, class, name, style) in [
        (220, "STATIC", "", 0x200 /* SS_CENTERIMAGE */),
        (221, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER),
        (
            222,
            "LISTBOX",
            "Actions",
            LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32 | WS_BORDER | WS_VSCROLL,
        ),
    ] {
        child(panel, id, class, name, style, [0; 4]);
    }
    SendMessageW(
        GetDlgItem(GetDlgItem(h, PANEL), INPUT),
        EM_SETLIMITTEXT,
        80,
        0,
    );
}
unsafe fn position(h: HWND) {
    let mut r = zeroed();
    GetClientRect(h, &mut r);
    let slot = ((r.bottom - 16) / 8).clamp(1, 70);
    let gap = (slot / 10).min(6);
    for i in 0..6 {
        let y = if i < 4 {
            8 + i * slot
        } else {
            r.bottom - 8 - (6 - i) * slot
        };
        MoveWindow(GetDlgItem(h, 200 + i), 4, y, RAIL - 8, slot - gap, 1);
    }
    let top = 8 + 4 * slot;
    let step = slot.min(36);
    for i in 0..2 {
        MoveWindow(
            GetDlgItem(h, 206 + i),
            4,
            top + i * step,
            RAIL - 8,
            (step - 2).max(1),
            1,
        );
    }
    let panel = GetDlgItem(h, PANEL);
    let dc = GetDC(h);
    let dpi = GetDeviceCaps(dc, LOGPIXELSY as i32).max(96);
    ReleaseDC(h, dc);
    // Keep room for the longest action and at least one result on compact desktops.
    let scale = dpi.min(r.right / 3).min(r.bottom / 2).max(96);
    let px = |v: i32| (v * scale + 48) / 96;
    let width = px(520).min((r.right - 12).max(1));
    let height = px(316).min((r.bottom - 12).max(1));
    SetWindowPos(
        panel,
        HWND_TOP,
        (r.right - width) / 2,
        px(50).min((r.bottom - height) / 2),
        width,
        height,
        SWP_NOACTIVATE,
    );
    let size = px(14);
    if PALETTE_FONT.get().0 != size {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            500,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        );
        if !font.is_null() {
            let (_, old) = PALETTE_FONT.replace((size, font));
            for id in 220..=222 {
                SendMessageW(GetDlgItem(panel, id), WM_SETFONT, font as usize, 1);
            }
            if !old.is_null() {
                DeleteObject(old);
            }
        }
    }
    GetClientRect(panel, &mut r);
    let pad = px(10).min(r.bottom / 16);
    let inner = (r.right - 2 * pad).max(1);
    let head = px(32).min(r.bottom / 4);
    let edit = px(30).min(r.bottom / 3);
    let y = head + edit + pad;
    MoveWindow(GetDlgItem(panel, 220), pad, 0, inner, head, 1);
    MoveWindow(GetDlgItem(panel, INPUT), pad, head, inner, edit, 1);
    MoveWindow(
        GetDlgItem(panel, LIST),
        pad,
        y,
        inner,
        (r.bottom - y - pad).max(1),
        1,
    );
    caption(panel);
}
unsafe fn caption(panel: HWND) {
    let label = GetDlgItem(panel, 220);
    let mut rect = zeroed();
    GetClientRect(label, &mut rect);
    let compact = rect.right < 27 * PALETTE_FONT.get().0;
    let empty = SendMessageW(GetDlgItem(panel, LIST), LB_GETCOUNT, 0, 0) == 0;
    set(
        label,
        match (empty, compact) {
            (true, true) => "No commands found",
            (true, false) => "No commands found    •    Edit your search or press Esc",
            (false, true) => "↑ ↓ Select   Enter Run   Esc Close",
            (false, false) => "COMMANDS    /    ↑ ↓ Select    •    Enter Run    •    Esc Close",
        },
    );
}
unsafe extern "system" fn panel_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_COMMAND => SendMessageW(GetParent(h), m, w, l),
        WM_ERASEBKGND => {
            let mut r = zeroed();
            GetClientRect(h, &mut r);
            let dc = w as HDC;
            SetDCBrushColor(
                dc,
                if SHADE.get() {
                    0x292019
                } else {
                    GetSysColor(COLOR_BTNFACE)
                },
            );
            FillRect(dc, &r, GetStockObject(DC_BRUSH));
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX if SHADE.get() => {
            let dc = w as HDC;
            let bg = if m == WM_CTLCOLORSTATIC {
                0x292019
            } else {
                0x17110d
            };
            SetTextColor(
                dc,
                if m == WM_CTLCOLORSTATIC {
                    0xd9eb79
                } else {
                    0xfff6ea
                },
            );
            SetBkColor(dc, bg);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as isize
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
unsafe fn paint(d: &DRAWITEMSTRUCT) {
    let i = d.CtlID as usize - 200;
    let dc = d.hDC;
    let mut rect = d.rcItem;
    let active = (i < FILES.len() && APP.get() == i) || d.itemState & ODS_SELECTED != 0;
    let hot = HOT_RAIL.get() == d.hwndItem;
    let (bg, fg) = match (SHADE.get(), active) {
        (true, true) if hot => (0x534a1b, 0xfff7ad),
        (true, false) if hot => (0x392c1c, 0xfff6ea),
        (true, true) => (0x403719, 0xd9eb79),
        (true, false) => (0x201812, 0xd4beab),
        (false, true) => (
            GetSysColor(COLOR_HIGHLIGHT),
            GetSysColor(COLOR_HIGHLIGHTTEXT),
        ),
        (false, false) => (GetSysColor(COLOR_BTNFACE), GetSysColor(COLOR_BTNTEXT)),
    };
    let glyph = [
        "\u{e9d9}", "\u{ea18}", "\u{e713}", "\u{e968}", "\u{e721}", "\u{e897}",
    ][i];
    let height = rect.bottom - rect.top;
    // Fixed 68px rail buttons use device pixels, including at high DPI.
    let width = rect.right - rect.left;
    if SHADE.get()
        && i == APP.get() // One persistent GPU target, native siblings.
        && width >= RAIL - 8
        && height >= 20
        && d.itemState & ODS_DISABLED == 0
        && crate::gpu_ui::render(d.hwndItem, dc, |canvas| {
            let focused = d.itemState & ODS_FOCUS != 0;
            let mint = 0xd9eb79;
            canvas.fill([0, 0, width, height], 0x201812);
            if focused {
                canvas.rounded([0, 0, width, height], 7, mint);
            } else if active || hot {
                let edge = if active { 0x74612c } else { 0x493a29 };
                canvas.rounded([1, 1, width - 2, height - 2], 6, edge);
            }
            canvas.rounded([2, 2, width - 4, height - 4], 5, bg);
            if active {
                let inset = (height / 5).min(12);
                canvas.rounded([3, inset, 3, height - 2 * inset], 1, fg);
            }
            let label_y = if height >= 50 {
                let top = (height - 44) / 2;
                canvas.icon([0, top, width, 24], glyph, 20, if hot { mint } else { fg });
                top + 26
            } else {
                (height - 18) / 2
            };
            canvas.text([4, label_y, width - 8, 18], NAMES[i], 13, true, fg, true);
        })
    {
        return;
    }
    let saved = SaveDC(dc);
    SetDCBrushColor(dc, bg);
    FillRect(dc, &rect, GetStockObject(DC_BRUSH));
    if SHADE.get() && active {
        let mut marker = rect;
        marker.right = marker.left + 3;
        InflateRect(&mut marker, 0, -8);
        SetDCBrushColor(dc, fg);
        FillRect(dc, &marker, GetStockObject(DC_BRUSH));
    }
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, fg);
    let label_y = if height < 50 {
        (height - 17) / 2
    } else {
        (height + 8) / 2
    };
    for (n, t, y) in [(1, glyph, (height - 46) / 2), (0, NAMES[i], label_y)] {
        if n == 1 && height < 50 {
            continue;
        }
        SelectObject(dc, FONTS.get()[n]);
        rect.top = y;
        DrawTextW(
            dc,
            wide(t).as_ptr(),
            -1,
            &mut rect,
            DT_CENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
    }
    if d.itemState & ODS_FOCUS != 0 {
        let mut ring = d.rcItem;
        InflateRect(&mut ring, -2, -2);
        SetDCBrushColor(dc, fg);
        FrameRect(dc, &ring, GetStockObject(DC_BRUSH));
        InflateRect(&mut ring, -1, -1);
        FrameRect(dc, &ring, GetStockObject(DC_BRUSH));
    }
    RestoreDC(dc, saved);
}
unsafe fn update(h: HWND) {
    let q = text(GetDlgItem(GetDlgItem(h, PANEL), INPUT)).to_lowercase();
    let list = GetDlgItem(GetDlgItem(h, PANEL), LIST);
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    for (i, name) in COMMANDS.iter().enumerate() {
        let aliases = match i {
            0 => "logs",
            1 => "rules policy",
            2 => "startup",
            3 => "ports sockets",
            4 => "find filter",
            5 => "reload",
            6 => "handoff",
            7 => "expand details",
            8 => "shrink details",
            9 => "restore size",
            10 => "shortcuts",
            _ => "",
        };
        let label = name.to_lowercase();
        if (i < FILES.len() && i == APP.get())
            || !q
                .split_whitespace()
                .all(|s| label.contains(s) || aliases.contains(s))
        {
            continue;
        }
        let idx = SendMessageW(list, LB_ADDSTRING, 0, wide(name).as_ptr() as isize);
        if idx >= 0 {
            SendMessageW(list, LB_SETITEMDATA, idx as usize, i as isize);
        }
    }
    caption(GetDlgItem(h, PANEL));
    SendMessageW(list, LB_SETCURSEL, 0, 0);
}
unsafe fn close(h: HWND) {
    ShowWindow(GetDlgItem(h, PANEL), SW_HIDE);
    InvalidateRect(h, null(), 1);
    let prev = LAST.replace(null_mut());
    if !prev.is_null() && IsChild(h, prev) != 0 {
        SetFocus(prev);
    }
}
unsafe fn execute(h: HWND) {
    let list = GetDlgItem(GetDlgItem(h, PANEL), LIST);
    let idx = SendMessageW(list, LB_GETCURSEL, 0, 0);
    if idx < 0 {
        return;
    }
    let cmd = SendMessageW(list, LB_GETITEMDATA, idx as usize, 0);
    close(h);
    match cmd {
        0..=3 => {
            SendMessageW(h, WM_COMMAND, 200 + cmd as usize, 0);
        }
        4 => {
            let c = GetDlgItem(h, 5);
            SetFocus(c);
            SendMessageW(c, EM_SETSEL, 0, -1);
        }
        5 | 6 => {
            let id = if cmd == 6 {
                if APP.get() == EVENT {
                    25
                } else {
                    12
                }
            } else {
                match APP.get() {
                    EVENT => 11,
                    FIREWALL => 10,
                    NETWORK | SERVICE | RESOURCE => 7,
                    _ => return,
                }
            };
            let c = GetDlgItem(h, id);
            if IsWindowEnabled(c) != 0 && IsWindowVisible(c) != 0 {
                SendMessageW(c, BM_CLICK, 0, 0);
            }
        }
        7..=9 => {
            HEIGHT.set(if cmd == 9 {
                0
            } else {
                (CURRENT.get() + if cmd == 7 { 48 } else { -48 }).max(105)
            });
            layout(h);
        }
        11 | 12 => mode(h, cmd == 12, false),
        10 => {
            PostMessageW(h, WM_KEYDOWN, VK_F1 as usize, 0);
        }
        _ => {}
    }
}
pub unsafe fn key(h: HWND, msg: &MSG) -> bool {
    let edit = GetDlgItem(GetDlgItem(h, PANEL), INPUT);
    let open = IsWindowVisible(edit) != 0;
    if msg.message == WM_LBUTTONDOWN && open && !matches!(GetDlgCtrlID(msg.hwnd), 219..=222) {
        close(h);
    }
    if msg.message != WM_KEYDOWN {
        return false;
    }
    if msg.wParam == VK_M as usize && GetKeyState(VK_CONTROL as i32) < 0 {
        if open {
            close(h);
        }
        if msg.lParam & (1 << 30) == 0 {
            mode(h, !advanced(), false);
        }
        return true;
    }
    if msg.wParam == VK_K as usize && GetKeyState(VK_CONTROL as i32) < 0 {
        SendMessageW(h, WM_COMMAND, 204, 0);
        return true;
    }
    if !open {
        let id = GetDlgCtrlID(msg.hwnd);
        if (200..=207).contains(&id) && GetParent(msg.hwnd) == h {
            match msg.wParam as u16 {
                VK_UP | VK_DOWN => {
                    let delta = if msg.wParam == VK_UP as usize { -1 } else { 1 };
                    let order = [200, 201, 202, 203, 206, 207, 204, 205];
                    if let Some(index) = order.iter().position(|&item| item == id) {
                        let next = (index as i32 + delta).rem_euclid(order.len() as i32);
                        SetFocus(GetDlgItem(h, order[next as usize]));
                    }
                    return true;
                }
                VK_RETURN => {
                    if msg.lParam & (1 << 30) == 0 {
                        SendMessageW(msg.hwnd, BM_CLICK, 0, 0);
                    }
                    return true;
                }
                _ => {}
            }
        }
        return false;
    }
    if msg.wParam == VK_F1 as usize
        || msg.wParam == VK_F5 as usize
        || msg.wParam == VK_F8 as usize
        || (msg.wParam == VK_F as usize && GetKeyState(VK_CONTROL as i32) < 0)
    {
        close(h);
        return false;
    }
    let list = GetDlgItem(GetDlgItem(h, PANEL), LIST);
    match msg.wParam as u16 {
        VK_ESCAPE => close(h),
        VK_RETURN => execute(h),
        VK_UP | VK_DOWN => {
            let count = SendMessageW(list, LB_GETCOUNT, 0, 0);
            if count > 0 {
                let i = SendMessageW(list, LB_GETCURSEL, 0, 0);
                let delta = if msg.wParam == VK_UP as usize { -1 } else { 1 };
                SendMessageW(
                    list,
                    LB_SETCURSEL,
                    (i + delta).rem_euclid(count) as usize,
                    0,
                );
            }
        }
        VK_TAB => {
            SetFocus(if GetFocus() == list { edit } else { list });
        }
        _ => return false,
    }
    true
}
pub unsafe fn handle(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    app: usize,
    dark: bool,
    hint: unsafe fn(HWND) -> Hint,
) -> Option<isize> {
    APP.set(app);
    SHADE.set(dark);
    match m {
        WM_CREATE => setup(h),
        WM_SIZE if w != SIZE_MINIMIZED as usize => position(h),
        WM_DRAWITEM if (200..206).contains(&w) && l != 0 => {
            let d = &*(l as *const DRAWITEMSTRUCT);
            if d.CtlID as usize == w {
                paint(d);
            }
            return Some(1);
        }
        WM_COMMAND if w & 65535 == INPUT as usize && w >> 16 == EN_CHANGE as usize => {
            update(h);
            return Some(0);
        }
        WM_COMMAND if w & 65535 == LIST as usize && w >> 16 == LBN_DBLCLK as usize => {
            execute(h);
            return Some(0);
        }
        WM_COMMAND if matches!(w, 206 | 207) => {
            mode(h, w == 207, false);
            return Some(0);
        }
        WM_COMMAND if (200..206).contains(&w) => {
            match w {
                204 => {
                    if IsWindowVisible(GetDlgItem(GetDlgItem(h, PANEL), INPUT)) != 0 {
                        close(h)
                    } else {
                        LAST.set(GetFocus());
                        position(h);
                        set(GetDlgItem(GetDlgItem(h, PANEL), INPUT), "");
                        update(h);
                        ShowWindow(GetDlgItem(h, PANEL), SW_SHOWNA);
                        SetFocus(GetDlgItem(GetDlgItem(h, PANEL), INPUT));
                    }
                }
                205 => {
                    PostMessageW(h, WM_KEYDOWN, VK_F1 as usize, 0);
                }
                id if id - 200 != app => launch(h, id - 200, hint(h)),
                _ => {
                    SetFocus(GetDlgItem(h, 5));
                }
            }
            return Some(0);
        }
        WM_NCDESTROY => {
            let (_, font) = PALETTE_FONT.replace((0, null_mut()));
            if !font.is_null() {
                DeleteObject(font);
            }
            for f in FONTS.replace([null_mut(); 2]) {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
        _ => {}
    }
    None
}
#[test]
fn search_hints_are_bounded() {
    let hint = Hint {
        pid: Some(432),
        port: Some(443),
        term: "app.exe".into(),
    };
    assert_eq!(hint.lookup(SERVICE), "PID:432");
    assert_eq!(hint.lookup(FIREWALL), "L:443");
    assert!(!safe_term("x\nfake"));
    assert!(!safe_term(&"a".repeat(121)));
}
