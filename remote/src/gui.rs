#![windows_subsystem = "windows"]
#[path = "../../src/gpu_ui.rs"]
mod gpu_ui;
// Native controls own focus, keyboard navigation and accessible names.
// Only confirmed user actions can hand off to a system client.
#[path = "gui/drag.rs"]
mod drag;
#[path = "../../src/scroll_chrome.rs"]
mod scroll_chrome;
#[cfg(all(test, feature = "embedded"))]
#[path = "gui/ui_bench.rs"]
mod ui_bench;

#[path = "gui/hover.rs"]
mod hover;
use hover::hovered;
#[path = "gui/favorites.rs"]
mod favorites;
#[path = "gui/import.rs"]
mod import;
const IMPORT: i32 = 136;
#[cfg(feature = "embedded")]
#[path = "gui/avc.rs"]
mod avc;
#[cfg(feature = "embedded")]
#[path = "gui/compose.rs"]
mod compose;
#[cfg(feature = "embedded")]
#[path = "gui/egfx.rs"]
mod egfx;
#[cfg(feature = "embedded")]
#[path = "gui/frame.rs"]
mod frame;
#[cfg(feature = "embedded")]
#[path = "gui/gpu.rs"]
mod gpu;
#[cfg(feature = "embedded")]
#[path = "gui/hybrid.rs"]
mod hybrid;
#[cfg(not(feature = "embedded"))]
#[path = "gui/live.rs"]
mod live;
#[cfg(feature = "embedded")]
#[path = "gui/motion.rs"]
mod motion;
#[cfg(feature = "embedded")]
#[path = "gui/quality.rs"]
mod quality;
#[cfg(feature = "embedded")]
#[path = "gui/rdp_session.rs"]
mod rdp_session;
#[cfg(feature = "embedded")]
#[path = "gui/resident.rs"]
mod resident;
#[cfg(feature = "embedded")]
#[path = "gui/sessions.rs"]
mod sessions;
#[cfg(feature = "embedded")]
#[path = "gui/vault.rs"]
mod vault;
const CHILD_FOLDER: i32 = 183;
#[cfg(feature = "embedded")]
#[path = "gui/ssh_session.rs"]
mod ssh_session;
const SECOND: i32 = 131;
const SPLIT: i32 = 132;
const STAR: i32 = 133;
const ONLY: i32 = 134;
const CONNECT: i32 = 135;
use remote_manager::catalogue::{host, parse, store, Catalogue, Entry, Protocol};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const SEARCH: i32 = 101;
const LIST: i32 = 102;
const ADD: i32 = 103;
const EDIT: i32 = 104;
const SAVE: i32 = 105;
const CANCEL: i32 = 106;
const REMOVE: i32 = 107;
const RELOAD: i32 = 108;
const MODE: i32 = 109;
const NAME: i32 = 111;
const FOLDER: i32 = 112;
const HOST: i32 = 113;
const PORT: i32 = 114;
const PROTOCOL: i32 = 115;
const PROD: i32 = 116;
const FILTER: i32 = 120;
const STATUS: i32 = 20;
const COUNT: i32 = 21;
const DETAIL: i32 = 22;
const POLICY: i32 = 23;
const ENV: i32 = 24;
const EMPTY: i32 = 25;
const GUIDE: i32 = 26;
#[path = "gui/model.rs"]
mod model;
#[path = "gui/paint.rs"]
mod paint;
// Embedded login already owns 170 and 171 for color and frame rate.
const NEW_RDP: i32 = if cfg!(feature = "embedded") { 179 } else { 170 };
const NEW_SSH: i32 = if cfg!(feature = "embedded") { 180 } else { 171 };
const FROM_FILE: i32 = 172;
const RESET_SEARCH: i32 = 173;
const SWAP: i32 = 174;
const NEW_FOLDER: i32 = 175;
const CHOOSE_FOLDER: i32 = 176;
use model::{Row, Workspace};
const SIDE: i32 = 284;
const SIDEBAR: i32 = 184;
unsafe fn sidebar_width(h: HWND) -> i32 {
    if GetPropW(h, wide("LibraryHidden").as_ptr()).is_null() {
        SIDE
    } else {
        0
    }
}
const CANVAS: i32 = 130;
const TAB: i32 = 140;
const CLOSE: i32 = 150;
const NEXT: i32 = 160;
const BACK: i32 = 161;
const BG: u32 = 0x181411;
const PANEL: u32 = 0x29211c;
const FIELD: u32 = 0x392f27;
const ACTIVE: u32 = 0x3d3b23;
const ACCENT: u32 = 0xc2d285;
const LILAC: u32 = 0xf4c6a7;
const MINT: u32 = 0xc2d285;
const GOLD: u32 = 0x85caff;
const WHITE: u32 = 0xf4f0ed;
const MUTED: u32 = 0xc7b9af;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[path = "gui/search.rs"]
mod search;
use search::{filtered, kind};
#[path = "gui/rdp_file.rs"]
mod rdp_file;
fn updated(
    data: &Catalogue,
    index: Option<usize>,
    entry: Entry,
) -> Result<Catalogue, &'static str> {
    if entry.name.is_empty() {
        return Err("Enter a profile name.");
    }
    if entry.folder.is_empty() {
        return Err("Enter a folder, such as Lab/Windows.");
    }
    if !host(&entry.host) {
        return Err("Enter a hostname or IP address without a port or username.");
    }
    let mut next = data.clone();
    if let Some(i) = index {
        *next.connections.get_mut(i).ok_or("Select a profile.")? = entry;
    } else {
        next.connections.push(entry)
    }
    parse(
        serde_json::to_vec(&next)
            .map_err(|_| "Cannot encode profile")?
            .as_slice(),
    )
}
fn port(value: &str) -> Result<Option<u16>, &'static str> {
    if value.is_empty() {
        return Ok(None);
    }
    value
        .parse::<u16>()
        .ok()
        .filter(|&x| x != 0 && value.bytes().all(|b| b.is_ascii_digit()))
        .map(Some)
        .ok_or("Port must be 1–65535 or blank for the protocol default.")
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    #[cfg(feature = "embedded")]
    Login,
    View,
    Folder,
    New,
    Edit,
}
struct App {
    #[cfg(feature = "embedded")]
    pool: sessions::Pool,
    #[cfg(feature = "embedded")]
    focused: Option<usize>,
    secondary: Option<usize>,
    favorites: favorites::Favorites,
    only: bool,
    workspace: Workspace,
    previous: Option<usize>,
    hwnd: HWND,
    original: Option<Catalogue>,
    data: Catalogue,
    ids: Vec<usize>,
    selected: Option<usize>,
    filter: i32,
    advanced: bool,
    page: Page,
    demo: bool,
    fonts: [HFONT; 3],
}
thread_local! {static APP: RefCell<Option<App>>=const { RefCell::new(None) };}
fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut state) = cell.try_borrow_mut() {
            if let Some(app) = state.as_mut() {
                f(app)
            }
        }
    });
}

