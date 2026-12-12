use super::*;
use windows::Win32::{
    Foundation::{CloseHandle, ERROR_TIMEOUT, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{CreateEventW, WaitForSingleObject},
};
struct Signal(HANDLE);
impl Drop for Signal {
    fn drop(&mut self) {
        // SAFETY: the subscription is dropped before this owned kernel event.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
pub fn subscribe(
    channel: &str,
    mut tick: impl FnMut(Option<serde_json::Value>) -> Result<bool>,
) -> Result<()> {
    if channel.is_empty() || channel.contains(['\\', ':', '*', '?']) {
        return Err("invalid local channel".into());
    }
    let name: Vec<_> = channel.encode_utf16().chain([0]).collect();
    // SAFETY: unnamed auto-reset event, local session, no callback or borrowed context.
    let signal = Signal(unsafe { CreateEventW(None, false, true, PCWSTR::null())? });
    let query = Owned(unsafe {
        EvtSubscribe(
            None,
            Some(signal.0),
            PCWSTR(name.as_ptr()),
            windows::core::w!("*"),
            None,
            None,
            None,
            EvtSubscribeToFutureEvents.0 | EvtSubscribeStrict.0,
        )?
    });
    if query.0 .0 == 0 {
        return Err("null subscription".into());
    }
    // SAFETY: null creates an empty, session-only bookmark.
    let bookmark = Owned(unsafe { EvtCreateBookmark(PCWSTR::null())? });
    eprintln!("subscribed future-only");
    while tick(None)? {
        // SAFETY: signal remains live through each bounded wait.
        match unsafe { WaitForSingleObject(signal.0, 100) } {
            WAIT_TIMEOUT => continue,
            WAIT_OBJECT_0 => (),
            _ => return Err("subscription wait failed".into()),
        }
        loop {
            let mut slot = [0];
            let mut n = 0;
            // SAFETY: live subscription and one writable slot. Drain until empty.
            match unsafe { EvtNext(query.0, &mut slot, 100, 0, &mut n) } {
                Err(e)
                    if e.code() == ERROR_NO_MORE_ITEMS.to_hresult()
                        || e.code() == ERROR_TIMEOUT.to_hresult() =>
                {
                    break
                }
                Err(e) => return Err(e.into()),
                Ok(()) if n == 1 && slot[0] != 0 => {
                    let event = Owned(EVT_HANDLE(slot[0]));
                    let row = crate::summary(&render(&event)?)?;
                    // SAFETY: bookmark and event are valid and owned on this thread.
                    unsafe { EvtUpdateBookmark(bookmark.0, event.0)? }
                    drop(event);
                    if !tick(Some(row))? {
                        return Ok(());
                    }
                }
                _ => return Err("invalid subscription result".into()),
            }
        }
    }
    Ok(())
}
