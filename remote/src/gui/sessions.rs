use super::*;
use std::{
    collections::{BTreeSet, HashMap},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
};
use zeroize::Zeroizing;
#[path = "transport.rs"]
mod transport;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
pub use transport::*;
pub struct Session {
    cancelled: Arc<AtomicBool>,
    tx: SyncSender<Input>,
    rx: Receiver<Output>,
    pub ready: bool,
    pub terminal: Option<vt100::Parser>,
    pub sample: quality::Sample,
    pub gpu: gpu::Renderer,
    pub texture: Option<crate::avc::Texture>,
    pub frame: Option<(u16, u16, Vec<u8>)>,
    keys: BTreeSet<u16>,
    mouse: (u16, u16, u8),
    broken: bool,
    pub review: Option<Review>,
}
#[derive(Default)]
pub struct Pool {
    quality: quality::Options,
    pub ended: HashMap<usize, &'static str>,
    pub active: HashMap<usize, Session>,
    retiring: Vec<thread::JoinHandle<()>>,
}
impl Pool {
    pub fn shutdown(&mut self) {
        self.active.clear();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while self.retiring.iter().any(|j| !j.is_finished()) && std::time::Instant::now() < deadline
        {
            thread::sleep(std::time::Duration::from_millis(10));
        }
        for job in self.retiring.drain(..).filter(|j| j.is_finished()) {
            let _ = job.join();
        }
    }
    pub fn start(
        &mut self,
        i: usize,
        req: Request,
        ssh: bool,
        target: usize,
    ) -> Result<(), &'static str> {
        self.retiring.retain(|j| !j.is_finished());
        if self.retiring.len() >= 4 || self.active.contains_key(&i) {
            return Err("Four workers busy. Wait for a session to close.");
        }
        let (tx, rx) = mpsc::sync_channel(128);
        let cancelled = Arc::new(AtomicBool::new(false));
        let input = Inbox::new(rx, cancelled.clone());
        let (output, rx) = mpsc::sync_channel(if ssh { 3 } else { 1 });
        let worker = thread::Builder::new()
            .name("session".into())
            .stack_size(8 * 1024 * 1024)
            .spawn(move || {
                if !ssh {
                    motion::set_target(target);
                }
                let run = if ssh {
                    ssh_session::run
                } else {
                    rdp_session::run
                };
                let result = run(req, input, output.clone());
                let _ = output.send(Output::End(result.err().unwrap_or("Disconnected")));
            })
            .map_err(|_| "Cannot start session worker")?;
        self.ended.remove(&i);
        self.retiring.push(worker);
        self.active.insert(
            i,
            Session {
                cancelled,
                tx,
                rx,
                ready: false,
                terminal: ssh.then(|| vt100::Parser::new(24, 80, 0)),
                frame: None,
                texture: None,
                gpu: Default::default(),
                sample: Default::default(),
                keys: BTreeSet::new(),
                mouse: (0, 0, 0),
                broken: false,
                review: None,
            },
        );
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        let _ = self.tx.try_send(Input::Stop);
    }
}
impl Session {
    fn send(&mut self, input: Input) {
        if self.tx.try_send(input).is_err() {
            self.broken = true;
        }
    }
    fn release(&mut self) {
        for scan in std::mem::take(&mut self.keys) {
            self.send(Input::Key { scan, down: false });
        }
        self.release_mouse();
    }
    fn release_mouse(&mut self) {
        let (x, y, b) = self.mouse;
        if b != 0 {
            self.send(Input::Pointer { x, y, buttons: 0 });
            self.mouse.2 = 0;
        }
    }
    fn poll(&mut self) -> Result<bool, &'static str> {
        if self.broken {
            return Err("Input queue unavailable. Session stopped.");
        }
        let mut dirty = self.texture.is_some() && self.gpu.retry_due();
        for _ in 0..4 {
            match self.rx.try_recv() {
                Ok(Output::Review(request)) => {
                    self.review = Some(request);
                    break;
                }
                Ok(Output::Connected) => self.ready = true,
                Ok(Output::Resizing) => {
                    self.release_mouse();
                    self.texture = None;
                    self.frame = None;
                    self.gpu.release();
                }
                Ok(Output::Terminal(bytes)) => {
                    if let Some(t) = &mut self.terminal {
                        t.process(&bytes)
                    }
                }
                Ok(Output::Screen {
                    width,
                    height,
                    region,
                    texture,
                    bgra,
                    sample,
                }) => {
                    if let Some(t) = texture {
                        self.texture = Some(t);
                        self.frame = Some((width, height, Vec::new()));
                    } else {
                        if self.texture.is_some() && region != frame::Region::full(width, height) {
                            return Err("Missing desktop baseline");
                        }
                        region.apply(&mut self.frame, width, height, bgra)?;
                        if self.texture.take().is_some() {
                            self.gpu.release();
                        }
                    }
                    self.gpu.meter.get_mut().queued(sample);
                    self.gpu.changed(if self.texture.is_some() {
                        frame::Region::full(width, height)
                    } else {
                        region
                    });
                    self.sample = sample;
                }
                Ok(Output::End(reason)) => return Err(reason),
                Err(TryRecvError::Disconnected) => return Err("Session worker stopped"),
                Err(TryRecvError::Empty) => break,
            }
            dirty = true;
        }
        Ok(dirty)
    }
}
pub const LOGIN: i32 = 162;
pub const PASS: i32 = 163;
pub const PIN: i32 = 164;
pub const SUBMIT: i32 = 165;
impl App {
    pub unsafe fn tick(&mut self) {
        let h = self.hwnd;
        let mut refresh = false;
        let ended = &mut self.pool.ended;
        self.pool.active.retain(|i, session| {
            if self.selected != Some(*i) && self.secondary != Some(*i) {
                session.gpu.release();
            }
            let ready = session.ready;
            let dragging = session.mouse.2 != 0;
            let result = session.poll();
            if dragging && session.mouse.2 == 0 && self.selected == Some(*i) {
                let pane = GetDlgItem(h, CANVAS);
                if !pane.is_null() && GetCapture() == pane {
                    ReleaseCapture();
                }
            }
            if let Err(reason) = result {
                ended.insert(*i, reason);
                put(
                    h,
                    STATUS,
                    &format!("{}   /   {}", self.data.connections[*i].name, reason),
                );
                refresh = true;
                return false;
            }
            if ready != session.ready {
                refresh = true;
                put(
                    h,
                    STATUS,
                    "Connected   ·   Click the left pane to type. Ctrl+Alt+Home releases input.",
                );
            }
            // Advance the visible presentation window even when a static
            // desktop stops submitting frames. Never count a timer repaint.
            let diagnostics_changed = session.frame.is_some()
                && (self.selected == Some(*i) || self.secondary == Some(*i))
                && session
                    .gpu
                    .refresh_diagnostics(std::time::Instant::now(), session.sample);
            if result == Ok(true) || (self.advanced && diagnostics_changed) {
                for (id, index) in [(CANVAS, self.selected), (SECOND, self.secondary)] {
                    if Some(*i) == index {
                        InvalidateRect(GetDlgItem(h, id), null(), 0);
                    }
                }
            }
            true
        });
        if self
            .focused
            .is_some_and(|i| !self.pool.active.contains_key(&i))
        {
            self.unfocus();
        }
        if refresh && self.page == Page::View {
            self.show();
        }
        if self.pool.active.is_empty() {
            KillTimer(h, 1);
        }
    }
    pub unsafe fn auth(&mut self, id: i32) -> Result<(), &'static str> {
        self.unfocus();
        let h = self.hwnd;
        let i = self.selected.ok_or("Select a profile")?;
        let e = &self.data.connections[i];
        let ssh = kind(e) == "SSH";
        if !ssh && (id == CONNECT || quality::CONTROLS.contains(&id)) {
            if id == CONNECT {
                self.pool.quality = Default::default();
            }
            self.pool.quality.cycle(id);
            for (ctl, title) in quality::CONTROLS
                .into_iter()
                .zip(self.pool.quality.labels())
            {
                put(h, ctl, title);
            }
            if id != CONNECT {
                put(h, 168, self.pool.quality.hint());
                return Ok(());
            }
        }
        if id == CONNECT {
            if self.pool.active.remove(&i).is_some() {
                put(h, STATUS, "Disconnect requested");
                self.show();
                return Ok(());
            }
            self.previous = self.selected;
            self.page = Page::Login;
            self.show();
            for ctl in [
                4, 5, 6, 7, 8, 9, NAME, FOLDER, HOST, PORT, PROTOCOL, PROD, SAVE, REMOVE,
            ] {
                visible(h, ctl, false);
            }
            for ctl in (LOGIN..=168).chain([181, 182]) {
                visible(h, ctl, ssh || ctl != PIN);
            }
            put(
                h,
                168,
                if ssh {
                    "SSH host key fingerprint   ·   SHA256:…"
                } else {
                    self.pool.quality.hint()
                },
            );
            for ctl in quality::CONTROLS {
                visible(h, ctl, !ssh);
            }
            layout(h);
            put(h, DETAIL, &format!("Sign in   /   {}", e.name));
            put(
                h,
                POLICY,
                &format!(
                    "{}    /    {}\r\n{}",
                    kind(e),
                    e.endpoint(),
                    if ssh {
                        "Verify SHA256 fingerprint out of band before connecting."
                    } else {
                        "Trusted TLS certificate and NLA required. No device sharing."
                    }
                ),
            );
            put(
                h,
                STATUS,
                "Save password uses Windows Credential Manager. Enter the same username to reuse it.",
            );
            SetFocus(GetDlgItem(h, LOGIN));
            return Ok(());
        }
        if matches!(id, SUBMIT | 181 | 182) {
            let user = text(GetDlgItem(h, LOGIN));
            let pin = if ssh {
                text(GetDlgItem(h, PIN))
            } else {
                String::new()
            };

            if user.trim().is_empty()
                || user.chars().any(char::is_control)
                || ssh && !pin.starts_with("SHA256:")
            {
                return Err("Enter username and, for SSH, the verified SHA256 fingerprint.");
            }
            let mut key = vault::target(
                kind(e),
                &e.host,
                e.port.unwrap_or(if ssh { 22 } else { 3389 }),
                &user,
                &pin,
                e.production,
            );
            if id == 181 || id == 182 {
                let action = if id == 181 {
                    "Save or replace the password in Windows Credential Manager"
                } else {
                    "Forget the saved password"
                };
                if !confirm(h,&format!("{action} for {user} at {} ({})? All matching profiles on this PC share this entry.",e.endpoint(),kind(e))){return Ok(());}
                if store::load()? != self.original {
                    return Err("Profiles changed. Cancel and reload.");
                }
                if id == 181 {
                    vault::save(&mut key, &user, &secret(GetDlgItem(h, PASS))?)?;
                    put(
                        h,
                        STATUS,
                        "Password saved on this PC. Leave the password blank and connect.",
                    );
                } else {
                    vault::forget(&key)?;
                    put(h, STATUS, "Saved password removed.");
                }
                return Ok(());
            }
            let source = if GetWindowTextLengthW(GetDlgItem(h, PASS)) == 0 {
                "saved Windows credential"
            } else {
                "entered password"
            };
            if !confirm(
                h,
                &format!(
                    "Connect inside Remote Manager?\nAccount: {user} ({source})\n\n{}   /   {}   /   {}\n{}   /   {}",
                    if e.production {
                        "PRODUCTION"
                    } else {
                        "Standard"
                    },
                    e.folder,
                    e.name,
                    kind(e),
                    e.endpoint()
                ),
            ) {
                return Ok(());
            }
            if store::load()? != self.original {
                return Err("Profiles changed on disk. Cancel and reload.");
            }
            let typed = secret(GetDlgItem(h, PASS))?;
            let password = if typed.is_empty() {
                vault::read(&key)?
            } else {
                typed
            };
            let req = Request {
                quality: self.pool.quality,
                host: e.host.clone(),
                port: e.port.unwrap_or(if ssh { 22 } else { 3389 }),
                user,
                password,
                pin,
            };
            self.pool.start(i, req, ssh, h as usize)?;
            if !ssh {
                if let Some(s) = self.pool.active.get_mut(&i) {
                    s.gpu.meter.get_mut().enable(i);
                }
            }
            if SetTimer(h, 1, 16, None) == 0 {
                self.pool.active.remove(&i);
                return Err("Could not start UI timer");
            }
            put(h, STATUS, "Connecting…");
        } else {
            put(h, STATUS, "Sign-in cancelled");
        }
        for ctl in (LOGIN..=168).chain([181, 182]).chain(quality::CONTROLS) {
            visible(h, ctl, false);
        }
        for ctl in LOGIN..=PIN {
            put(h, ctl, "");
            SendMessageW(GetDlgItem(h, ctl), EM_EMPTYUNDOBUFFER, 0, 0);
        }
        self.page = Page::View;
        self.show();
        SetFocus(GetDlgItem(h, CONNECT));
        Ok(())
    }
}
unsafe fn secret(ctl: HWND) -> Result<Zeroizing<String>, &'static str> {
    let mut buf = Zeroizing::new(vec![0u16; 513]);
    let n = GetWindowTextW(ctl, buf.as_mut_ptr(), 513);
    SetWindowTextW(ctl, wide("").as_ptr());
    SendMessageW(ctl, EM_EMPTYUNDOBUFFER, 0, 0);
    String::from_utf16(&buf[..n as usize])
        .map(Zeroizing::new)
        .map_err(|_| "Invalid password encoding")
}

