//! One pinned password-only SSH session per GUI worker. The caller emits End.
use super::sessions::{Inbox, Input, Output, Request};
use russh::{
    client,
    keys::{HashAlg, PublicKeyOrCertificate},
    Channel, ChannelMsg,
};
use std::{
    sync::mpsc::{SyncSender, TryRecvError, TrySendError},
    time::Duration,
};
use tokio::{
    sync::mpsc,
    time::{sleep, timeout},
};

type Status = Result<(), &'static str>;
const POLL: Duration = Duration::from_millis(5);
struct Pinned(String);

fn valid_pin(pin: &str) -> bool {
    pin.strip_prefix("SHA256:").is_some_and(|s| {
        s.len() == 43
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
            && b"AEIMQUYcgkosw048".contains(&s.as_bytes()[42])
    })
}

// russh 0.66 accepts several unsolicited channel types by default.
// Unknown types are already rejected by Handler.
macro_rules! deny {
 ($name:ident $(,$arg:ident:$ty:ty)*)=>{
 async fn $name(&mut self,_channel:Channel<client::Msg>,$($arg:$ty,)*reply:client::ChannelOpenHandle,_session:&mut client::Session)->Result<(),Self::Error>{
 reply.reject(russh::ChannelOpenFailure::AdministrativelyProhibited).await;
 Ok(())
 }
 };
}
impl client::Handler for Pinned {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        Ok(key.public_key().fingerprint(HashAlg::Sha256).to_string() == self.0)
    }
    deny!(server_channel_open_forwarded_tcpip,_host:&str,_port:u32,_origin:&str,_source:u32);
    deny!(server_channel_open_direct_tcpip,_host:&str,_port:u32,_origin:&str,_source:u32);
    deny!(server_channel_open_forwarded_streamlocal,_path:&str);
    deny!(server_channel_open_direct_streamlocal,_path:&str);
    deny!(server_channel_open_x11,_origin:&str,_port:u32);
    deny!(server_channel_open_agent_forward);
    deny!(server_channel_open_session);
}

// A server can send a banner, a prompt or flow-control information before
// the shell reply. Keep terminal bytes in wire order until Connected.
fn setup_message(
    msg: ChannelMsg,
    pending: &mut Vec<u8>,
    error: &'static str,
) -> Result<bool, &'static str> {
    match msg {
        ChannelMsg::Success => Ok(true),
        ChannelMsg::WindowAdjusted { .. } | ChannelMsg::XonXoff { .. } => Ok(false),
        ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. } => {
            if pending.len().saturating_add(data.len()) > 65536 {
                return Err("SSH startup output too large");
            }
            pending.extend_from_slice(&data);
            Ok(false)
        }
        _ => Err(error),
    }
}

async fn acknowledge(
    channel: &mut Channel<client::Msg>,
    pending: &mut Vec<u8>,
    error: &'static str,
) -> Status {
    while let Some(msg) = channel.wait().await {
        if setup_message(msg, pending, error)? {
            return Ok(());
        }
    }
    Err(error)
}

async fn connect(
    req: Request,
    pending: &mut Vec<u8>,
) -> Result<(client::Handle<Pinned>, Channel<client::Msg>), &'static str> {
    let mut handle = client::connect(
        Default::default(),
        (req.host.as_str(), req.port),
        Pinned(req.pin),
    )
    .await
    .map_err(|e| match e {
        russh::Error::UnknownKey => "SSH host key mismatch",
        _ => "SSH handshake failed",
    })?;
    let auth = handle
        .authenticate_password(req.user, req.password.as_str())
        .await
        .map_err(|_| "SSH authentication failed")?;
    drop(req.password);
    if !auth.success() {
        return Err("SSH password rejected");
    }
    let mut channel = handle
        .channel_open_session()
        .await
        .map_err(|_| "SSH session refused")?;
    channel
        .request_pty(true, "xterm", 80, 24, 0, 0, &[])
        .await
        .map_err(|_| "SSH PTY request failed")?;
    acknowledge(&mut channel, pending, "SSH PTY refused").await?;
    channel
        .request_shell(true)
        .await
        .map_err(|_| "SSH shell request failed")?;
    acknowledge(&mut channel, pending, "SSH shell refused").await?;
    Ok((handle, channel))
}

// Keep polling Stop even when the UI queue or the remote SSH window is full.
async fn emit(tx: &SyncSender<Output>, mut msg: Output) -> Status {
    loop {
        match tx.try_send(msg) {
            Ok(()) => return Ok(()),
            Err(TrySendError::Disconnected(_)) => return Err("SSH output closed"),
            Err(TrySendError::Full(pending)) => {
                msg = pending;
                sleep(POLL).await;
            }
        }
    }
}

