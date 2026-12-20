#[path = "../native.rs"]
mod native;
pub use native::*;

pub unsafe fn table(parent: HWND, id: usize, headers: &[(&str, i32)], rect: [i32; 4]) -> HWND {
    native_table(parent, "Events", id, headers, rect)
}
pub unsafe fn run(title: &str, proc: WNDPROC) -> std::io::Result<()> {
    run_native(title, proc, shortcuts)
}
unsafe fn shortcuts(h: HWND, msg: &MSG) -> bool {
    if msg.message == WM_KEYDOWN {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
        if GetKeyState(VK_CONTROL as i32) < 0 && matches!(msg.wParam as u16, VK_B | VK_L) {
            if msg.lParam & (1 << 30) == 0 {
                SendMessageW(
                    h,
                    WM_COMMAND,
                    if msg.wParam == VK_B as usize { 51 } else { 45 },
                    0,
                );
            }
            return true;
        }
        if msg.wParam == VK_F1 as usize {
            key_guide(h,"Ctrl+B    Toggle log navigation\r\nCtrl+L    Toggle advanced filters\r\nCtrl+F    Focus search\r\nEnter    Run the search from the search box\r\nF8    Next similar event in the displayed rows\r\n\r\nSelect an event to inspect its message and XML. Ticket draft counts occurrences in this view only. Review the draft before copying with Ctrl+C.");
            return true;
        }
        if msg.wParam == VK_F8 as usize && IsWindowVisible(GetDlgItem(h, 29)) != 0 {
            SendMessageW(h, WM_COMMAND, 29, 0);
            return true;
        }
        if msg.wParam == VK_F as usize && GetKeyState(VK_CONTROL as i32) < 0 {
            let search = GetDlgItem(h, 5);
            SetFocus(search);
            SendMessageW(search, EM_SETSEL, 0, -1);
            return true;
        }
        if msg.wParam == VK_RETURN as usize && msg.hwnd == GetDlgItem(h, 5) {
            SendMessageW(h, WM_COMMAND, 11, 0);
            return true;
        }
    }

    false
}
