use std::sync::mpsc::{Receiver, TryRecvError};
use zeroize::Zeroizing;
pub struct Request {
    #[cfg(windows)]
    pub quality: crate::quality::Options,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: Zeroizing<String>,
    pub pin: String,
}
pub enum Input {
    Text(Vec<u8>),
    Key { scan: u16, down: bool },
    Pointer { x: u16, y: u16, buttons: u8 },
    Stop,
}
#[cfg(windows)]
#[derive(Debug)]
pub struct Review {
    pub text: String,
    pub decision: Option<std::sync::mpsc::SyncSender<bool>>,
}
pub enum Output {
    #[cfg(windows)]
    Review(Review),
    Connected,
    #[cfg(windows)]
    Resizing,
    Screen {
        width: u16,
        height: u16,
        bgra: Vec<u8>,
        #[cfg(windows)]
        texture: Option<crate::avc::Texture>,
        #[cfg(windows)]
        region: crate::frame::Region,
        #[cfg(windows)]
        sample: crate::quality::Sample,
    },
    Terminal(Vec<u8>),
    End(&'static str),
}
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
// Cancellation cannot wait behind a full mouse or keyboard queue.
pub struct Inbox {
    pub(crate) rx: Receiver<Input>,
    pub(crate) cancelled: Arc<AtomicBool>,
}
impl Inbox {
    pub fn new(rx: Receiver<Input>, cancelled: Arc<AtomicBool>) -> Self {
        Self { rx, cancelled }
    }
    pub fn try_recv(&self) -> Result<Input, TryRecvError> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(TryRecvError::Disconnected);
        }
        self.rx.try_recv()
    }
}
#[cfg(test)]
impl From<Receiver<Input>> for Inbox {
    fn from(rx: Receiver<Input>) -> Self {
        Self {
            rx,
            cancelled: Arc::default(),
        }
    }
}