async fn session(
    req: Request,
    mut text: mpsc::Receiver<Vec<u8>>,
    tx: SyncSender<Output>,
) -> Status {
    let mut pending = Vec::new();
    let (_handle, channel) = timeout(Duration::from_secs(20), connect(req, &mut pending))
        .await
        .map_err(|_| "SSH setup timed out")??;
    emit(&tx, Output::Connected).await?;
    if !pending.is_empty() {
        emit(&tx, Output::Terminal(pending)).await?;
    }
    let (mut reader, writer) = channel.split();
    let receive = async {
        loop {
            match reader.wait().await {
                Some(ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }) => {
                    emit(&tx, Output::Terminal(data.to_vec())).await?;
                }
                None | Some(ChannelMsg::Close | ChannelMsg::Eof) => return Ok(()),
                _ => {}
            }
        }
    };
    let send = async {
        while let Some(bytes) = text.recv().await {
            timeout(Duration::from_secs(15), writer.data_bytes(bytes))
                .await
                .map_err(|_| "SSH write timed out")?
                .map_err(|_| "SSH write failed")?;
        }
        Ok(())
    };
    tokio::select! {result=receive=>result,result=send=>result}
}

async fn inputs(rx: Inbox, text: mpsc::Sender<Vec<u8>>) -> Status {
    loop {
        for _ in 0..64 {
            match rx.try_recv() {
                Ok(Input::Stop) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => break,
                Ok(Input::Text(data)) if !data.is_empty() => {
                    if data.len() > 65536 {
                        return Err("SSH input too large");
                    }
                    text.try_send(data).map_err(|_| "SSH input queue full")?;
                }
                Ok(_) => {}
            }
        }
        sleep(POLL).await;
    }
}