// All HWNDs are UI-thread children of this process. Strings live through the synchronous Win32 calls.
unsafe fn text(h: HWND) -> String {
    let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe fn put(h: HWND, id: i32, s: &str) {
    SetWindowTextW(GetDlgItem(h, id), wide(s).as_ptr());
}
unsafe fn visible(h: HWND, id: i32, on: bool) {
    let ctl = GetDlgItem(h, id);
    if !ctl.is_null() && (GetWindowLongW(ctl, GWL_STYLE) as u32 & WS_VISIBLE != 0) != on {
        ShowWindow(ctl, if on { SW_SHOW } else { SW_HIDE });
    }
}
unsafe fn scale(h: HWND, v: i32) -> i32 {
    (v * GetDpiForWindow(h) as i32 + 48) / 96
}
thread_local! { static CONTRAST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
unsafe fn update_colors(h: HWND) {
    // HIGHCONTRASTW layout without adding a dependency feature.
    #[repr(C)]
    struct Contrast {
        size: u32,
        flags: u32,
        scheme: *mut u16,
    }
    let mut c = Contrast {
        size: std::mem::size_of::<Contrast>() as u32,
        flags: 0,
        scheme: null_mut(),
    };
    let high = SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.size, &mut c as *mut _ as _, 0) == 0
        || c.flags & 1 != 0;
    CONTRAST.set(high);
    scroll_chrome::install(GetDlgItem(h, LIST), !high);
    let caption = if high { u32::MAX } else { BG };
    DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR as u32, &caption as *const _ as _, 4);
    let dark = i32::from(!high);
    DwmSetWindowAttribute(
        h,
        DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
        &dark as *const _ as _,
        4,
    );
}
unsafe fn ink(color: u32) -> u32 {
    if CONTRAST.get() {
        GetSysColor(COLOR_WINDOWTEXT)
    } else {
        color
    }
}
unsafe fn surface(color: u32) -> u32 {
    if CONTRAST.get() {
        GetSysColor(COLOR_WINDOW)
    } else {
        color
    }
}
unsafe fn brush(dc: HDC, color: u32) -> HBRUSH {
    SetDCBrushColor(dc, surface(color));
    GetStockObject(DC_BRUSH) as HBRUSH
}
unsafe fn rect(dc: HDC, r: RECT, color: u32) {
    FillRect(dc, &r, brush(dc, color));
}
unsafe fn draw_text(dc: HDC, mut r: RECT, s: &str, font: HFONT, color: u32, flags: u32) {
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, ink(color));
    let mut t = wide(s);
    DrawTextW(
        dc,
        t.as_mut_ptr(),
        -1,
        &mut r,
        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | flags,
    );
    SelectObject(dc, old);
}
unsafe fn layout(h: HWND) {
    let mut r = std::mem::zeroed::<RECT>();
    GetClientRect(h, &mut r);
    let dpi = GetDpiForWindow(h).max(1) as i32;
    let w = r.right * 96 / dpi;
    let b = r.bottom * 96 / dpi;
    let place = |id, x, y, width, height| {
        MoveWindow(
            GetDlgItem(h, id),
            scale(h, x),
            scale(h, y),
            scale(h, width),
            scale(h, height),
            0,
        );
    };
    let side = sidebar_width(h);
    let tabs = if side == 0 { 92 } else { side };
    place(
        SIDEBAR,
        if side == 0 { 14 } else { SIDE - 73 },
        15,
        if side == 0 { 78 } else { 60 },
        32,
    );
    place(2, tabs + 26, 20, 244, 25);
    place(1, 16, 8, 194, 48);
    place(SEARCH, 46, 77, SIDE - 119, 23);
    let mut left = 16;
    for (i, width) in [42, 50, 50, 101].into_iter().enumerate() {
        place(FILTER + i as i32, left, 119, width, 30);
        left += width + 3;
    }
    place(COUNT, 22, 163, 133, 20);
    place(ONLY, 155, 155, 112, 30);
    place(LIST, 12, 192, SIDE - 24, b - 346);
    place(NEW_FOLDER, 17, b - 143, 122, 34);
    place(CHILD_FOLDER, 145, b - 143, 122, 34);
    place(EMPTY, 18, 200, SIDE - 36, 70);
    place(
        ADD,
        17,
        b - 99,
        if GetWindowLongW(GetDlgItem(h, RELOAD), GWL_STYLE) as u32 & WS_VISIBLE != 0 {
            167
        } else {
            SIDE - 34
        },
        37,
    );
    place(RELOAD, SIDE - 91, b - 99, 75, 37);
    place(10, 16, b - 42, 144, 24);
    place(IMPORT, 162, b - 51, 109, 33);
    let tw = (w - tabs - 190) / 3;
    for i in 0..3 {
        let l = tabs + 16 + i * tw;
        place(TAB + i, l, 12, tw - 28, 38);
        place(CLOSE + i, l + tw - 28, 12, 24, 38);
    }
    place(NEXT, w - 171, 12, 31, 38);
    place(MODE, w - 134, 12, 116, 38);
    let x = side + 22;
    let full = w - x - 26;
    let split = GetWindowLongW(GetDlgItem(h, SECOND), GWL_STYLE) as u32 & WS_VISIBLE != 0;
    let pane = if split { (full - 16) / 2 } else { full };
    place(CANVAS, x, 70, pane, b - 170);
    place(SECOND, x + pane + 16, 70, pane, b - 170);
    place(SWAP, x + 234, b - 88, 116, 36);
    place(STAR, x, b - 88, 118, 36);
    place(SPLIT, x + 126, b - 88, 100, 36);
    place(CONNECT, x + full - 157, b - 88, 157, 36);

    let full = full.min(690);
    let compact = b < 640;
    let top = if compact { 76 } else { 108 };
    let stride = if compact { 61 } else { 71 };
    let name = top + if compact { 41 } else { 53 };
    let folder = name + stride;
    let host = folder + stride;
    let options = host + stride + if compact { 0 } else { 3 };
    let login = GetWindowLongW(GetDlgItem(h, 165), GWL_STYLE) as u32 & WS_VISIBLE != 0;
    #[cfg(feature = "embedded")]
    {
        for k in 0..3 {
            place(166 + k, x, top + 135 + k * 74, full, 22);
            place(
                162 + k,
                x,
                top + 159 + k * 74,
                if k == 1 { full - 212 } else { full },
                34,
            );
        }

        place(181, x + full - 204, top + 233, 112, 34);
        place(182, x + full - 86, top + 233, 86, 34);
        let submit_y =
            if login && GetWindowLongW(GetDlgItem(h, 164), GWL_STYLE) as u32 & WS_VISIBLE != 0 {
                (top + 367).min(b - 103)
            } else if login {
                (top + 406).min(b - 103)
            } else {
                b - 103
            };
        place(165, x, submit_y, 141, 36);
        if login {
            place(CANCEL, x + 151, submit_y, 104, 36);
        }
        let column = (full - 6) / 2;
        place(quality::ACCELERATION, x, top + 349, column, 34);
        place(quality::TRANSPORT, x + column + 6, top + 349, column, 34);
        for k in 0..3 {
            place(
                169 + k,
                x + k * (full + 6) / 3,
                top + 307,
                (full - 12) / 3,
                34,
            );
        }
    }
    place(DETAIL, x, top, full - 138, 36);
    place(ENV, x + full - 130, top + 7, 130, 25);
    place(4, x, name, full, 20);
    place(NAME, x, name + 24, full, 32);
    place(5, x, folder, full, 20);
    place(FOLDER, x, folder + 24, full - 119, 32);
    place(CHOOSE_FOLDER, x + full - 107, folder + 24, 107, 32);
    place(6, x, host, full - 119, 20);
    place(HOST, x, host + 24, full - 119, 32);
    place(7, x + full - 107, host, 107, 20);
    place(PORT, x + full - 107, host + 24, 107, 32);
    let half = (full - 14) / 2;
    place(8, x, options, half, 20);
    place(PROTOCOL, x, options + 24, half, 35);
    place(9, x + half + 14, options, half, 20);
    place(PROD, x + half + 14, options + 24, half, 35);
    place(GUIDE, x, top + 46, full, 42);
    let cards = full.min(690);
    for (i, id) in [NEW_RDP, NEW_SSH, FROM_FILE].into_iter().enumerate() {
        place(id, x, 208 + i as i32 * 80, cards, 70);
    }
    place(RESET_SEARCH, 18, 280, SIDE - 36, 36);
    if login {
        place(POLICY, x, top + 52, full, 80);
    } else {
        let y = options + 76;
        place(POLICY, x, y, full, (b - 105 - y).max(0));
    }
    let show_edit = !split || full >= 650;
    EnableWindow(GetDlgItem(h, EDIT), show_edit as i32);
    place(
        EDIT,
        x + if split { 358 } else { 234 },
        b - 88,
        if show_edit { 110 } else { 0 },
        36,
    );
    place(SAVE, x, b - 103, 141, 36);
    if !login {
        place(CANCEL, x + 151, b - 103, 104, 36);
    }
    place(REMOVE, x + full - 104, b - 103, 104, 36);
    place(STATUS, x, b - 44, w - x - 26, 36);
    RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
}