impl App {
    pub unsafe fn unfocus(&mut self) {
        if let Some(i) = self.focused.take() {
            let pane = GetDlgItem(self.hwnd, CANVAS);
            if !pane.is_null() {
                if GetCapture() == pane {
                    ReleaseCapture();
                }
                InvalidateRect(pane, null(), 0);
            }

            if let Some(s) = self.pool.active.get_mut(&i) {
                s.release();
            }
        }
    }
    pub unsafe fn route(&mut self, msg: &MSG) -> bool {
        let pane = GetDlgItem(self.hwnd, CANVAS);
        if self.page != Page::View || msg.hwnd != pane {
            return false;
        }
        let Some(i) = self.selected else { return false };
        let Some(s) = self.pool.active.get_mut(&i) else {
            return false;
        };
        if !s.ready {
            return false;
        }
        let m = msg.message;
        if matches!(
            m,
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP | WM_RBUTTONUP
        ) {
            let mut rect = std::mem::zeroed::<RECT>();
            GetClientRect(pane, &mut rect);
            let x = msg.lParam as i16 as i32;
            let y = (msg.lParam >> 16) as i16 as i32;
            let margin = scale(self.hwnd, 2);
            let bounds = RECT {
                left: margin,
                right: rect.right - margin,
                top: scale(self.hwnd, 84),
                bottom: rect.bottom - scale(self.hwnd, if self.advanced { 55 } else { 9 }),
            };
            let view = if let Some((w, h, _)) = &s.frame {
                fit(bounds, *w, *h)
            } else {
                bounds
            };
            let outside = x < view.left || x >= view.right || y < view.top || y >= view.bottom;
            if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                if outside || s.terminal.is_none() && s.frame.is_none() {
                    return true;
                }
                SetFocus(pane);
                self.focused = Some(i);
                InvalidateRect(pane, null(), 0);
            }
            if self.focused != Some(i) {
                return false;
            }
            if let Some((w, h, _)) = &s.frame {
                if outside && GetCapture() != pane {
                    return true;
                }
                let (px, py) = remote_point(view, x, y, *w, *h);
                let buttons = (msg.wParam & 3) as u8;
                if buttons != 0 {
                    SetCapture(pane);
                } else if GetCapture() == pane {
                    ReleaseCapture();
                }
                if s.mouse != (px, py, buttons) {
                    s.mouse = (px, py, buttons);
                    s.send(Input::Pointer {
                        x: px,
                        y: py,
                        buttons,
                    });
                }
            }
            return true;
        }
        if self.focused != Some(i) || GetFocus() != pane {
            return false;
        }
        if !matches!(
            m,
            WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_CHAR
        ) {
            return false;
        }
        let key = msg.wParam as u16;
        if m == WM_SYSKEYDOWN && key == VK_F4 {
            return false;
        }
        if matches!(m, WM_KEYDOWN | WM_SYSKEYDOWN)
            && key == VK_HOME
            && GetKeyState(VK_CONTROL as i32) < 0
            && GetKeyState(VK_MENU as i32) < 0
        {
            self.unfocus();
            SetFocus(GetDlgItem(self.hwnd, CONNECT));
            InvalidateRect(pane, null(), 0);
            return true;
        }
        if s.terminal.is_some() {
            if m == WM_CHAR {
                if let Some(ch) = char::from_u32(msg.wParam as u32) {
                    let mut buf = [0; 4];
                    s.send(Input::Text(ch.encode_utf8(&mut buf).as_bytes().to_vec()));
                }
            } else if m == WM_KEYDOWN {
                let seq = match key {
                    VK_UP => "\x1b[A",
                    VK_DOWN => "\x1b[B",
                    VK_LEFT => "\x1b[D",
                    VK_RIGHT => "\x1b[C",
                    VK_HOME => "\x1b[H",
                    VK_END => "\x1b[F",
                    VK_DELETE => "\x1b[3~",
                    VK_BACK => "\x7f",
                    _ => "",
                };
                if seq.is_empty() {
                    TranslateMessage(msg);
                } else {
                    s.send(Input::Text(seq.as_bytes().to_vec()));
                }
            }
        } else if m != WM_CHAR {
            let scan = ((msg.lParam >> 16) & 511) as u16;
            let down = matches!(m, WM_KEYDOWN | WM_SYSKEYDOWN);
            if down {
                s.keys.insert(scan);
            } else {
                s.keys.remove(&scan);
            }
            if scan != 0 {
                s.send(Input::Key { scan, down });
            }
        }
        true
    }
}

