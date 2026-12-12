#[path = "../src/gui/win.rs"]
mod win;
use std::cell::RefCell;
use win::*;
thread_local! {static IDS:RefCell<Vec<usize>>=RefCell::new((0..50000).collect());}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    let list = GetDlgItem(h, 5);
    match m {
        WM_CREATE => {
            child(h, 1, "STATIC", "&Search", 0, [10, 10, 60, 24]);
            child(h, 2, "EDIT", "", WS_TABSTOP | WS_BORDER, [70, 10, 240, 24]);
            child(h, 3, "BUTTON", "Cancel", WS_TABSTOP, [320, 10, 80, 24]);
            child(h, 4, "STATIC", "Details 0", 0, [10, 40, 500, 24]);
            let names: Vec<_> = (0..12).map(|i| format!("Field {i}")).collect();
            let t = table(
                h,
                5,
                &names.iter().map(|s| (s.as_str(), 87)).collect::<Vec<_>>(),
                [10, 70, 1080, 620],
            );
            SendMessageW(t, LVM_SETITEMCOUNT, 50000, 0);
            SetTimer(h, 1, 1000, None);
            0
        }
        WM_TIMER => {
            InvalidateRect(list, null(), 0);
            0
        }
        WM_COMMAND => {
            if w == 3 {
                set(GetDlgItem(h, 2), "")
            }
            if w >> 16 == EN_CHANGE as usize {
                let q = text(GetDlgItem(h, 2));
                let n = IDS.with(|ids| {
                    *ids.borrow_mut() = (0..50000).filter(|i| i.to_string().contains(&q)).collect();
                    ids.borrow().len()
                });
                SendMessageW(list, LVM_SETITEMCOUNT, n, 0);
            }
            0
        }
        WM_NOTIFY => {
            match (*(l as *const NMHDR)).code {
                LVN_GETDISPINFOW => {
                    let item = &(*(l as *const NMLVDISPINFOW)).item;
                    IDS.with(|ids| {
                        if let Some(id) = ids.borrow().get(item.iItem as usize) {
                            fill(item, &id.to_string())
                        }
                    });
                }
                LVN_COLUMNCLICK => {
                    IDS.with(|ids| ids.borrow_mut().reverse());
                    InvalidateRect(list, null(), 0);
                }
                LVN_ITEMCHANGED => {
                    let i = (*(l as *const NMLISTVIEW)).iItem;
                    IDS.with(|ids| {
                        if let Some(id) = ids.borrow().get(i as usize) {
                            set(GetDlgItem(h, 4), &format!("Details {id}"))
                        }
                    });
                }
                _ => (),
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
fn main() -> std::io::Result<()> {
    unsafe { run("Native probe", Some(proc)) }
}
