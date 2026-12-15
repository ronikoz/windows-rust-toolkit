pub use std::{
    mem::zeroed,
    ptr::{null, null_mut},
};
pub use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub unsafe fn set(h: HWND, s: &str) {
    SetWindowTextW(h, wide(s).as_ptr());
}
pub unsafe fn text(h: HWND) -> String {
    let mut buf = vec![0; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..n as usize])
}
pub unsafe fn child(
    parent: HWND,
    id: usize,
    class: &str,
    label: &str,
    style: u32,
    rect: [i32; 4],
) -> HWND {
    let [x, y, w, h] = rect;
    let ctl = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(label).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        w,
        h,
        parent,
        id as _,
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(
        ctl,
        WM_SETFONT,
        GetStockObject(DEFAULT_GUI_FONT) as usize,
        1,
    );
    ctl
}
pub unsafe fn table(parent: HWND, id: usize, headers: &[(&str, i32)], rect: [i32; 4]) -> HWND {
    let list = child(
        parent,
        id,
        "SysListView32",
        "Events",
        WS_TABSTOP | WS_BORDER | LVS_REPORT | LVS_OWNERDATA | LVS_SINGLESEL | LVS_SHOWSELALWAYS,
        rect,
    );
    SendMessageW(
        list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        0,
        (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
    );
    for (i, (s, w)) in headers.iter().enumerate() {
        let mut label = wide(s);
        let mut col: LVCOLUMNW = zeroed();
        col.mask = LVCF_WIDTH | LVCF_TEXT | LVCF_SUBITEM;
        col.cx = *w;
        col.pszText = label.as_mut_ptr();
        col.iSubItem = i as i32;
        SendMessageW(list, LVM_INSERTCOLUMNW, i, &col as *const _ as _);
    }
    list
}
pub unsafe fn fill(item: &LVITEMW, s: &str) {
    if item.mask & LVIF_TEXT != 0 && !item.pszText.is_null() && item.cchTextMax > 0 {
        let buf = wide(s);
        let mut n = buf.len().min(item.cchTextMax as usize) - 1;
        if n > 0 && (0xd800..=0xdbff).contains(&buf[n - 1]) {
            n -= 1;
        }
        std::ptr::copy_nonoverlapping(buf.as_ptr(), item.pszText, n);
        *item.pszText.add(n) = 0;
    }
}
#[test]
fn truncation_keeps_utf16_pairs() {
    let mut buf = [0u16; 3];
    let item = LVITEMW {
        mask: LVIF_TEXT,
        pszText: buf.as_mut_ptr(),
        cchTextMax: 3,
        // SAFETY: all unused fields are integers and nullable pointers.
        ..unsafe { zeroed() }
    };
    // SAFETY: the destination is writable for the declared length.
    unsafe { fill(&item, "a😀") };
    assert_eq!(&buf[..2], &[97, 0]);
}
pub unsafe fn run(title: &str, proc: WNDPROC) -> std::io::Result<()> {
    InitCommonControls();
    let cls = wide("EventToolkitWindow");
    let mut wc: WNDCLASSW = zeroed();
    wc.lpfnWndProc = proc;
    wc.hInstance = GetModuleHandleW(null());
    wc.lpszClassName = cls.as_ptr();
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = (COLOR_BTNFACE + 1) as _;
    if RegisterClassW(&wc) == 0 {
        return Err(std::io::Error::last_os_error());
    }
    let h = CreateWindowExW(
        0,
        cls.as_ptr(),
        wide(title).as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1120,
        750,
        null_mut(),
        null_mut(),
        wc.hInstance,
        null(),
    );
    if h.is_null() {
        return Err(std::io::Error::last_os_error());
    }
    ShowWindow(h, SW_SHOWNOACTIVATE);
    let mut msg: MSG = zeroed();
    loop {
        match GetMessageW(&mut msg, null_mut(), 0, 0) {
            -1 => return Err(std::io::Error::last_os_error()),
            0 => break,
            _ => {}
        }
        if msg.message == WM_KEYDOWN {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
            if msg.wParam == VK_F8 as usize && IsWindowVisible(GetDlgItem(h, 29)) != 0 {
                SendMessageW(h, WM_COMMAND, 29, 0);
                continue;
            }
            if msg.wParam == VK_F as usize && GetKeyState(VK_CONTROL as i32) < 0 {
                let search = GetDlgItem(h, 5);
                SetFocus(search);
                SendMessageW(search, EM_SETSEL, 0, -1);
                continue;
            }
            if msg.wParam == VK_RETURN as usize && msg.hwnd == GetDlgItem(h, 5) {
                SendMessageW(h, WM_COMMAND, 11, 0);
                continue;
            }
        }
        if IsDialogMessageW(h, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}