/// Keep the desktop and the hit-test transform on the same physical pixels.
pub fn fit(bounds: RECT, w: u16, h: u16) -> RECT {
    let width = (bounds.right - bounds.left).max(1);
    let height = (bounds.bottom - bounds.top).max(1);
    let (w, h) = (i32::from(w).max(1), i32::from(h).max(1));
    let (dw, dh) = if width * h <= height * w {
        (width, (width * h / w).max(1))
    } else {
        ((height * w / h).max(1), height)
    };
    let left = bounds.left + (width - dw) / 2;
    let top = bounds.top + (height - dh) / 2;
    RECT {
        left,
        top,
        right: left + dw,
        bottom: top + dh,
    }
}
fn remote_point(r: RECT, x: i32, y: i32, w: u16, h: u16) -> (u16, u16) {
    let axis = |v: i32, start: i32, end: i32, n: u16| {
        let d = (end - start - 1).max(1);
        (((v - start).clamp(0, d) * i32::from(n.saturating_sub(1)) + d / 2) / d) as u16
    };
    (axis(x, r.left, r.right, w), axis(y, r.top, r.bottom, h))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letterbox_pointer_matches_desktop() {
        let r = fit(
            RECT {
                left: 10,
                top: 20,
                right: 970,
                bottom: 1020,
            },
            1920,
            1080,
        );
        assert_eq!((r.left, r.top, r.right, r.bottom), (10, 250, 970, 790));
        assert_eq!(remote_point(r, 10, 250, 1920, 1080), (0, 0));
        assert_eq!(remote_point(r, 969, 789, 1920, 1080), (1919, 1079));
        assert_eq!(remote_point(r, -10, 1000, 1920, 1080), (0, 1079));
        let r = fit(
            RECT {
                left: 0,
                top: 0,
                right: 900,
                bottom: 200,
            },
            200,
            200,
        );
        assert_eq!((r.left, r.right), (350, 550));
    }
    #[test]
    fn cancellation_precedes_queued_input() {
        let (tx, rx) = mpsc::sync_channel(1);
        let inbox = Inbox::from(rx);
        tx.send(Input::Text(vec![65])).unwrap();
        assert!(tx.try_send(Input::Stop).is_err());
        inbox.cancelled.store(true, Ordering::Release);
        assert!(matches!(inbox.try_recv(), Err(TryRecvError::Disconnected)));
    }
    fn fixture() -> (Session, SyncSender<Output>) {
        let (tx, _) = mpsc::sync_channel(1);
        let (out, rx) = mpsc::sync_channel(1);
        let s = Session {
            cancelled: Arc::default(),
            tx,
            rx,
            ready: false,
            terminal: None,
            frame: None,
            texture: None,
            gpu: Default::default(),
            sample: Default::default(),
            keys: BTreeSet::new(),
            mouse: (0, 0, 0),
            broken: false,
            review: None,
        };
        (s, out)
    }
    #[test]
    fn resize_invalidates_pixels_without_ending_session() {
        let (mut s, out) = fixture();
        s.ready = true;
        let (send, events) = mpsc::sync_channel(1);
        s.tx = send;
        s.mouse = (3, 2, 1);
        s.frame = Some((4, 4, vec![255; 64]));
        out.send(Output::Resizing).unwrap();
        assert!(s.poll().unwrap());
        assert!(s.ready && s.frame.is_none());
        assert_eq!(s.mouse.2, 0);
        assert!(matches!(
            events.try_recv(),
            Ok(Input::Pointer {
                x: 3,
                y: 2,
                buttons: 0
            })
        ));
        out.send(Output::Screen {
            width: 6,
            height: 4,
            bgra: vec![18; 96],
            texture: None,
            region: frame::Region::full(6, 4),
            sample: Default::default(),
        })
        .unwrap();
        assert!(s.poll().unwrap());
        assert_eq!(s.frame.as_ref().unwrap().0, 6);
    }
    #[test]
    #[ignore = "requires D3D11 hardware"]
    fn hardware_direct_to_cpu() {
        let texture = unsafe { gpu::texture(&gpu::device(), [10, 20, 30, 255]) };
        let (mut session, out) = fixture();
        let full = frame::Region::full(128, 128);
        let send = |texture, region, bgra| {
            out.send(Output::Screen {
                width: 128,
                height: 128,
                texture,
                region,
                bgra,
                sample: Default::default(),
            })
            .unwrap()
        };
        send(Some(texture.clone()), full, vec![]);
        assert!(session.poll().unwrap());
        assert_eq!(unsafe { crate::paint::live_test_pixel(&session) }, 0x1e140a);
        // Simulate an unreadable frame by asking for a larger source box.
        session.frame = Some((129, 128, Vec::new()));
        assert_eq!(unsafe { crate::paint::live_test_pixel(&session) }, 0);
        assert!(!session.poll().unwrap());
        send(Some(texture.clone()), full, vec![]);
        assert!(session.poll().unwrap());
        assert_eq!(unsafe { crate::paint::live_test_pixel(&session) }, 0x1e140a);
        send(None, full, vec![1; 12]);
        assert!(session.poll().is_err());
        send(None, frame::Region::full(2, 2), vec![2; 16]);
        assert!(session.poll().is_err());
        assert!(session.texture.is_some());
        send(None, full, vec![77; 128 * 128 * 4]);
        assert!(session.poll().unwrap());
        assert!(session.texture.is_none());
        assert_eq!(unsafe { crate::paint::live_test_pixel(&session) }, 0x4d4d4d);
        send(None, frame::Region::full(1, 1), vec![42; 4]);
        assert!(session.poll().unwrap());
        assert_eq!(
            &session.frame.as_ref().unwrap().2[..8],
            &[42, 42, 42, 42, 77, 77, 77, 77]
        );
    }
    #[test]
    fn malformed_frame_stops_before_paint() {
        let (mut s, out) = fixture();
        out.send(Output::Screen {
            width: 4,
            height: 4,
            bgra: vec![0; 12],
            texture: None,
            region: frame::Region::full(4, 4),
            sample: Default::default(),
        })
        .unwrap();
        assert!(s.poll().is_err());
        assert!(s.frame.is_none());
    }
}