impl App {
    unsafe fn create(&mut self) -> Result<(), &'static str> {
        let h = self.hwnd;
        let child = |id: i32, class: &str, label: &str, style: u32| {
            let ctl = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                h,
                id as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            if ctl.is_null() {
                return Err("Failed to create native control");
            }
            Ok(ctl)
        };
        let label = |id, s| child(id, "STATIC", s, 0x80 /* SS_NOPREFIX */);
        let button = |id, s| {
            let ctl = child(id, "BUTTON", s, WS_TABSTOP | BS_OWNERDRAW as u32)?;
            hover::install(ctl);
            Ok::<_, &'static str>(ctl)
        };
        let input = |id, max| {
            let ctl = child(
                id,
                "EDIT",
                "",
                WS_TABSTOP | ES_AUTOHSCROLL as u32 | if id == SEARCH { 0 } else { WS_BORDER },
            )?;
            SendMessageW(ctl, EM_SETLIMITTEXT, max, 0);
            let inset = scale(h, 7) as isize;
            SendMessageW(ctl, EM_SETMARGINS, 3, inset | (inset << 16));
            Ok::<(), &'static str>(())
        };
        child(1, "STATIC", "Remote Manager", 0xd)?;
        child(CANVAS, "STATIC", "", 0x10d)?;
        child(SECOND, "STATIC", "", 0x10d)?;
        button(STAR, "Favorite")?;
        button(ONLY, "Favorites")?;
        button(SPLIT, "Split view")?;
        button(SWAP, "Swap  F6")?;
        button(CONNECT, "Open client")?;
        for i in 0..3 {
            button(TAB + i, "")?;
            button(CLOSE + i, "")?;
        }
        button(NEXT, "Next tab")?;
        label(
            2,
            if self.demo {
                "DEMO     /     Temporary profiles only"
            } else {
                "OFFLINE     /     Local profiles only"
            },
        )?;
        button(MODE, "Easy")?;
        button(SIDEBAR, "Hide")?;
        label(3, "Search profiles")?;
        input(SEARCH, 512)?;
        SendMessageW(
            GetDlgItem(h, SEARCH),
            EM_SETCUEBANNER,
            1,
            wide("Search profiles").as_ptr() as isize,
        );
        button(ADD, "New profile")?;
        button(NEW_FOLDER, "+ Folder")?;
        button(CHILD_FOLDER, "+ Subfolder")?;
        button(CHOOSE_FOLDER, "Choose F4")?;
        button(IMPORT, "Import .rdp")?;
        #[cfg(feature = "embedded")]
        {
            // Win32 UI Automation names each edit from its preceding static label.
            label(166, "Username")?;
            input(162, 128)?;
            label(167, "Password   ·   leave blank to use saved")?;
            let pass = child(
                163,
                "EDIT",
                "",
                WS_TABSTOP | WS_BORDER | (ES_PASSWORD | ES_AUTOHSCROLL) as u32,
            )?;
            SendMessageW(pass, EM_SETLIMITTEXT, 512, 0);
            label(168, "SSH host key fingerprint   ·   SHA256:…")?;
            input(164, 128)?;
            for id in quality::CONTROLS {
                button(id, "Display")?;
            }
            button(181, "Save password")?;
            button(182, "Forget")?;
            button(165, "Connect")?;
            for id in (162..=168).chain([181, 182]).chain(quality::CONTROLS) {
                visible(h, id, false);
            }
        }
        for (i, title) in ["All", "RDP", "SSH", "Production"].iter().enumerate() {
            button(FILTER + i as i32, title)?;
        }
        label(COUNT, "")?;
        child(
            LIST,
            "LISTBOX",
            "",
            WS_TABSTOP
                | WS_VSCROLL
                | (LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS) as u32,
        )?;
        scroll_chrome::install(GetDlgItem(h, LIST), !CONTRAST.get());
        label(EMPTY, "")?;
        label(GUIDE, "")?;
        button(NEW_RDP, "New Windows desktop")?;
        button(NEW_SSH, "New SSH terminal")?;
        button(FROM_FILE, "Import .rdp file")?;
        button(RESET_SEARCH, "Show all profiles")?;
        label(DETAIL, "")?;
        label(ENV, "")?;
        for (i, id, title, max) in [
            (4, NAME, "Profile name", 128),
            (5, FOLDER, "Folder", 600),
            (6, HOST, "Host or IP address", 300),
            (7, PORT, "Port", 8),
        ] {
            label(i, title)?;
            input(id, max)?;
        }
        label(8, "Protocol")?;
        button(PROTOCOL, "RDP")?;
        label(9, "Environment")?;
        button(PROD, "Standard")?;
        label(POLICY, "")?;
        for (id, s) in [
            (EDIT, "Edit profile"),
            (REMOVE, "Remove"),
            (SAVE, "Save profile"),
            (CANCEL, "Cancel"),
            (RELOAD, "Reload"),
        ] {
            button(id, s)?;
        }
        label(STATUS, "")?;
        label(10, "Made by Ron Kozach")?;
        self.set_fonts();
        visible(h, RELOAD, !self.demo);
        layout(h);
        if self.demo {
            for i in [0, 1, 2] {
                self.workspace.open(i);
            }
        }
        self.refresh((!self.data.connections.is_empty()).then_some(0));
        put(
            h,
            STATUS,
            if self.demo {
                "Demo   /   Temporary profiles     ·     Ctrl+Tab   Switch tabs"
            } else {
                #[cfg(feature = "embedded")]
                {
                    "Ctrl+K   Search      Ctrl+N   New profile      Ctrl+I   Import .rdp"
                }
                #[cfg(not(feature = "embedded"))]
                "Preview tabs   ·   Open launches a separate Windows client"
            },
        );
        Ok(())
    }
    unsafe fn set_fonts(&mut self) {
        let h = self.hwnd;
        let new = [(15, 400), (14, 400), (21, 600)].map(|(size, weight)| {
            CreateFontW(
                -scale(h, size),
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
                5,
                0,
                wide("Segoe UI").as_ptr(),
            )
        });
        for id in (1..=10).chain(20..=26).chain(101..=184) {
            let ctl = GetDlgItem(h, id);
            if ctl.is_null() {
                continue;
            }
            let idx = match id {
                1 | DETAIL => 2,
                2..=10 | STATUS | COUNT | POLICY | ENV => 1,
                _ => 0,
            };
            SendMessageW(ctl, WM_SETFONT, new[idx] as usize, 1);
        }
        SendMessageW(
            GetDlgItem(h, LIST),
            LB_SETITEMHEIGHT,
            0,
            scale(h, 39) as isize,
        );
        for old in self.fonts {
            if !old.is_null() {
                DeleteObject(old);
            }
        }
        self.fonts = new;
    }
    unsafe fn refresh(&mut self, want: Option<usize>) {
        let h = self.hwnd;
        self.ids = filtered(&self.data, &text(GetDlgItem(h, SEARCH)), self.filter);
        if self.only {
            self.ids
                .retain(|&i| self.favorites.contains(&self.data.connections[i]));
        }
        let list = GetDlgItem(h, LIST);
        SendMessageW(list, WM_SETREDRAW, 0, 0);
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
        self.workspace.rebuild(
            &self.data,
            &self.ids,
            !text(GetDlgItem(h, SEARCH)).trim().is_empty()
                || (self.ids.is_empty() && (self.filter != 0 || self.only)),
        );
        for item in &self.workspace.rows {
            let mut label = item.label(&self.data);
            if item
                .profile()
                .is_some_and(|i| self.favorites.contains(&self.data.connections[i]))
            {
                let mut fields = label.split(" | ").map(str::to_owned).collect::<Vec<_>>();
                fields[2].insert_str(0, "★ ");
                label = fields.join(" | ");
            }
            let row = wide(&label);
            if SendMessageW(list, LB_ADDSTRING, 0, row.as_ptr() as isize) < 0 {
                self.ids.clear();
                SendMessageW(list, LB_RESETCONTENT, 0, 0);
                put(h, STATUS, "Cannot display profiles. Reload to try again.");
                break;
            }
        }
        self.sync_split(want);
        self.selected = want.filter(|&i| i < self.data.connections.len());
        if let Some(i) = self.selected {
            self.workspace.open(i)
        }
        let index = self
            .workspace
            .rows
            .iter()
            .position(|r| self.selected.is_some() && r.profile() == self.selected)
            .unwrap_or(usize::MAX);
        SendMessageW(list, LB_SETCURSEL, index, 0);
        SendMessageW(list, WM_SETREDRAW, 1, 0);
        InvalidateRect(list, null(), 1);
        for i in 0..4 {
            let ctl = GetDlgItem(h, FILTER + i);
            if i == self.filter {
                SetPropW(ctl, wide("Active").as_ptr(), 1usize as HANDLE);
            } else {
                RemovePropW(ctl, wide("Active").as_ptr());
            }
            InvalidateRect(ctl, null(), 1);
        }
        put(
            h,
            COUNT,
            &format!(
                "{} of {} profiles",
                self.ids.len(),
                self.data.connections.len()
            ),
        );

        let empty_tree = self.workspace.rows.is_empty();
        visible(h, EMPTY, empty_tree && sidebar_width(h) > 0);
        put(
            h,
            EMPTY,
            if self.data.connections.is_empty() {
                "Your saved connections will appear here."
            } else {
                "No matches. Try a different name or clear the filters."
            },
        );
        visible(h, LIST, !empty_tree && sidebar_width(h) > 0);
        self.show();
    }
    unsafe fn sync_library(&self, editing: bool) {
        let h = self.hwnd;
        let open = sidebar_width(h) > 0;
        EnableWindow(GetDlgItem(h, SIDEBAR), (!editing) as i32);
        for id in [
            1,
            SEARCH,
            FILTER,
            FILTER + 1,
            FILTER + 2,
            FILTER + 3,
            COUNT,
            ONLY,
            NEW_FOLDER,
            CHILD_FOLDER,
            ADD,
            10,
            IMPORT,
        ] {
            visible(h, id, open);
        }
        visible(h, LIST, open && !self.workspace.rows.is_empty());
        visible(h, EMPTY, open && self.workspace.rows.is_empty());
        visible(h, RELOAD, open && !editing && !self.demo);
        visible(
            h,
            RESET_SEARCH,
            open && self.workspace.rows.is_empty()
                && !editing
                && (!self.data.connections.is_empty() || !self.data.folders.is_empty()),
        );
    }
    unsafe fn show(&self) {
        let h = self.hwnd;
        let editing = self.page != Page::View;
        let e = self.selected.and_then(|i| self.data.connections.get(i));
        let present = e.is_some() || editing;
        self.sync_library(editing);
        visible(h, GUIDE, !present);
        for id in [NEW_RDP, NEW_SSH, FROM_FILE] {
            visible(h, id, !present);
        }
        if !present {
            put(
                h,
                GUIDE,
                if self.data.connections.is_empty() {
                    "Start with a desktop or terminal. Save the address, then review it before signing in."
                } else {
                    "Press Ctrl+K to find a saved connection, or create one below."
                },
            );
        }
        for id in [
            ADD,
            LIST,
            SEARCH,
            FILTER,
            FILTER + 1,
            FILTER + 2,
            FILTER + 3,
        ] {
            EnableWindow(GetDlgItem(h, id), (!editing) as i32);
        }
        EnableWindow(GetDlgItem(h, CHILD_FOLDER), (!editing) as i32);
        EnableWindow(GetDlgItem(h, NEW_FOLDER), (!editing) as i32);
        visible(
            h,
            CHOOSE_FOLDER,
            matches!(self.page, Page::Edit | Page::New),
        );
        EnableWindow(
            GetDlgItem(h, CHOOSE_FOLDER),
            (!self.data.connections.is_empty() || !self.data.folders.is_empty()) as i32,
        );
        put(
            h,
            SAVE,
            if self.page == Page::Folder {
                "Create folder"
            } else {
                "Save profile"
            },
        );
        put(
            h,
            5,
            if self.page == Page::Folder {
                "Folder path"
            } else {
                "Folder"
            },
        );
        EnableWindow(GetDlgItem(h, IMPORT), (!editing) as i32);
        visible(h, EDIT, !editing && present);
        visible(h, REMOVE, self.page == Page::Edit);
        visible(h, CANVAS, !editing && present);
        visible(h, SECOND, !editing && present && self.secondary.is_some());
        visible(h, SWAP, !editing && present && self.secondary.is_some());
        for id in [STAR, SPLIT, CONNECT] {
            visible(h, id, !editing && present);
        }
        EnableWindow(GetDlgItem(h, CONNECT), (!self.demo && !editing) as i32);
        EnableWindow(GetDlgItem(h, ONLY), (!editing) as i32);
        put(
            h,
            ONLY,
            if self.only {
                "★ Only"
            } else {
                "☆ Favorites"
            },
        );
        put(
            h,
            SPLIT,
            if self.secondary.is_some() {
                "Single"
            } else {
                "Split view"
            },
        );
        if let Some(e) = e {
            put(
                h,
                STAR,
                if self.favorites.contains(e) {
                    "★ Starred"
                } else {
                    "☆ Favorite"
                },
            );
            put(
                h,
                CONNECT,
                if self.demo {
                    "Demo only"
                } else if cfg!(feature = "embedded") {
                    "Connect"
                } else if kind(e) == "SSH" {
                    "Open SSH ↗"
                } else {
                    "Open RDP ↗"
                },
            );
        }
        #[cfg(feature = "embedded")]
        if let Some(active) = self.selected.and_then(|i| self.pool.active.get(&i)) {
            put(
                h,
                CONNECT,
                if active.ready {
                    "Disconnect"
                } else {
                    "Cancel login"
                },
            );
        }
        layout(h);
        visible(h, DETAIL, editing || !present);
        visible(h, POLICY, editing);

        for id in [SAVE, CANCEL] {
            visible(h, id, editing)
        }
        for id in [
            4, 5, 6, 7, 8, 9, NAME, FOLDER, HOST, PORT, PROTOCOL, PROD, ENV,
        ] {
            visible(h, id, editing)
        }
        for id in [NAME, FOLDER, HOST, PORT] {
            SendMessageW(GetDlgItem(h, id), EM_SETREADONLY, (!editing) as usize, 0);
        }
        for id in [PROTOCOL, PROD] {
            EnableWindow(GetDlgItem(h, id), editing as i32);
        }
        put(
            h,
            DETAIL,
            match self.page {
                Page::Folder => "New folder",
                Page::New => "New profile",
                Page::Edit => "Edit profile",
                Page::View if present => "Profile details",
                _ if self.data.connections.is_empty() => "Add your first connection",
                _ => "Choose a profile",
            },
        );
        put(h, NAME, e.map_or("", |v| &v.name));
        put(h, FOLDER, e.map_or("General", |v| &v.folder));
        put(h, HOST, e.map_or("", |v| &v.host));
        put(
            h,
            PROTOCOL,
            e.map_or(if self.filter == 2 { "SSH" } else { "RDP" }, kind),
        );
        let prod = e.map_or(self.filter == 3, |v| v.production);
        put(h, PROD, if prod { "Production" } else { "Standard" });
        let port = e
            .and_then(|v| v.port)
            .map(|p| p.to_string())
            .unwrap_or_default();
        put(h, PORT, &port);
        self.hint();
        if self.page == Page::Folder {
            for id in [4, 6, 7, 8, 9, NAME, HOST, PORT, PROTOCOL, PROD, ENV] {
                visible(h, id, false);
            }
            put(h, FOLDER, "");
            visible(h, GUIDE, true);
            put(h,GUIDE,"Create a group for saved connections. Use / for subfolders, for example Lab/Linux.");
            put(
                h,
                POLICY,
                "Drag a disconnected profile onto the folder, or choose it in the profile editor.",
            );
        }
    }
    unsafe fn hint(&self) {
        let editing = self.page != Page::View;
        let h = self.hwnd;
        visible(h, 2, self.workspace.tabs.is_empty());
        put(
            h,
            2,
            if self.demo {
                "Demo workspace"
            } else {
                "Connections"
            },
        );
        for slot in 0..3 {
            let entry = self.workspace.tabs.get(self.workspace.start + slot);
            for id in [TAB + slot as i32, CLOSE + slot as i32] {
                let ctl = GetDlgItem(h, id);
                visible(h, id, entry.is_some());
                EnableWindow(ctl, (!editing) as i32);
                if let Some(&i) = entry {
                    let e = &self.data.connections[i];
                    if Some(i) == self.selected {
                        SetPropW(ctl, wide("Active").as_ptr(), 1usize as HANDLE);
                    } else {
                        RemovePropW(ctl, wide("Active").as_ptr());
                    }
                    let title = if id < CLOSE {
                        format!("{} {}", kind(e), e.name)
                    } else {
                        format!("Close {}", e.name)
                    };
                    #[cfg(feature = "embedded")]
                    let title = if id < CLOSE && self.pool.active.contains_key(&i) {
                        format!("{} ● {}", kind(e), e.name)
                    } else {
                        title
                    };
                    put(h, id, &title);
                    InvalidateRect(ctl, null(), 1);
                }
            }
        }
        visible(h, NEXT, self.workspace.tabs.len() > 3 && !editing);
        if !editing {
            for (pane, index) in [(CANVAS, self.selected), (SECOND, self.secondary)] {
                let Some(i) = index else { continue };
                let e = &self.data.connections[i];
                #[cfg(feature = "embedded")]
                let outcome = self
                    .pool
                    .ended
                    .get(&i)
                    .map(|reason| format!(" | {reason}"))
                    .unwrap_or_default();
                #[cfg(not(feature = "embedded"))]
                let outcome = "";
                put(
                    h,
                    pane,
                    &format!(
                        "{} | {} | {} | {} | {} | {}{outcome}",
                        kind(e),
                        e.name,
                        e.folder,
                        e.endpoint(),
                        if e.production {
                            "Production"
                        } else {
                            "Standard"
                        },
                        if self.advanced { "Advanced" } else { "Easy" }
                    ),
                );
                InvalidateRect(GetDlgItem(h, pane), null(), 1);
            }
        }
        let ssh = text(GetDlgItem(h, PROTOCOL)) == "SSH";
        let default = if ssh { "22" } else { "3389" };

        let prod = text(GetDlgItem(h, PROD)) == "Production";
        put(h, ENV, if prod { "PRODUCTION" } else { "STANDARD" });
        put(h, MODE, if self.advanced { "Advanced" } else { "Easy" });
        if !editing && self.selected.is_none() {
            put(
                h,
                POLICY,
                "Only profile metadata is saved. Opening a tab never connects.",
            );
            return;
        }
        if !editing
            && self
                .selected
                .is_some_and(|i| self.data.connections[i].port.is_none())
        {
            put(h, PORT, default);
        }
        SendMessageW(
            GetDlgItem(h, PORT),
            EM_SETCUEBANNER,
            1,
            wide(default).as_ptr() as isize,
        );
        let tip = if editing {
            format!("Use Space on protocol or environment to switch. Blank port uses {default}.")
        } else if ssh {
            "SSH terminal profile. No session is running.".into()
        } else {
            "Windows Remote Desktop profile. No session is running.".into()
        };
        if self.advanced && !editing {
            if let Some(i) = self.selected {
                let entry = &self.data.connections[i];
                let source = if entry.port.is_some() {
                    "Custom port"
                } else {
                    "Default port"
                };
                let checks = if ssh {
                    "Verify host key before login. Disable forwarding."
                } else {
                    "Verify the server certificate and require NLA.\r\nBlock clipboard, drives, audio and device redirection."
                };
                put(
                    h,
                    POLICY,
                    &format!(
                        "{source}   /   {}\r\nPlanned policy   •   Offline preview\r\n{checks}",
                        entry.endpoint()
                    ),
                );
                return;
            }
        }
        let policy = if self.advanced {
            if ssh {
                "Planned policy: verify host key, disable forwarding."
            } else {
                "Planned policy: verify certificate, require NLA, block redirection."
            }
        } else {
            "Never enter credentials here. Saving does not connect."
        };
        put(h, POLICY, &format!("{tip}\r\n{policy}"));
    }

    unsafe fn commit(&mut self, next: Catalogue, index: Option<usize>) -> Result<(), &'static str> {
        if !self.demo {
            store::save(&self.original, next.clone())?;
            self.original = Some(next.clone());
        }
        let fav = if let Some(old) = index
            .or(self.selected)
            .and_then(|i| self.data.connections.get(i))
        {
            self.favorites
                .rename(old, index.and_then(|i| next.connections.get(i)))
        } else {
            Ok(())
        };
        #[cfg(feature = "embedded")]
        self.pool.ended.clear();
        self.data = next;
        self.page = Page::View;
        self.filter = 0;
        put(self.hwnd, SEARCH, "");
        if let Some(i) = index {
            self.activate(i);
        } else {
            self.secondary = None;
            self.only = false;
            self.workspace = Workspace::default();
            self.refresh(None);
        }
        SetFocus(GetDlgItem(self.hwnd, LIST));
        put(
            self.hwnd,
            STATUS,
            if self.demo {
                "Demo updated in memory. Changes disappear on close."
            } else {
                "Profiles saved locally. No connection was opened."
            },
        );
        fav.map_err(|_| {
            "Profile saved, but favorites could not be updated. Reload and check favorites."
        })
    }
    unsafe fn sync_split(&mut self, want: Option<usize>) {
        #[cfg(feature = "embedded")]
        if self.focused != want {
            self.unfocus();
        }
        if self.secondary.is_some() && self.secondary == want {
            self.secondary = self
                .selected
                .filter(|old| Some(*old) != want && self.workspace.tabs.contains(old));
        }
        if !self
            .secondary
            .is_some_and(|i| self.workspace.tabs.contains(&i))
            || want.is_none()
        {
            self.secondary = None;
        }
    }
    unsafe fn drop_item(&mut self, source: i32, row: usize, target: i32, dest: usize) {
        if self.page != Page::View {
            return;
        }
        let start = self.workspace.start;
        let Some(i) = (if source == LIST {
            self.workspace.rows.get(row).and_then(Row::profile)
        } else {
            self.workspace
                .tabs
                .get(start + (source - TAB) as usize)
                .copied()
        }) else {
            return;
        };
        match target {
            LIST => {
                let Some(Row::Folder { path, .. }) = self.workspace.rows.get(dest) else {
                    return;
                };
                #[cfg(feature = "embedded")]
                if self.pool.active.contains_key(&i) {
                    put(self.hwnd, STATUS, "Disconnect before moving a profile.");
                    return;
                }
                let mut e = self.data.connections[i].clone();
                if e.folder.eq_ignore_ascii_case(path) {
                    return;
                }
                if !confirm(
                    self.hwnd,
                    &format!(
                        "Move {} / {} to {}?\n\nThis changes the profile folder.",
                        e.folder, e.name, path
                    ),
                ) {
                    return;
                }
                e.folder = path.clone();
                if let Err(err) =
                    updated(&self.data, Some(i), e).and_then(|next| self.commit(next, Some(i)))
                {
                    put(self.hwnd, STATUS, err);
                }
            }
            TAB..=142 => {
                let to = start + (target - TAB) as usize;
                if let Some(from) = self.workspace.tabs.iter().position(|&id| id == i) {
                    self.workspace.tabs.remove(from);
                }
                self.workspace
                    .tabs
                    .insert(to.min(self.workspace.tabs.len()), i);
                self.activate(i);
            }
            CANVAS | SECOND => {
                if self.selected.is_some()
                    && self.selected != Some(i)
                    && (target == SECOND || self.secondary.is_none())
                {
                    if !self.workspace.tabs.contains(&i) {
                        self.workspace.tabs.push(i);
                    }
                    self.secondary = Some(i);
                    self.show();
                } else {
                    self.activate(i);
                }
            }
            _ => {}
        }
    }
    unsafe fn activate(&mut self, i: usize) {
        self.only = false;
        self.filter = 0;
        put(self.hwnd, SEARCH, "");
        self.workspace.reveal(&self.data.connections[i]);
        self.refresh(Some(i));
    }
    unsafe fn review_import(&mut self, e: Entry) -> Result<(), &'static str> {
        let h = self.hwnd;
        self.command(ADD, 0)?;
        put(h, NAME, &e.name);
        put(h, FOLDER, &e.folder);
        put(h, HOST, &e.host);
        put(h, PORT, &e.port.map(|p| p.to_string()).unwrap_or_default());
        put(h, PROTOCOL, "RDP");
        self.hint();
        put(
            h,
            STATUS,
            "Review the destination and environment. Only the endpoint will be imported.",
        );
        Ok(())
    }
    unsafe fn command(&mut self, id: i32, event: u32) -> Result<(), &'static str> {
        let h = self.hwnd;
        let field = |id| text(GetDlgItem(h, id));
        let editing = self.page != Page::View;
        #[cfg(feature = "embedded")]
        {
            if matches!(
                id,
                ADD | NEW_FOLDER | CHILD_FOLDER | EDIT | IMPORT | SPLIT | SECOND | SWAP | MODE
            ) {
                self.unfocus();
            }
            if self.page == Page::Login {
                if !self.demo
                    && (matches!(id, CANCEL | 181 | 182 | sessions::SUBMIT)
                        || quality::CONTROLS.contains(&id))
                {
                    return self.auth(id);
                }
                return Ok(());
            }
            if !self.pool.active.is_empty() && matches!(id, REMOVE | RELOAD) {
                return Err("Disconnect sessions before removing or reloading profiles.");
            }
            if id == EDIT
                && self
                    .selected
                    .is_some_and(|i| self.pool.active.contains_key(&i))
            {
                return Err("Disconnect before editing this profile.");
            }
        }
        if self.page == Page::Folder && !matches!(id, SAVE | CANCEL) {
            return Ok(());
        }
        if editing
            && !matches!(
                id,
                REMOVE | MODE | CANCEL | SAVE | PROTOCOL | PROD | CHOOSE_FOLDER
            )
        {
            return Ok(());
        }
        match id {
            ONLY => {
                self.only = !self.only;
                self.refresh(self.selected);
            }
            STAR => {
                if let Some(i) = self.selected {
                    self.favorites.toggle(&self.data.connections[i])?;
                    self.refresh(Some(i));
                }
            }
            SECOND | SWAP if event == 0 => {
                if let Some(i) = self.secondary {
                    self.activate(i);
                }
            }
            SPLIT => {
                if let Some(i) = self.selected {
                    if self.secondary.take().is_none() {
                        let other = self
                            .workspace
                            .cycle(Some(i), false)
                            .filter(|j| *j != i)
                            .or_else(|| self.ids.iter().copied().find(|j| *j != i))
                            .ok_or("Open another profile to compare.")?;
                        if !self.workspace.tabs.contains(&other) {
                            self.workspace.tabs.push(other);
                        }
                        self.secondary = Some(other);
                        put(
                            h,
                            STATUS,
                            "Left pane controls input   ·   F6 swaps panes   ·   Ctrl+Alt+Home releases input",
                        );
                    } else {
                        put(h, STATUS, "Single pane");
                    }
                    self.show();
                }
            }
            RESET_SEARCH => {
                self.only = false;
                self.filter = 0;
                put(h, SEARCH, "");
                self.refresh(self.selected);
                SetFocus(GetDlgItem(h, LIST));
            }
            IMPORT | FROM_FILE => {
                if let Some(e) = pick(h)? {
                    self.review_import(e)?;
                }
            }
            #[cfg(feature = "embedded")]
            CONNECT if !self.demo => return self.auth(id),
            #[cfg(not(feature = "embedded"))]
            CONNECT if !self.demo => {
                if let Some(i) = self.selected {
                    let e = &self.data.connections[i];
                    let note = if kind(e) == "SSH" {
                        "Windows OpenSSH uses your local username and requires a known host key."
                    } else {
                        "Review the certificate and device sharing in Windows Remote Desktop."
                    };
                    let environment = if e.production {
                        "PRODUCTION"
                    } else {
                        "Standard"
                    };
                    let prompt=format!(
"Open {} in a separate window?\n\n{environment}  /  {}  /  {}\n{}\n\n{note}\nClosing this tab will not end the session.",
kind(e),e.folder,e.name,e.endpoint());
                    if confirm(h, &prompt) {
                        if store::load()? != self.original {
                            return Err(
                                "Profiles changed on disk. Reload and confirm the target again.",
                            );
                        }
                        live::launch(e)?;
                        put(h,STATUS,"Client started. Check connection status and disconnect in its own window.");
                    }
                }
            }
            SEARCH if event == EN_CHANGE => self.refresh(self.selected),
            LIST if matches!(event, LBN_SELCHANGE | 0) => {
                let list = GetDlgItem(h, LIST);
                let pos = SendMessageW(list, LB_GETCURSEL, 0, 0) as usize;
                match self.workspace.rows.get(pos) {
                    Some(Row::Profile { index, .. }) => {
                        let i = *index;
                        self.sync_split(Some(i));
                        self.selected = Some(i);
                        self.workspace.open(i);
                        self.show();
                    }
                    Some(Row::Folder { path, expanded, .. }) => {
                        if event != 0
                            && [VK_UP, VK_DOWN, VK_HOME, VK_END, VK_PRIOR, VK_NEXT]
                                .iter()
                                .any(|&k| GetKeyState(k as i32) < 0)
                        {
                            return Ok(());
                        }
                        let path = path.clone();
                        let key = path.to_ascii_lowercase();
                        if *expanded {
                            self.workspace.closed.insert(key);
                        } else {
                            self.workspace.closed.remove(&key);
                        }
                        if !field(SEARCH).is_empty() {
                            put(h, SEARCH, "");
                        }
                        self.refresh(self.selected);
                        if let Some(n) = self
                            .workspace
                            .rows
                            .iter()
                            .position(|r| matches!(r,Row::Folder{path:p,..} if *p==path))
                        {
                            SendMessageW(list, LB_SETCURSEL, n, 0);
                        }
                    }
                    None => {}
                }
            }
            TAB..=142 => {
                if let Some(&i) = self
                    .workspace
                    .tabs
                    .get(self.workspace.start + (id - TAB) as usize)
                {
                    self.activate(i);
                }
            }
            NEXT | BACK => {
                if let Some(i) = self.workspace.cycle(self.selected, id == BACK) {
                    self.activate(i);
                }
            }
            CLOSE..=153 => {
                let slot = if id == 153 {
                    self.workspace
                        .tabs
                        .iter()
                        .position(|i| Some(*i) == self.selected)
                        .unwrap_or(usize::MAX)
                } else {
                    self.workspace.start + (id - CLOSE) as usize
                };
                #[cfg(feature = "embedded")]
                if let Some(&i) = self.workspace.tabs.get(slot) {
                    self.unfocus();
                    self.pool.active.remove(&i);
                    self.pool.ended.remove(&i);
                }
                if let Some(i) = self.workspace.close(slot, self.selected) {
                    self.activate(i);
                } else {
                    self.refresh(None);
                }
                SetFocus(GetDlgItem(h, LIST));
            }
            SIDEBAR if !editing => {
                let key = wide("LibraryHidden");
                if sidebar_width(h) > 0 {
                    if SetPropW(h, key.as_ptr(), 1usize as HANDLE) == 0 {
                        return Err("Could not collapse the library.");
                    }
                    put(h, SIDEBAR, "Library");
                } else {
                    RemovePropW(h, key.as_ptr());
                    put(h, SIDEBAR, "Hide");
                }
                self.sync_library(false);
                layout(h);
                SetFocus(GetDlgItem(h, SIDEBAR));
                put(h,STATUS,"Ctrl+B   Toggle library      Ctrl+K   Find a connection      Ctrl+Tab   Next tab");
            }
            MODE => {
                self.advanced = !self.advanced;
                self.hint();
            }
            FILTER..=123 => {
                self.filter = id - FILTER;
                self.refresh(self.selected);
            }
            NEW_FOLDER | CHILD_FOLDER => {
                let parent = if id == CHILD_FOLDER {
                    let pos = SendMessageW(GetDlgItem(h, LIST), LB_GETCURSEL, 0, 0) as usize;
                    match self.workspace.rows.get(pos) {
                        Some(Row::Folder { path, .. }) => Some(path.clone()),
                        _ => Some(
                            self.data.connections[self
                                .selected
                                .ok_or("Select a folder or connection first.")?]
                            .folder
                            .clone(),
                        ),
                    }
                } else {
                    None
                };
                self.previous = self.selected;
                self.page = Page::Folder;
                self.show();
                if let Some(parent) = parent {
                    put(h, FOLDER, &format!("{parent}/"));
                    SendMessageW(GetDlgItem(h, FOLDER), EM_SETSEL, 600, 600);
                }
                put(
                    h,
                    STATUS,
                    "Enter a path like Sites/North    ·    Ctrl+S to create    ·    Esc to cancel",
                );
                SetFocus(GetDlgItem(h, FOLDER));
            }
            CHOOSE_FOLDER if matches!(self.page, Page::New | Page::Edit) => {
                let paths = self.data.folder_paths();
                if paths.is_empty() {
                    return Ok(());
                }
                let current = field(FOLDER);
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return Err("Folder picker unavailable. Enter the folder path directly.");
                }
                for (i, path) in paths.iter().enumerate() {
                    let flags = if path.eq_ignore_ascii_case(current.trim()) {
                        MF_STRING | MF_CHECKED
                    } else {
                        MF_STRING
                    };
                    let label = wide(&path.replace('&', "&&"));
                    if AppendMenuW(menu, flags, i + 1, label.as_ptr()) == 0 {
                        DestroyMenu(menu);
                        return Err("Cannot display all folders. Enter the folder path directly.");
                    }
                }
                let mut rect = std::mem::zeroed();
                GetWindowRect(GetDlgItem(h, FOLDER), &mut rect);
                let chosen = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_NONOTIFY,
                    rect.left,
                    rect.bottom,
                    0,
                    h,
                    null(),
                );
                DestroyMenu(menu);
                SetFocus(GetDlgItem(h, FOLDER));
                if chosen > 0 {
                    if let Some(path) = paths.get(chosen as usize - 1) {
                        put(h, FOLDER, path);
                    }
                }
            }
            ADD | NEW_RDP | NEW_SSH | EDIT => {
                let pos = SendMessageW(GetDlgItem(h, LIST), LB_GETCURSEL, 0, 0) as usize;
                let parent = match self.workspace.rows.get(pos) {
                    Some(Row::Folder { path, .. }) => Some(path.clone()),
                    _ => None,
                };
                self.previous = self.selected;
                self.page = if id != EDIT {
                    self.selected = None;
                    Page::New
                } else if self.selected.is_some() {
                    Page::Edit
                } else {
                    return Ok(());
                };
                self.show();
                if id != EDIT {
                    if let Some(path) = parent {
                        put(h, FOLDER, &path);
                    }
                }
                if matches!(id, NEW_SSH | NEW_RDP) {
                    put(h, PROTOCOL, if id == NEW_SSH { "SSH" } else { "RDP" });
                    self.hint();
                }
                SetFocus(GetDlgItem(h, NAME));
                SendMessageW(GetDlgItem(h, NAME), EM_SETSEL, 0, -1);
                put(
                    h,
                    STATUS,
                    "Ctrl+S   Save profile      Esc   Cancel      Never enter credentials",
                );
            }
            CANCEL if editing => {
                let list = GetDlgItem(h, LIST);
                let pos = SendMessageW(list, LB_GETCURSEL, 0, 0) as usize;
                let restore_folder = self.page == Page::Folder
                    && matches!(self.workspace.rows.get(pos), Some(Row::Folder { .. }));
                self.page = Page::View;
                self.refresh(self.previous);
                if restore_folder {
                    SendMessageW(list, LB_SETCURSEL, pos, 0);
                }
                SetFocus(GetDlgItem(h, SEARCH));
                put(h, STATUS, "Changes discarded.");
            }
            PROTOCOL if editing => {
                put(h, id, if field(id) == "RDP" { "SSH" } else { "RDP" });
                self.hint();
            }
            PROD if editing => {
                put(
                    h,
                    id,
                    if field(id) == "Production" {
                        "Standard"
                    } else {
                        "Production"
                    },
                );
                self.hint();
            }
            SAVE if self.page == Page::Folder => {
                let path = field(FOLDER);
                let mut next = self.data.clone();
                next.add_folder(path.clone())?;
                if !self.demo {
                    store::save(&self.original, next.clone())?;
                    self.original = Some(next.clone());
                }
                self.data = next;
                self.page = Page::View;
                self.only = false;
                self.filter = 0;
                put(h, SEARCH, "");
                self.workspace.closed.retain(|key| {
                    !format!("{}/", path.to_ascii_lowercase()).starts_with(&format!("{key}/"))
                });
                self.refresh(self.previous);
                let list = GetDlgItem(h, LIST);
                if let Some(row) = self.workspace.rows.iter().position(
                    |r| matches!(r,Row::Folder{path:p,..} if p.eq_ignore_ascii_case(&path)),
                ) {
                    SendMessageW(list, LB_SETCURSEL, row, 0);
                }
                SetFocus(list);
                put(h,STATUS,"Folder created. Choose New profile to add a connection here, or drag a profile into it.");
            }
            SAVE if editing => {
                let entry = Entry {
                    name: field(NAME),
                    folder: field(FOLDER),
                    host: field(HOST),
                    production: field(PROD) == "Production",
                    port: port(&field(PORT))?,
                    protocol: if field(PROTOCOL) == "RDP" {
                        Protocol::Rdp
                    } else {
                        Protocol::Ssh
                    },
                };
                let next = updated(&self.data, self.selected, entry)?;
                self.commit(
                    next,
                    Some(self.selected.unwrap_or(self.data.connections.len())),
                )?;
            }
            REMOVE if self.page == Page::Edit => {
                if let Some(i) = self.selected {
                    let e = &self.data.connections[i];
                    if confirm(
                        h,
                        &format!(
                            "Remove {} / {} from this catalogue?\n\n{}",
                            e.folder,
                            e.name,
                            e.endpoint()
                        ),
                    ) {
                        let mut next = self.data.clone();
                        next.connections.remove(i);
                        self.commit(next, None)?;
                    }
                }
            }
            RELOAD if !self.demo => {
                let favorites = favorites::Favorites::load(false)?;
                self.original = store::load()?;
                self.favorites = favorites;
                self.secondary = None;
                self.only = false;
                self.workspace = Workspace::default();
                #[cfg(feature = "embedded")]
                self.pool.ended.clear();
                self.data = self.original.clone().unwrap_or_else(empty);
                self.refresh((!self.data.connections.is_empty()).then_some(0));
                put(h, STATUS, "Reloaded from local storage.");
            }
            _ => {}
        }
        Ok(())
    }
}
fn empty() -> Catalogue {
    Catalogue {
        version: 1,
        folders: Vec::new(),
        connections: Vec::new(),
    }
}
unsafe fn pick(h: HWND) -> Result<Option<Entry>, &'static str> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 32768];
    let filter = wide("Remote Desktop (*.rdp)\0*.rdp\0");
    let mut cfg = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: h,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST
            | OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_DONTADDTORECENT
            | OFN_EXPLORER,
        ..std::mem::zeroed()
    };
    if GetOpenFileNameW(&mut cfg) == 0 {
        return if CommDlgExtendedError() == 0 {
            Ok(None)
        } else {
            Err("Cannot open file picker")
        };
    }
    let len = buf.iter().position(|&x| x == 0).ok_or("Invalid path")?;
    import::read(std::path::Path::new(&std::ffi::OsString::from_wide(
        &buf[..len],
    )))
    .map(Some)
}
unsafe fn confirm(h: HWND, s: &str) -> bool {
    MessageBoxW(
        h,
        wide(s).as_ptr(),
        wide("Remote Manager").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
    ) == IDYES
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let m = &mut *(l as *mut MINMAXINFO);
            m.ptMinTrackSize = POINT {
                x: scale(h, 900),
                y: scale(h, 620),
            };
            0
        }
        WM_SIZE => {
            if w != SIZE_MINIMIZED as usize {
                layout(h)
            }
            0
        }
        WM_DPICHANGED => {
            let r = *(l as *const RECT);
            with_app(|app| app.set_fonts());
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(h);
            0
        }
        #[cfg(feature = "embedded")]
        motion::READY => {
            with_app(|a| a.tick());
            0
        }
        #[cfg(feature = "embedded")]
        WM_TIMER if w == 1 => {
            // Do not hold the application borrow across the modal message loop.
            thread_local! { static REVIEWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
            let mut pending = None;
            with_app(|a| {
                a.tick();
                if !REVIEWING.get() {
                    pending = a.pool.active.values_mut().find_map(|s| s.review.take());
                }
            });
            if let Some(review) = pending {
                REVIEWING.set(true);
                let flags = if review.decision.is_some() {
                    MB_YESNO | MB_DEFBUTTON2
                } else {
                    MB_OK
                };
                let answer = MessageBoxW(
                    h,
                    wide(&review.text).as_ptr(),
                    wide("Review RDP certificate").as_ptr(),
                    flags | MB_ICONWARNING,
                );
                if let Some(reply) = review.decision {
                    let _ = reply.try_send(answer == IDYES);
                }
                REVIEWING.set(false);
            }
            0
        }
        #[cfg(feature = "embedded")]
        WM_ACTIVATEAPP if w == 0 => {
            with_app(|a| a.unfocus());
            0
        }
        WM_PAINT => {
            paint::base(h);
            0
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            update_colors(h);
            RedrawWindow(h, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            DefWindowProcW(h, msg, w, l)
        }
        WM_ERASEBKGND => 1,
        WM_MEASUREITEM => {
            (*(l as *mut MEASUREITEMSTRUCT)).itemHeight = scale(h, 39) as u32;
            1
        }
        WM_DRAWITEM => {
            paint::item(h, &*(l as *const DRAWITEMSTRUCT));
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as HWND);
            let bg = match id {
                SEARCH | NAME | HOST | FOLDER | PORT => FIELD,
                3 | COUNT | LIST | 10 | EMPTY => PANEL,
                _ => BG,
            };
            let fg = match id {
                2 => MINT,
                ENV if text(l as HWND) == "PRODUCTION" => GOLD,
                1 | DETAIL | NAME | HOST | FOLDER | PORT | SEARCH => WHITE,
                _ => MUTED,
            };
            SetBkColor(dc, surface(bg));
            SetTextColor(dc, ink(fg));
            brush(dc, bg) as isize
        }
        WM_COMMAND => {
            with_app(|app| {
                if let Err(e) = app.command((w & 65535) as i32, (w >> 16) as u32) {
                    put(h, STATUS, e);
                }
            });
            0
        }
        WM_CLOSE => {
            let mut close = false;
            with_app(|app| {
                close = app.page == Page::View
                    || confirm(h, "Discard this edit and close Remote Manager?")
            });
            if close {
                DestroyWindow(h);
            }
            0
        }
        WM_DESTROY => {
            crate::gpu_ui::shutdown();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}
unsafe fn run() -> Result<(), &'static str> {
    let _graphics = paint::Graphics::start()?;
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let (demo, incoming) = match std::env::args_os().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, None),
        [flag] if flag == "--demo" => (true, None),
        [flag, path] if flag == "--import" => {
            (false, Some(import::read(std::path::Path::new(path))?))
        }
        [path]
            if std::path::Path::new(path)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rdp")) =>
        {
            (false, Some(import::read(std::path::Path::new(path))?))
        }
        _ => return Err("Use --demo or --import with a local .rdp file."),
    };
    let original = if demo {
        Some(parse(include_bytes!("../demo.json").as_slice())?)
    } else {
        store::load()?
    };
    let data = original.clone().unwrap_or_else(empty);
    let instance = GetModuleHandleW(null());
    let class = wide("WrtRemoteProfiles");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        lpszClassName: class.as_ptr(),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..std::mem::zeroed()
    };
    if RegisterClassW(&wc) == 0 {
        return Err("Window registration failed");
    }
    let h = CreateWindowExW(
        0,
        class.as_ptr(),
        wide("Remote Manager  •  Windows Rust Toolkit").as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1100,
        760,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if h.is_null() {
        return Err("Cannot create window");
    }
    update_colors(h);
    let mut app = App {
        #[cfg(feature = "embedded")]
        pool: sessions::Pool::default(),
        #[cfg(feature = "embedded")]
        focused: None,
        secondary: None,
        favorites: favorites::Favorites::load(demo)?,
        only: false,
        workspace: Workspace::default(),
        previous: None,
        hwnd: h,
        original,
        data,
        ids: vec![],
        selected: None,
        filter: 0,
        advanced: false,
        page: Page::View,
        demo,
        fonts: [null_mut(); 3],
    };
    app.create()?;
    let importing = incoming.is_some();
    if let Some(e) = incoming {
        app.review_import(e)?;
    }
    drag::install(h)?;
    APP.with(|v| *v.borrow_mut() = Some(app));
    let mut work = std::mem::zeroed::<RECT>();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as _, 0) != 0 {
        let w = scale(h, 1200).min(work.right - work.left);
        let height = scale(h, 810).min(work.bottom - work.top);
        MoveWindow(
            h,
            (work.right + work.left - w) / 2,
            (work.bottom + work.top - height) / 2,
            w,
            height,
            1,
        );
    }
    ShowWindow(h, SW_SHOW);
    SetFocus(GetDlgItem(h, if importing { NAME } else { SEARCH }));
    let mut msg = std::mem::zeroed::<MSG>();
    loop {
        let result = GetMessageW(&mut msg, null_mut(), 0, 0);
        if result == 0 {
            break;
        }
        if result < 0 {
            return Err("Message loop failed");
        }
        #[cfg(feature = "embedded")]
        {
            let mut handled = false;
            with_app(|a| {
                if a.focused.is_some()
                    && (GetFocus() != GetDlgItem(h, CANVAS)
                        || a.focused != a.selected
                        || a.page != Page::View)
                {
                    a.unfocus();
                }
                handled = a.route(&msg);
            });
            if handled {
                continue;
            }
        }
        if msg.message == WM_KEYDOWN {
            let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
            let command = match (msg.wParam as u16, ctrl) {
                (VK_B, true) => SIDEBAR,
                (VK_F | VK_K, true) => {
                    if sidebar_width(h) == 0 {
                        SendMessageW(h, WM_COMMAND, SIDEBAR as usize, 0);
                    }
                    let s = GetDlgItem(h, SEARCH);
                    SetFocus(s);
                    SendMessageW(s, EM_SETSEL, 0, -1);
                    continue;
                }
                (VK_TAB, true) => {
                    if GetKeyState(VK_SHIFT as i32) < 0 {
                        BACK
                    } else {
                        NEXT
                    }
                }
                (VK_W, true) => 153,
                (VK_D, true) => STAR,
                (VK_OEM_5, true) => SPLIT,
                (VK_E, true) => EDIT,
                (VK_M, true) => MODE,
                (VK_N, true) if GetKeyState(VK_SHIFT as i32) < 0 => NEW_FOLDER,
                (VK_N, true) => ADD,
                (VK_I, true) => IMPORT,
                (VK_F6, false) => SECOND,
                (VK_S, true) => SAVE,
                (VK_F4, false) if msg.hwnd == GetDlgItem(h, FOLDER) => CHOOSE_FOLDER,
                (VK_F5, false) => RELOAD,
                (VK_ESCAPE, false) if msg.hwnd == GetDlgItem(h, SEARCH) => {
                    put(h, SEARCH, "");
                    continue;
                }
                (VK_RETURN, false) if msg.hwnd == GetDlgItem(h, SEARCH) => {
                    let list = GetDlgItem(h, LIST);
                    if SendMessageW(list, LB_GETCOUNT, 0, 0) > 0 {
                        SetFocus(list);
                    }
                    continue;
                }
                (VK_ESCAPE, false) => CANCEL,
                #[cfg(feature = "embedded")]
                (VK_RETURN, false)
                    if [sessions::LOGIN, sessions::PASS, sessions::PIN]
                        .iter()
                        .any(|&id| msg.hwnd == GetDlgItem(h, id)) =>
                {
                    sessions::SUBMIT
                }
                (VK_RETURN, false) if msg.hwnd == GetDlgItem(h, LIST) => LIST,
                _ => 0,
            };
            if command != 0 {
                SendMessageW(h, WM_COMMAND, command as usize, 0);
                continue;
            }
        }
        if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|v| {
        if let Some(app) = v.take() {
            #[cfg(feature = "embedded")]
            let app = {
                let mut app = app;
                app.pool.shutdown();
                app
            };
            for f in app.fonts {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    });
    Ok(())
}
fn main() {
    // SAFETY: the window, controls and message loop all run on this thread.
    unsafe {
        if let Err(e) = run() {
            MessageBoxW(
                null_mut(),
                wide(e).as_ptr(),
                wide("Remote Manager").as_ptr(),
                MB_ICONERROR,
            );
            std::process::exit(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Catalogue {
        parse(include_bytes!("../example.json").as_slice()).unwrap()
    }

    #[test]
    fn production_and_search_use_original_indices() {
        let c = sample();
        assert_eq!(filtered(&c, "", 0), vec![1, 0]);
        assert_eq!(filtered(&c, "3389", 3), vec![0]);
        assert_eq!(filtered(&c, "LaB", 2), vec![1]);
        assert_eq!(filtered(&c, "db8  LAB ssh", 0), vec![1]);
        assert_eq!(filtered(&c, "3389 production desktop", 1), vec![0]);
        assert!(filtered(&c, "console windows", 0).is_empty());
        assert!(filtered(&c, "ssh lab", 1).is_empty());
        assert!(filtered(&c, "db8", 1).is_empty());
    }

    #[test]
    fn edit_validates_before_replacing() {
        let c = sample();
        let mut e = c.connections[1].clone();
        e.name = "Replacement".into();
        assert_eq!(updated(&c, Some(1), e.clone()).unwrap().connections[1], e);
        assert!(updated(&c, Some(88), e.clone()).is_err());
        assert!(updated(&c, None, c.connections[0].clone()).is_err());
        e.host = "admin@host".into();
        assert!(updated(&c, None, e).is_err());
        assert_eq!(c, sample());
    }

    #[test]
    fn port_bounds_and_default() {
        assert_eq!(port(""), Ok(None));
        assert_eq!(port("65535"), Ok(Some(65535)));
        for bad in ["+22", "-22", "0", "65536", " 22", "22:"] {
            assert!(port(bad).is_err());
        }
    }
}