pub fn run(req: Request, rx: Inbox, tx: SyncSender<Output>) -> Result<(), &'static str> {
    if !valid_pin(&req.pin) {
        return Err("Expected an unpadded SHA256 SSH host key fingerprint");
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "SSH runtime unavailable")?;
    let result = runtime.block_on(async {
        let (send, recv) = mpsc::channel(256);
        tokio::select! {
        biased;
        r=inputs(rx,send)=>r,
        r=session(req,recv,tx)=>r,
        }
    });
    // Cancel the transport and bound shutdown even during DNS resolution.
    runtime.shutdown_timeout(Duration::from_millis(250));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh::{
        keys::{ssh_key::private::Ed25519Keypair, PrivateKey},
        server, ChannelId, Pty,
    };
    use std::{
        net::{Ipv4Addr, TcpListener},
        sync::{
            atomic::{AtomicUsize, Ordering},
            mpsc, Arc,
        },
        thread,
    };
    #[cfg(windows)]
    use windows_sys::Win32::Security::Cryptography::{
        BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
    };

    fn ephemeral() -> PrivateKey {
        let mut seed = zeroize::Zeroizing::new([0u8; 32]);
        #[cfg(unix)]
        std::io::Read::read_exact(
            &mut std::fs::File::open("/dev/urandom").unwrap(),
            seed.as_mut(),
        )
        .unwrap();
        #[cfg(windows)]
        // The system RNG writes exactly the length of this live test-only buffer.
        assert_eq!(
            unsafe {
                BCryptGenRandom(
                    std::ptr::null_mut(),
                    seed.as_mut_ptr(),
                    32,
                    BCRYPT_USE_SYSTEM_PREFERRED_RNG,
                )
            },
            0
        );
        Ed25519Keypair::from_seed(&seed).into()
    }

    #[test]
    fn strict_pin_format() {
        let pin = ephemeral()
            .public_key()
            .fingerprint(HashAlg::Sha256)
            .to_string();
        assert!(valid_pin(&pin));
        for bad in [
            "".to_owned(),
            pin.to_ascii_lowercase(),
            format!("{pin}="),
            format!(" {pin}"),
            format!("{}B", &pin[..49]),
        ] {
            assert!(!valid_pin(&bad));
        }
    }

    #[test]
    fn startup_output_waits_for_positive_reply() {
        let mut pending = Vec::new();
        for msg in [
            ChannelMsg::XonXoff {
                client_can_do: true,
            },
            ChannelMsg::Data {
                data: b"banner".to_vec().into(),
            },
            ChannelMsg::ExtendedData {
                data: b" prompt".to_vec().into(),
                ext: 1,
            },
        ] {
            assert_eq!(setup_message(msg, &mut pending, "refused"), Ok(false));
        }
        assert_eq!(
            setup_message(ChannelMsg::Success, &mut pending, "refused"),
            Ok(true)
        );
        assert_eq!(pending, b"banner prompt");
        assert_eq!(
            setup_message(ChannelMsg::Failure, &mut pending, "refused"),
            Err("refused")
        );
        pending.resize(65536, 0);
        assert!(setup_message(
            ChannelMsg::Data {
                data: vec![1u8].into()
            },
            &mut pending,
            "refused"
        )
        .is_err());
        assert_eq!(pending.len(), 65536);
    }

    struct Echo {
        first_echo: Option<Arc<tokio::sync::Barrier>>,
        gui: bool,
        attempts: Arc<AtomicUsize>,
        pty: bool,
        ready: bool,
    }
    impl server::Handler for Echo {
        type Error = russh::Error;
        async fn auth_password(
            &mut self,
            user: &str,
            password: &str,
        ) -> Result<server::Auth, Self::Error> {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            Ok(if user == "fixture" && password == "synthetic" {
                server::Auth::Accept
            } else {
                server::Auth::reject()
            })
        }
        async fn channel_open_session(
            &mut self,
            _: Channel<server::Msg>,
            reply: server::ChannelOpenHandle,
            _: &mut server::Session,
        ) -> Result<(), Self::Error> {
            reply.accept().await;
            Ok(())
        }
        async fn pty_request(
            &mut self,
            id: ChannelId,
            term: &str,
            w: u32,
            h: u32,
            _: u32,
            _: u32,
            _: &[(Pty, u32)],
            s: &mut server::Session,
        ) -> Result<(), Self::Error> {
            self.pty = (term, w, h) == ("xterm", 80, 24);
            if self.pty {
                s.channel_success(id)
            } else {
                s.channel_failure(id)
            }
        }
        async fn shell_request(
            &mut self,
            id: ChannelId,
            s: &mut server::Session,
        ) -> Result<(), Self::Error> {
            // Acknowledge protocol only. Never start a shell or execute input.
            self.ready = self.pty;
            if self.ready {
                if !self.gui {
                    s.data(id, b"early prompt> ".to_vec())?;
                }
                s.channel_success(id)?;
                if self.gui {
                    s.data(id,b"Remote Manager   /   Loopback SSH\r\n\r\nConnected to the echo fixture.\r\nNo shell is running.\r\n\r\nfixture $ ".to_vec())?;
                }
                Ok(())
            } else {
                s.channel_failure(id)
            }
        }
        async fn data(
            &mut self,
            id: ChannelId,
            bytes: &[u8],
            s: &mut server::Session,
        ) -> Result<(), Self::Error> {
            if self.ready {
                // Neither fixture can echo until both have received input.
                if let Some(gate) = self.first_echo.take() {
                    timeout(Duration::from_secs(8), gate.wait())
                        .await
                        .expect("missing concurrent SSH input");
                }
                if bytes == b"Z" {
                    println!("WRT_INPUT_OK");
                }
                s.data(id, bytes.to_vec())?
            }
            Ok(())
        }
    }

    fn loopback(wrong: bool) {
        exercise(wrong, false);
    }
    #[test]
    #[ignore = "Launched by the Windows session GUI test with an isolated catalogue"]
    fn gui_echo() {
        exercise(false, true);
    }
    fn fixture(
        wrong: bool,
        gui: bool,
        first_echo: Option<Arc<tokio::sync::Barrier>>,
    ) -> (Request, thread::JoinHandle<()>, Arc<AtomicUsize>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let key = ephemeral();
        let pin = if wrong {
            ephemeral().public_key().fingerprint(HashAlg::Sha256)
        } else {
            key.public_key().fingerprint(HashAlg::Sha256)
        };
        let attempts = Arc::new(AtomicUsize::new(0));
        let handler = Echo {
            first_echo,
            gui,
            attempts: attempts.clone(),
            pty: false,
            ready: false,
        };
        let server_thread = thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            rt.block_on(async move {
                timeout(Duration::from_secs(40), async move {
                    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                    let (socket, peer) = listener.accept().await.unwrap();
                    assert!(peer.ip().is_loopback());
                    drop(listener);
                    let config = server::Config {
                        keys: vec![key],
                        ..Default::default()
                    };
                    // The worker drops its transport on Stop or failed key verification.
                    if let Ok(running) = server::run_stream(Arc::new(config), socket, handler).await
                    {
                        let _ = running.await;
                    }
                })
                .await
                .expect("loopback server stalled")
            });
        });
        let req = Request {
            #[cfg(windows)]
            quality: Default::default(),
            host: Ipv4Addr::LOCALHOST.to_string(),
            port,
            user: "fixture".into(),
            password: zeroize::Zeroizing::new("synthetic".to_owned()),
            pin: pin.to_string(),
        };
        (req, server_thread, attempts)
    }

    fn exercise(wrong: bool, gui: bool) {
        let (req, server_thread, attempts) = fixture(wrong, gui, None);
        if gui {
            println!("WRT_FIXTURE {} {}", req.port, req.pin);
            std::io::Write::flush(&mut std::io::stdout()).unwrap();
            server_thread.join().unwrap();
            assert_eq!(attempts.load(Ordering::SeqCst), 1);
            return;
        }
        let (input, rx) = mpsc::channel();
        let (tx, out) = mpsc::sync_channel(8);
        let worker = thread::spawn(move || run(req, rx.into(), tx));
        if wrong {
            assert_eq!(worker.join().unwrap(), Err("SSH host key mismatch"));
            assert!(out.try_recv().is_err());
        } else {
            let wait = Duration::from_secs(10);
            assert!(matches!(out.recv_timeout(wait), Ok(Output::Connected)));
            assert!(
                matches!(out.recv_timeout(wait), Ok(Output::Terminal(bytes)) if bytes == b"early prompt> ")
            );
            let payload = b"echo-only\r\n";
            input.send(Input::Text(payload.to_vec())).unwrap();
            let mut received = Vec::new();
            while received.len() < payload.len() {
                let Ok(Output::Terminal(bytes)) = out.recv_timeout(wait) else {
                    panic!("missing echo")
                };
                assert!(!bytes.is_empty());
                received.extend(bytes);
            }
            assert_eq!(received, payload);
            input.send(Input::Stop).unwrap();
            worker.join().unwrap().unwrap();
        }
        server_thread.join().unwrap();
        assert_eq!(attempts.load(Ordering::SeqCst), usize::from(!wrong));
    }
    #[test]
    fn loopback_pty_round_trip() {
        loopback(false)
    }
    #[test]
    fn loopback_wrong_pin_before_auth() {
        loopback(true)
    }

    struct Peer {
        input: mpsc::Sender<Input>,
        output: mpsc::Receiver<Output>,
        worker: thread::JoinHandle<Status>,
        server: thread::JoinHandle<()>,
        attempts: Arc<AtomicUsize>,
    }

    impl Peer {
        fn start(gate: Arc<tokio::sync::Barrier>) -> Self {
            let (req, server, attempts) = fixture(false, false, Some(gate));
            let (input, rx) = mpsc::channel();
            let (tx, output) = mpsc::sync_channel(8);
            let worker = thread::spawn(move || run(req, rx.into(), tx));
            Self {
                input,
                output,
                worker,
                server,
                attempts,
            }
        }

        fn ready(&self) {
            assert!(matches!(
                self.output.recv_timeout(Duration::from_secs(10)),
                Ok(Output::Connected)
            ));
            self.expect_bytes(b"early prompt> ");
        }

        fn expect_bytes(&self, mut expected: &[u8]) {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            while !expected.is_empty() {
                let Ok(Output::Terminal(bytes)) = self
                    .output
                    .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                else {
                    panic!("missing SSH terminal bytes");
                };
                assert!(!bytes.is_empty());
                expected = expected
                    .strip_prefix(bytes.as_slice())
                    .expect("unexpected or cross-session output");
            }
        }

        fn close(self) {
            self.input.send(Input::Stop).unwrap();
            assert!(matches!(
                self.output.recv_timeout(Duration::from_secs(10)),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ));
            self.worker.join().unwrap().unwrap();
            self.server.join().unwrap();
            assert_eq!(self.attempts.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn loopback_concurrent_pair_survives_peer_close() {
        let gate = Arc::new(tokio::sync::Barrier::new(2));
        let a = Peer::start(gate.clone());
        let b = Peer::start(gate);
        a.ready();
        b.ready();
        a.input.send(Input::Text(b"alpha-only".to_vec())).unwrap();
        b.input.send(Input::Text(b"bravo-only".to_vec())).unwrap();
        a.expect_bytes(b"alpha-only");
        b.expect_bytes(b"bravo-only");
        a.close();
        b.input
            .send(Input::Text(b"bravo-still-live".to_vec()))
            .unwrap();
        b.expect_bytes(b"bravo-still-live");
        b.close();
    }
}
