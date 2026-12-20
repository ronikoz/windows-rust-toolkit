use super::sessions::{Inbox, Input, Output, Request};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use ironrdp_blocking as driver;
use ironrdp_connector::{self as c, ClientConnectorState, Credentials};
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_pdu::input::{
    fast_path::{FastPathInputEvent as Event, KeyboardFlags as K},
    mouse::PointerFlags as F,
    MousePdu,
};
use ironrdp_pdu::{
    gcc, nego::SecurityProtocol as Protocol, rdp::capability_sets::MajorPlatformType,
};
use ironrdp_session::{image::DecodedImage, ActiveStageBuilder, ActiveStageOutput as StageOutput};
use rustls_platform_verifier::ConfigVerifierExt;
use std::{
    io::{self, Read},
    sync::{
        mpsc::{SyncSender, TryRecvError, TrySendError},
        Mutex,
    },
};
use std::{
    io::{ErrorKind, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};
type Session<T> = Result<T, &'static str>;

type Stream = rustls::StreamOwned<rustls::ClientConnection, Transport>;

// The blocking helper declines every multitransport request. For the optional
// hybrid path keep the same NLA exchange and stop before MCS activation.
#[cfg(windows)]
fn authenticate(
    _: driver::Upgraded,
    connector: &mut c::ClientConnector,
    framed: &mut driver::Framed<Stream>,
    host: &str,
    key: Vec<u8>,
) -> Session<()> {
    use c::credssp::{CredsspAuth, CredsspSequence};
    use sspi::generator::GeneratorState;
    let (mut seq, mut request) =
        CredsspSequence::init_for_connector(connector, host.into(), key, CredsspAuth::Ntlm)
            .map_err(|_| "CredSSP initialization")?;
    let mut buf = ironrdp_core::WriteBuf::new();
    for _ in 0..16 {
        let state = {
            let mut step = seq.process_ts_request(request);
            match step.start() {
                GeneratorState::Completed(result) => {
                    result.map_err(|_| "CredSSP authentication")?
                }
                GeneratorState::Suspended(_) => {
                    return Err("Auxiliary authentication network disabled")
                }
            }
        };
        buf.clear();
        let written = seq
            .handle_process_result(state, &mut buf)
            .map_err(|_| "CredSSP response")?;
        if let Some(n) = written.size() {
            framed.write_all(&buf[..n]).map_err(|_| "CredSSP write")?;
        }
        if let Some(hint) = seq.next_pdu_hint() {
            let pdu = framed.read_by_hint(hint).map_err(|_| "CredSSP read")?;
            if let Some(next) = seq
                .decode_server_message(&pdu)
                .map_err(|_| "CredSSP server reply")?
            {
                request = next;
                continue;
            }
        }
        return connector
            .complete_credssp(seq)
            .map_err(|_| "CredSSP completion");
    }
    Err("CredSSP exchange limit")
}

#[cfg(windows)]
fn activate(
    mut connector: c::ClientConnector,
    framed: &mut driver::Framed<Stream>,
    hybrid: &mut crate::hybrid::Hybrid,
) -> Session<c::ConnectionResult> {
    let mut buf = ironrdp_core::WriteBuf::new();
    for _ in 0..512 {
        if connector.should_perform_multitransport() {
            buf.clear();
            if let Some(len) = hybrid.preactivate(&mut connector, &mut buf)?.size() {
                framed
                    .write_all(&buf[..len])
                    .map_err(|_| "RDP transport response")?;
                framed
                    .get_inner_mut()
                    .0
                    .flush()
                    .map_err(|_| "RDP transport flush")?;
            }
        } else {
            driver::single_sequence_step(framed, &mut connector, &mut buf)
                .map_err(|_| "RDP activation")?;
        }
        if let Some(outcome) = connector.state.take_outcome() {
            return outcome
                .into_connected()
                .map_err(|_| "RDP redirection unavailable");
        }
    }
    Err("RDP activation exchange limit")
}

struct NoAuxiliaryNetwork;
impl sspi::network_client::NetworkClient for NoAuxiliaryNetwork {
    fn send(&self, _: &sspi::NetworkRequest) -> sspi::Result<Vec<u8>> {
        Err(sspi::Error::new(
            sspi::ErrorKind::UnsupportedFunction,
            "Auxiliary authentication network disabled",
        ))
    }
}

// This pinned connector still requires the legacy flag in struct literals.
#[allow(deprecated)]
fn config(user: &str) -> c::Config {
    c::Config {
        credentials: Credentials::UsernamePassword {
            username: user.rsplit_once('\\').map_or(user, |(_, name)| name).into(),
            password: String::new(),
        },
        domain: user.rsplit_once('\\').map(|(domain, _)| domain.into()),
        enable_tls: false,
        enable_credssp: true,
        enable_standard_rdp_security: false,
        keyboard_type: gcc::KeyboardType::IBM_ENHANCED,
        keyboard_subtype: 0,
        keyboard_layout: 0,
        keyboard_functional_keys_count: 12,
        connection_type: gcc::ConnectionType::Lan,
        ime_file_name: String::new(),
        dig_product_id: String::new(),
        desktop_size: c::DesktopSize {
            width: 1920,
            height: 1080,
        },
        monitor_layout: None,
        bitmap: None,
        client_build: 0,
        client_name: "RemoteManager".into(),
        client_dir: String::new(),
        platform: if cfg!(target_os = "macos") {
            MajorPlatformType::MACINTOSH
        } else {
            MajorPlatformType::WINDOWS
        },
        enable_server_pointer: false,
        request_data: None,
        autologon: false,
        enable_audio_playback: false,
        enable_audio_capture: false,
        redirect_multiple_audio_devices: false,
        audio_playback_mode: Some(c::AudioPlaybackMode::Disabled),
        compression_type: None,
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: false,
        rdp_version: gcc::RdpVersion::V5_PLUS,
        performance_flags: Default::default(),
        desktop_scale_factor: 0,
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: None,
        monitor_extended_layout: None,
        relative_mouse_input: false,
        hardware_id: None,
        license_cache: None,
        timezone_info: Default::default(),
        dynamic_time_zone: None,
        alternate_shell: String::new(),
        work_dir: String::new(),
        remote_application_mode: false,
        rail_support_level: ironrdp_pdu::rdp::capability_sets::RailSupportLevel::empty(),
    }
}

fn binding(leaf: &[u8], pin: &[u8]) -> Session<Vec<u8>> {
    if !pin.is_empty() && leaf != pin {
        return Err("leaf pin mismatch");
    }
    let (rest, cert) = x509_parser::parse_x509_certificate(leaf).map_err(|_| "certificate DER")?;
    let key = &cert.public_key().subject_public_key;
    if !rest.is_empty() || key.unused_bits != 0 || key.data.is_empty() {
        return Err("certificate key");
    }
    Ok(key.data.to_vec())
}

fn tls_failure(error: &io::Error) -> &'static str {
    use rustls::{CertificateError as Cert, Error as Tls};
    match error
        .get_ref()
        .and_then(|source| source.downcast_ref::<Tls>())
    {
        Some(Tls::InvalidCertificate(cert)) => match cert {
            Cert::UnknownIssuer => "TLS: untrusted certificate issuer",
            Cert::NotValidForName | Cert::NotValidForNameContext { .. } => {
                "TLS: certificate name mismatch"
            }
            Cert::Expired | Cert::ExpiredContext { .. } => "TLS: certificate expired",
            Cert::NotValidYet | Cert::NotValidYetContext { .. } => "TLS: certificate not yet valid",
            Cert::Revoked => "TLS: certificate revoked",
            _ => "TLS: certificate rejected",
        },
        Some(Tls::AlertReceived(_)) => "TLS: server rejected handshake",
        _ if error.kind() == ErrorKind::TimedOut => "TLS: handshake timed out",
        _ => "TLS: handshake failed",
    }
}

#[cfg(windows)]
#[path = "certificate.rs"]
mod certificate;

fn tls(
    mut tcp: Transport,
    host: &str,
    pin: &[u8],
    _tx: &SyncSender<Output>,
) -> Session<(Stream, Vec<u8>)> {
    let cfg = rustls::ClientConfig::with_platform_verifier().map_err(|_| "Platform verifier")?;
    #[cfg(windows)]
    let cfg = certificate::configure(
        cfg,
        _tx.clone(),
        host,
        tcp.tcp.peer_addr().map_err(|_| "RDP peer")?.port(),
    )?;
    let mut conn = rustls::ClientConnection::new(
        cfg.into(),
        host.to_owned().try_into().map_err(|_| "DNS name")?,
    )
    .map_err(|_| "TLS init")?;
    while conn.is_handshaking() {
        conn.complete_io(&mut tcp)
            .map_err(|err| tls_failure(&err))?;
    }
    let leaf = conn
        .peer_certificates()
        .and_then(|v| v.first())
        .ok_or("missing leaf")?;
    let key = binding(leaf.as_ref(), pin)?;
    Ok((Stream::new(conn, tcp), key))
}

fn negotiate(
    framed: &mut driver::Framed<Transport>,
    connector: &mut c::ClientConnector,
) -> Session<driver::ShouldUpgrade> {
    let upgrade = driver::connect_begin(framed, connector).map_err(|_| "X.224 negotiation")?;
    if !matches!(connector.state,ClientConnectorState::EnhancedSecurityUpgrade{selected_protocol,..} if allowed(selected_protocol))
    {
        return Err("NLA required");
    }
    Ok(upgrade)
}

fn allowed(p: Protocol) -> bool {
    p == Protocol::HYBRID || p == Protocol::HYBRID_EX
}

// The blocking connector requires Sync. Only the session thread owns this receiver.
struct Transport {
    tcp: TcpStream,
    rx: Mutex<Inbox>,
    deadline: Option<Instant>,
    // Separate from authentication: yielding a partial PDU is not a timeout.
    #[cfg(windows)]
    read_until: Option<Instant>,
}

// Never replay input typed before authentication into the remote desktop.
fn pending(rx: &Inbox) -> bool {
    for _ in 0..64 {
        match rx.try_recv() {
            Ok(Input::Stop) | Err(TryRecvError::Disconnected) => return false,
            Err(TryRecvError::Empty) => break,
            _ => {}
        }
    }
    true
}
impl Transport {
    fn check(&mut self) -> io::Result<()> {
        if let Some(deadline) = self.deadline {
            if Instant::now() >= deadline
                || !pending(self.rx.get_mut().map_err(|_| ErrorKind::BrokenPipe)?)
            {
                return Err(ErrorKind::ConnectionAborted.into());
            }
        }
        Ok(())
    }
}
const IO_TICK: Duration = Duration::from_millis(8);

#[cfg(windows)]
fn poll_millis(now: Instant, until: Instant) -> io::Result<i32> {
    let remaining = until.saturating_duration_since(now).min(IO_TICK);
    if remaining.is_zero() {
        return Err(ErrorKind::WouldBlock.into());
    }
    // WSAPoll accepts whole milliseconds. Rounding down would spin on the
    // final fraction of a millisecond before a pending frame.
    Ok(remaining.as_nanos().div_ceil(1_000_000) as i32)
}

// Poll the active socket so an idle frame does not require cancelling a
// blocking receive on every input tick. TLS negotiation keeps its own deadline.
#[cfg(windows)]
fn wait_readable(tcp: &TcpStream, millis: i32) -> io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{
        WSAGetLastError, WSAPoll, POLLRDNORM, WSAPOLLFD,
    };
    let mut fd = WSAPOLLFD {
        fd: tcp.as_raw_socket() as _,
        events: POLLRDNORM,
        revents: 0,
    };
    // One initialized descriptor, borrowed for this synchronous call only.
    match unsafe { WSAPoll(&mut fd, 1, millis) } {
        0 => Err(ErrorKind::WouldBlock.into()),
        -1 => Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() })),
        _ => Ok(()), // Let read distinguish bytes, orderly shutdown and socket errors.
    }
}
impl Read for Transport {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        loop {
            self.check()?;
            #[cfg(windows)]
            if self.deadline.is_none() && !b.is_empty() {
                let now = Instant::now();
                let millis = poll_millis(now, self.read_until.unwrap_or(now + IO_TICK))?;
                wait_readable(&self.tcp, millis)?;
            }
            match self.tcp.read(b) {
                Err(e)
                    if self.deadline.is_some()
                        && matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) =>
                {
                    continue
                }
                result => return result,
            }
        }
    }
}
impl Write for Transport {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.check()?;
        self.tcp.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.tcp.flush()
    }
}

fn decode_pin(value: &str) -> Session<Vec<u8>> {
    if value.is_empty() {
        return Ok(Vec::new());
    }
    if value.len() > 131072 {
        return Err("Invalid RDP certificate pin");
    }
    STANDARD
        .decode(value)
        .map_err(|_| "Expected base64 DER leaf certificate")
}

pub fn run(req: Request, rx: Inbox, tx: SyncSender<Output>) -> Result<(), &'static str> {
    if !pending(&rx) {
        return Ok(());
    }
    let Request {
        #[cfg(windows)]
        quality,
        host,
        port,
        user,
        password,
        pin,
    } = req;
    if port == 0
        || host.is_empty()
        || user.trim().is_empty()
        || user.contains('\0')
        || user.split('\\').any(str::is_empty)
        || user.matches('\\').count() > 1
        || password.is_empty()
        || password.contains('\0')
    {
        return Err("Invalid RDP endpoint or credentials");
    }
    let pin = decode_pin(&pin)?;
    let addresses = (host.as_str(), port)
        .to_socket_addrs()
        .map_err(|_| "RDP name resolution")?;
    let mut socket = None;
    for address in addresses.take(4) {
        if !pending(&rx) {
            return Ok(());
        }
        if let Ok(tcp) = TcpStream::connect_timeout(&address, Duration::from_secs(3)) {
            socket = Some(tcp);
            break;
        }
    }
    let tcp = socket.ok_or("RDP connection failed")?;
    tcp.set_nodelay(true)
        .and_then(|_| tcp.set_read_timeout(Some(Duration::from_millis(150))))
        .and_then(|_| tcp.set_write_timeout(Some(Duration::from_secs(5))))
        .map_err(|_| "RDP socket setup")?;
    let mut connector = c::ClientConnector::new(
        #[cfg(windows)]
        quality.configure(config(&user)),
        #[cfg(not(windows))]
        config(&user),
        tcp.local_addr().map_err(|_| "RDP local address")?,
    );
    #[cfg(windows)]
    quality.attach(&mut connector);
    #[cfg(windows)]
    let use_udp = quality.udp(
        connector.config.support_dyn_vc_gfx_protocol,
        connector
            .get_static_channel_processor::<ironrdp_dvc::DrdynvcClient>()
            .is_some(),
    );
    #[cfg(windows)]
    if use_udp {
        use gcc::MultiTransportFlags as Flags;
        connector.config.multitransport_flags =
            Some(Flags::TRANSPORT_TYPE_UDP_FECR | Flags::SOFT_SYNC_TCP_TO_UDP);
    }
    let mut framed = driver::Framed::new(Transport {
        tcp,
        rx: Mutex::new(rx),
        #[cfg(windows)]
        read_until: None,
        deadline: Some(Instant::now() + Duration::from_secs(40)),
    });
    let upgrade = negotiate(&mut framed, &mut connector)?;
    let (tcp, left) = framed.into_inner();
    if !left.is_empty() {
        return Err("Unexpected pre-TLS data");
    }
    let (mut stream, key) = tls(tcp, &host, &pin, &tx)?;
    let upgraded = driver::mark_as_upgraded(upgrade, &mut connector);
    if !connector.should_perform_credssp() {
        return Err("CredSSP required");
    }
    stream.sock.check().map_err(|_| "RDP cancelled")?;
    let Credentials::UsernamePassword {
        password: secret, ..
    } = &mut connector.config.credentials
    else {
        return Err("Unexpected credentials");
    };
    // The connector requires an owned String. Keep that copy inside authentication.
    secret.push_str(password.as_str());
    drop(password);
    let mut framed = driver::Framed::new(stream);
    #[cfg(windows)]
    let mut hybrid = None;
    #[cfg(windows)]
    let result = if use_udp {
        let stream = framed.get_inner_mut().0;
        let peer = stream
            .sock
            .tcp
            .peer_addr()
            .map_err(|_| "RDP peer unavailable")?;
        let leaf = stream
            .conn
            .peer_certificates()
            .and_then(|chain| chain.first())
            .ok_or("Missing RDP TLS peer")?;
        let mut side = crate::hybrid::Hybrid::new(peer, host.clone(), leaf.as_ref().to_vec());
        authenticate(upgraded, &mut connector, &mut framed, &host, key)?;
        let result = activate(connector, &mut framed, &mut side)?;
        hybrid = Some(side);
        Ok(result)
    } else {
        driver::connect_finalize(
            upgraded,
            connector,
            &mut framed,
            &mut NoAuxiliaryNetwork,
            host.as_str().into(),
            key,
            None,
        )
        .and_then(c::ConnectionOutcome::into_connected)
    };
    #[cfg(windows)]
    let r = result.map_err(|_| "CredSSP or RDP activation failed")?;
    #[cfg(not(windows))]
    let r = driver::connect_finalize(
        upgraded,
        connector,
        &mut framed,
        &mut NoAuxiliaryNetwork,
        host.as_str().into(),
        key,
        None,
    )
    .and_then(c::ConnectionOutcome::into_connected)
    .map_err(|_| "CredSSP or RDP activation failed")?;
    let socket = &mut framed.get_inner_mut().0.sock;
    socket.check().map_err(|_| "RDP cancelled")?;
    socket.deadline = None;
    socket
        .tcp
        .set_read_timeout(Some(Duration::from_millis(if cfg!(windows) {
            150
        } else {
            12
        })))
        .map_err(|_| "RDP frame timeout")?;
    render(
        framed,
        r,
        #[cfg(windows)]
        hybrid,
        #[cfg(windows)]
        quality,
        tx,
    )
}

fn events(input: Input, held: &mut u8, width: u16, height: u16) -> Session<Vec<Event>> {
    let mut out = Vec::new();
    match input {
        Input::Key { scan, down } => {
            let mut flags = if down { K::empty() } else { K::RELEASE };
            match scan >> 8 {
                0 => {}
                1 | 0xe0 => flags |= K::EXTENDED,
                0xe1 => flags |= K::EXTENDED1,
                _ => return Err("Unsupported scan code"),
            }
            out.push(Event::KeyboardEvent(flags, scan as u8));
        }
        Input::Pointer { x, y, buttons } => {
            let mouse = |flags| {
                Event::MouseEvent(MousePdu {
                    flags,
                    number_of_wheel_rotation_units: 0,
                    x_position: x.min(width - 1),
                    y_position: y.min(height - 1),
                })
            };
            out.push(mouse(F::MOVE));
            for (bit, flag) in [(1, F::LEFT_BUTTON), (2, F::RIGHT_BUTTON)] {
                if (*held ^ buttons) & bit != 0 {
                    out.push(mouse(if buttons & bit != 0 {
                        flag | F::DOWN
                    } else {
                        flag
                    }));
                }
            }
            *held = buttons & 3;
        }
        Input::Text(bytes) => {
            if bytes.len() > 4096 {
                return Err("RDP text too long");
            }
            for unit in std::str::from_utf8(&bytes)
                .map_err(|_| "Invalid UTF-8")?
                .encode_utf16()
            {
                out.push(Event::UnicodeKeyboardEvent(K::empty(), unit));
                out.push(Event::UnicodeKeyboardEvent(K::RELEASE, unit));
            }
        }
        Input::Stop => {}
    }
    Ok(out)
}

use c::{
    connection_activation::{ConnectionActivationFactory, ConnectionActivationState as Activation},
    Sequence,
};
use ironrdp_pdu::{
    input::{scan_code, unicode, InputEvent, InputEventPdu, ScanCodePdu, UnicodePdu},
    rdp::{
        capability_sets::InputFlags,
        headers::{encode_share_data, ShareDataPdu},
    },
};

fn fast_input(flags: InputFlags) -> bool {
    flags.intersects(InputFlags::FASTPATH_INPUT | InputFlags::FASTPATH_INPUT_2)
}

fn slow_event(event: &Event) -> Session<InputEvent> {
    use scan_code::KeyboardFlags as S;
    Ok(match event {
        Event::MouseEvent(m) => InputEvent::Mouse(*m),
        Event::KeyboardEvent(k, code) => {
            let mut flags = S::empty();
            flags.set(S::EXTENDED, k.contains(K::EXTENDED));
            flags.set(S::EXTENDED_1, k.contains(K::EXTENDED1));
            flags.set(S::RELEASE, k.contains(K::RELEASE));
            InputEvent::ScanCode(ScanCodePdu {
                flags,
                key_code: u16::from(*code),
            })
        }
        Event::UnicodeKeyboardEvent(k, unit) => {
            let mut flags = unicode::KeyboardFlags::empty();
            flags.set(unicode::KeyboardFlags::RELEASE, k.contains(K::RELEASE));
            InputEvent::Unicode(UnicodePdu {
                flags,
                unicode_code: *unit,
            })
        }
        _ => return Err("Unsupported RDP input"),
    })
}

struct Screen {
    image: DecodedImage,
    held: u8,
}

impl Screen {
    fn new(width: u16, height: u16) -> Session<Self> {
        Ok(Self {
            image: desktop(width, height)?,
            held: 0,
        })
    }

    fn resize(&mut self, width: u16, height: u16) -> Session<()> {
        // Reactivation replaces pixels, but a pending button-up still belongs to this session.
        self.image = desktop(width, height)?;
        Ok(())
    }
}

fn desktop(width: u16, height: u16) -> Session<DecodedImage> {
    if width == 0 || height == 0 || width > 3840 || height > 2160 {
        return Err("Unsupported RDP desktop size");
    }
    Ok(DecodedImage::new(PixelFormat::BgrA32, width, height))
}

// Windows may renegotiate the desktop during sign-in without closing TLS.
fn reactivate(
    framed: &mut driver::Framed<Stream>,
    factory: &ConnectionActivationFactory,
    stage: &mut ironrdp_session::ActiveStage,
) -> Session<(u16, u16, u32, InputFlags, [bool; 2])> {
    let mut seq = factory.create();
    let deadline = Instant::now() + Duration::from_secs(30);
    for _ in 0..64 {
        match seq.connection_activation_state() {
            Activation::Finalized {
                desktop_size,
                share_id,
                input_flags,
                refresh_rect_support,
                suppress_output_support,
                static_channel_chunk_size,
                enable_server_pointer,
                pointer_software_rendering,
                ..
            } => {
                if !stage.reactivate(
                    factory.io_channel_id(),
                    factory.user_channel_id(),
                    share_id,
                    enable_server_pointer,
                    pointer_software_rendering,
                    static_channel_chunk_size,
                ) {
                    return Err("Invalid RDP channel size");
                }
                return Ok((
                    desktop_size.width,
                    desktop_size.height,
                    share_id,
                    input_flags,
                    [refresh_rect_support, suppress_output_support],
                ));
            }
            Activation::Redirected { .. } => return Err("RDP redirection refused"),
            _ => {}
        }
        if Instant::now() >= deadline {
            return Err("RDP reactivation timed out");
        }
        let mut buf = Default::default();
        let written = if let Some(hint) = seq.next_pdu_hint() {
            let data = match framed.read_by_hint(hint) {
                Ok(data) => data,
                Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                    continue
                }
                Err(_) => return Err("RDP reactivation read"),
            };
            seq.step(&data, None, &mut buf)
        } else {
            seq.step_no_input(&mut buf)
        }
        .map_err(|_| "RDP reactivation failed")?;
        if !written.is_nothing() {
            framed
                .write_all(buf.filled())
                .map_err(|_| "RDP reactivation write")?;
            framed
                .get_inner_mut()
                .0
                .flush()
                .map_err(|_| "RDP reactivation flush")?;
        }
    }
    Err("RDP reactivation limit")
}

fn apply(
    framed: &mut driver::Framed<Stream>,
    outputs: Vec<StageOutput>,
    dirty: &mut Option<ironrdp_pdu::geometry::InclusiveRectangle>,
) -> Session<()> {
    let mut wrote = false;
    for output in outputs {
        match output {
            StageOutput::ResponseFrame(bytes) => {
                framed.write_all(&bytes).map_err(|_| "RDP write")?;
                wrote = true;
            }
            StageOutput::GraphicsUpdate(r) => {
                #[cfg(windows)]
                crate::egfx::note_cpu_damage();
                use ironrdp_pdu::geometry::Rectangle;
                *dirty = Some(match dirty.take() {
                    Some(prev) => prev.union(&r),
                    None => r,
                });
            }
            StageOutput::Terminate(_)
            | StageOutput::ServerRedirection(_)
            | StageOutput::DeactivateAll => return Err("RDP session ended or changed"),
            _ => {}
        }
    }
    if wrote {
        framed.get_inner_mut().0.flush().map_err(|_| "RDP flush")?;
    }
    Ok(())
}

// Keep the target cadence through small scheduler jitter, without banking
// a burst of frames while the desktop is idle.
fn next_deadline(previous: Instant, start: Instant, interval: Duration) -> Instant {
    if start >= previous + interval {
        start + interval
    } else {
        previous + interval
    }
}

struct FramePacer {
    due: Instant,
    retry: bool,
}

impl FramePacer {
    fn new(now: Instant) -> Self {
        Self {
            due: now,
            retry: false,
        }
    }

    #[cfg(windows)]
    fn read_until(&self, now: Instant, pending: bool) -> Instant {
        let idle = now + IO_TICK;
        if pending {
            idle.min(self.due)
        } else {
            idle
        }
    }

    fn sent(&mut self, start: Instant, interval: Duration) {
        // A late retry is a new cadence anchor, not a reason to send the
        // following frame immediately after the queue starts draining.
        self.due = if self.retry {
            start + interval
        } else {
            next_deadline(self.due, start, interval)
        };
        self.retry = false;
    }

    // Retry once early, then wait out the rest of the interval. Count only
    // the first rejection so retries do not double the adaptive pressure.
    fn full(&mut self, now: Instant, interval: Duration) -> bool {
        let early = IO_TICK.min(interval / 2);
        self.due = now + if self.retry { interval - early } else { early };
        self.retry = !self.retry;
        self.retry
    }
}

fn render(
    mut framed: driver::Framed<Stream>,
    r: c::ConnectionResult,
    #[cfg(windows)] mut hybrid: Option<crate::hybrid::Hybrid>,
    #[cfg(windows)] quality: crate::quality::Options,
    tx: SyncSender<Output>,
) -> Session<()> {
    let (mut width, mut height) = (r.desktop_size.width, r.desktop_size.height);
    let mut screen = Screen::new(width, height)?;
    let mut _redraw = [r.refresh_rect_support, r.suppress_output_support];
    let mut flags = r.input_flags;
    let mut share = r.share_id;
    // NLA-only session. Avoid retaining
    // the connector's credential-bearing config for subsequent activations.
    #[cfg(windows)]
    let soft_sync = r.multitransport_soft_sync();
    drop(r.activation_factory);
    #[cfg(windows)]
    let mut adaptive = crate::quality::Adaptive::new(quality);
    let activation = config("");
    #[cfg(windows)]
    let activation = quality.configure(activation);
    let factory = ConnectionActivationFactory::new(activation, r.io_channel_id, r.user_channel_id);
    let mut stage = ActiveStageBuilder {
        static_channels: r.static_channels,
        user_channel_id: r.user_channel_id,
        io_channel_id: r.io_channel_id,
        message_channel_id: r.message_channel_id,
        share_id: r.share_id,
        compression_type: r.compression_type,
        enable_server_pointer: r.enable_server_pointer,
        pointer_software_rendering: r.pointer_software_rendering,
    }
    .build();
    #[cfg(windows)]
    if let Some(side) = &mut hybrid {
        side.attach(&mut stage)?;
    }
    match tx.try_send(Output::Connected) {
        Ok(()) => {}
        Err(TrySendError::Disconnected(_)) => return Ok(()),
        Err(TrySendError::Full(_)) => return Err("RDP output queue full at activation"),
    }
    let mut dirty = None;
    #[cfg(windows)]
    let mut pending_texture = None;
    #[cfg(windows)]
    let mut resizing = false;
    #[cfg(windows)]
    let mut baseline = false;
    #[cfg(windows)]
    let mut gfx = false;
    // Diagnostic builds only. Keep counters per session, never pixels or identifiers.
    #[cfg(all(windows, debug_assertions, not(test)))]
    let mut lab = if std::env::var("WRT_RDP_METRICS").as_deref() == Ok("1")
        && std::env::var_os("WRT_LAB_LOSS_AT").is_some()
    {
        std::fs::File::create_new(std::env::temp_dir().join(format!(
            "wrt-recovery-{}-{:?}.log",
            std::process::id(),
            std::thread::current().id()
        )))
        .ok()
        .map(|file| (file, Instant::now(), 0))
    } else {
        None
    };
    let mut pacer = FramePacer::new(Instant::now());
    loop {
        #[cfg(windows)]
        if let Some(side) = &mut hybrid {
            let updates = side.poll(&mut stage, &mut screen.image).map_err(|e| {
                if crate::egfx::active() {
                    "Direct GPU stream interrupted. Reconnect with Auto GPU."
                } else {
                    e
                }
            })?;
            apply(&mut framed, updates, &mut dirty)?;
        }
        #[cfg(windows)]
        if let Some((w, h)) = stage.take_graphics_output_reset() {
            pending_texture = None;
            // The compositor already replaced the image. Reallocating here would
            // erase pixels delivered together with ResetGraphics.
            if w == 0
                || h == 0
                || w > 3840
                || h > 2160
                || (screen.image.width(), screen.image.height()) != (w, h)
            {
                return Err("Unsupported graphics desktop size");
            }
            (width, height) = (w, h);
            gfx = true;
            baseline = false;
            dirty = Some(ironrdp_pdu::geometry::InclusiveRectangle {
                left: 0,
                top: 0,
                right: w - 1,
                bottom: h - 1,
            });
        }
        #[cfg(windows)]
        if crate::egfx::take_fallback() {
            // The texture path has no UI-side CPU baseline. The next CPU
            // message must include the whole desktop even after backpressure.
            pending_texture = None;
            baseline = false;
            resizing = false;
            if crate::egfx::active() || !crate::egfx::fallback_damage() {
                dirty = None;
            }
        }
        #[cfg(windows)]
        #[cfg(all(debug_assertions, not(test)))]
        if let Some((file, next, count)) = &mut lab {
            if *count < 300 && Instant::now() >= *next {
                let (direct_frames, restarts, decode_failures) = crate::egfx::diagnostics();
                let _ = writeln!(file, "{:?} direct_frames={direct_frames} restarts={restarts} decode_failures={decode_failures}", crate::egfx::lab_counters());
                *next = Instant::now() + Duration::from_secs(1);
                *count += 1;
            }
        }
        #[cfg(windows)]
        if crate::egfx::refresh_due() {
            let requests = stage
                .request_full_redraw(width, height, _redraw[0], _redraw[1])
                .map_err(|_| "Desktop refresh encoding")?;
            for request in requests {
                framed
                    .write_all(&request)
                    .map_err(|_| "Desktop refresh write")?;
            }
            framed
                .get_inner_mut()
                .0
                .flush()
                .map_err(|_| "Desktop refresh flush")?;
        }
        #[cfg(windows)]
        if crate::egfx::take_reset() {
            // Never retry an old texture after reset, even on a full UI queue.
            pending_texture = None;
            dirty = None;
            pacer = FramePacer::new(Instant::now());
            resizing = true;
        }
        #[cfg(windows)]
        if let Some((w, h, texture)) = crate::egfx::take_ready()? {
            if (width, height) != (w, h) {
                return Err("Direct GPU size changed. Reconnect with Auto GPU.");
            }
            resizing = false;
            pending_texture = Some(texture);
            dirty = Some(ironrdp_pdu::geometry::InclusiveRectangle {
                left: 0,
                top: 0,
                right: w - 1,
                bottom: h - 1,
            });
        }
        #[cfg(windows)]
        if resizing {
            match tx.try_send(Output::Resizing) {
                Ok(()) => {
                    resizing = false;
                    crate::motion::notify();
                }
                Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => return Ok(()),
            }
        }
        // Bound input work per PDU so continuous mouse motion cannot starve paint.
        let mut batch = Vec::new();
        let rx = framed
            .get_inner_mut()
            .0
            .sock
            .rx
            .get_mut()
            .map_err(|_| "RDP input unavailable")?;
        for _ in 0..48 {
            match rx.try_recv() {
                Ok(Input::Stop) | Err(TryRecvError::Disconnected) => return Ok(()),
                Err(TryRecvError::Empty) => break,
                Ok(input) => batch.extend(events(input, &mut screen.held, width, height)?),
            }
            if batch.len() >= 128 {
                break;
            }
        }
        if !batch.is_empty() && !fast_input(flags) {
            for chunk in batch.chunks(48) {
                let inputs = chunk.iter().map(slow_event).collect::<Session<Vec<_>>>()?;
                let mut buf = Default::default();
                encode_share_data(
                    r.user_channel_id,
                    r.io_channel_id,
                    share,
                    ShareDataPdu::Input(InputEventPdu(inputs)),
                    &mut buf,
                )
                .map_err(|_| "RDP slow input encoding")?;
                framed
                    .write_all(buf.filled())
                    .map_err(|_| "RDP input write")?;
            }
            framed
                .get_inner_mut()
                .0
                .flush()
                .map_err(|_| "RDP input flush")?;
        } else if !batch.is_empty() {
            let outputs = stage
                .process_fastpath_input(&mut screen.image, &batch)
                .map_err(|_| "RDP input encoding")?;
            apply(&mut framed, outputs, &mut dirty)?;
        }
        #[cfg(windows)]
        if let Some((w, h)) = adaptive.poll(
            &framed.get_inner_mut().0.sock.tcp,
            (width, height),
            stage.display_control_capabilities().is_some(),
        ) {
            let packet = if let Some(side) = &mut hybrid {
                match stage.prepare_resize(w.into(), h.into(), Some(100), None) {
                    Some(Ok(batch)) => side.route(&mut stage, batch)?,
                    _ => None,
                }
            } else {
                stage
                    .encode_resize(w.into(), h.into(), Some(100), None)
                    .and_then(Result::ok)
            };
            if let Some(bytes) = packet {
                framed
                    .write_all(&bytes)
                    .map_err(|_| "RDP display resize write")?;
                framed
                    .get_inner_mut()
                    .0
                    .flush()
                    .map_err(|_| "RDP display resize flush")?;
            }
        }
        if let Some(changed) = dirty.as_ref().filter(|_| Instant::now() >= pacer.due) {
            #[cfg(windows)]
            let region = if baseline {
                crate::frame::Region::bounded(changed, width, height)
            } else {
                crate::frame::Region::full(width, height)
            };
            #[cfg(not(windows))]
            let _ = changed;
            #[cfg(windows)]
            let (direct_frames, restarts, decode_failures) = crate::egfx::diagnostics();
            #[cfg(windows)]
            let delay = adaptive.interval();
            #[cfg(not(windows))]
            let delay = Duration::from_millis(33);
            let frame_start = Instant::now();
            // Retry the newest complete image even if no other update arrives.
            match tx.try_send(Output::Screen {
                width,
                height,
                #[cfg(not(windows))]
                bgra: screen.image.data().to_vec(),
                #[cfg(windows)]
                region,
                #[cfg(windows)]
                bgra: if pending_texture.is_some() {
                    Vec::new()
                } else {
                    region.pack(screen.image.data(), width)
                },
                #[cfg(windows)]
                texture: pending_texture.clone(),
                #[cfg(windows)]
                sample: crate::quality::Sample {
                    udp_gfx_bytes: hybrid
                        .as_ref()
                        .map_or(0, crate::hybrid::Hybrid::graphics_bytes),
                    avc_frames: crate::avc::decoded_frames(),
                    direct_frames,
                    restarts,
                    decode_failures,
                    enqueued: Some(Instant::now()),
                    udp: stage.reliable_udp_dvc_tunnel_in_use(),
                    gfx,
                    ..adaptive.sample()
                },
            }) {
                Ok(()) => {
                    pacer.sent(frame_start, delay);
                    dirty = None;
                    #[cfg(windows)]
                    {
                        pending_texture = None;
                        crate::motion::notify();
                        adaptive.submitted();
                        baseline = true;
                    }
                }
                Err(TrySendError::Full(_)) => {
                    if pacer.full(Instant::now(), delay) {
                        #[cfg(windows)]
                        adaptive.congested();
                    }
                }
                Err(TrySendError::Disconnected(_)) => return Ok(()),
            }
        }
        // Framed retains incomplete PDUs on WouldBlock. Share one absolute
        // wait budget across all TLS reads, including fragmented packets.
        #[cfg(windows)]
        {
            framed.get_inner_mut().0.sock.read_until =
                Some(pacer.read_until(Instant::now(), dirty.is_some()));
        }
        let pdu = framed.read_pdu();
        #[cfg(windows)]
        {
            framed.get_inner_mut().0.sock.read_until = None;
        }
        let (action, data) = match pdu {
            Ok(pdu) => pdu,
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => continue,
            Err(_) => return Err("RDP read"),
        };
        let outputs = stage
            .process(&mut screen.image, action, &data, None)
            .map_err(|_| {
                #[cfg(windows)]
                if crate::egfx::active() {
                    return "RDP graphics recovery failed. Try Auto GPU.";
                }
                "RDP frame decode"
            })?;
        #[cfg(windows)]
        if crate::egfx::active()
            && !crate::egfx::fallback_pending()
            && outputs
                .iter()
                .any(|out| matches!(out, StageOutput::GraphicsUpdate(_)))
        {
            crate::egfx::restore_bitmap(&mut stage, &mut screen.image)?;
        }
        let mut outputs = outputs;
        #[cfg(windows)]
        for event in &mut outputs {
            if let StageOutput::MultitransportRequest(request) = event {
                use ironrdp_pdu::rdp::multitransport::MultitransportResponsePdu as Response;
                let accepted =
                    soft_sync && hybrid.as_mut().is_some_and(|side| side.try_open(request));
                let response = if accepted {
                    Response::success(request.request_id)
                } else {
                    Response::abort(request.request_id)
                };
                let bytes = stage
                    .encode_multitransport_response(&response)
                    .map_err(|_| "RDP UDP response encoding")?;
                framed
                    .write_all(&bytes)
                    .map_err(|_| "RDP UDP response write")?;
                framed
                    .get_inner_mut()
                    .0
                    .flush()
                    .map_err(|_| "RDP UDP response flush")?;
                if let Some(side) = hybrid.as_mut().filter(|_| accepted) {
                    side.attach(&mut stage)?;
                }
            }
        }
        let mut reset = false;
        outputs.retain(|out| {
            if matches!(out, StageOutput::DeactivateAll) {
                reset = true;
                false
            } else {
                true
            }
        });
        apply(&mut framed, outputs, &mut dirty)?;
        if reset {
            // Reuse setup polling so Stop and disconnect interrupt reactivation.
            framed.get_inner_mut().0.sock.deadline = Some(Instant::now() + Duration::from_secs(30));
            (width, height, share, flags, _redraw) = reactivate(&mut framed, &factory, &mut stage)?;
            framed.get_inner_mut().0.sock.deadline = None;
            #[cfg(windows)]
            if crate::egfx::active() {
                pending_texture = None;
                resizing = true;
                let _ = crate::egfx::take_ready()?;
            }
            screen.resize(width, height)?;
            pacer = FramePacer::new(Instant::now());
            dirty = None;
            #[cfg(windows)]
            {
                baseline = false;
                gfx = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(windows)]
    fn idle_read_does_not_consume_or_lose_data() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut rx = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut tx, _) = listener.accept().unwrap();
        assert_eq!(
            wait_readable(&rx, 2).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        tx.write_all(b"ab").unwrap();
        wait_readable(&rx, 1000).unwrap();
        let mut buf = [0; 2];
        rx.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"ab");
        drop(tx);
        wait_readable(&rx, 1000).unwrap();
        assert_eq!(rx.read(&mut buf).unwrap(), 0);
    }
    #[test]
    #[cfg(windows)]
    fn pending_frame_yields_between_fragments_without_losing_a_pdu() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let tcp = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut peer, _) = listener.accept().unwrap();
        let (_tx, rx) = std::sync::mpsc::channel();
        let mut framed = driver::Framed::new(Transport {
            tcp,
            rx: Mutex::new(Inbox::from(rx)),
            deadline: None,
            read_until: Some(Instant::now()),
        });
        let packet = [3, 0, 0, 7, 2, 0xf0, 0x80];
        framed.get_inner_mut().1.extend_from_slice(&packet[..4]);
        peer.write_all(&packet[4..]).unwrap();
        wait_readable(&framed.get_inner().0.tcp, 1000).unwrap();
        assert_eq!(framed.read_pdu().unwrap_err().kind(), ErrorKind::WouldBlock);
        assert_eq!(framed.peek(), &packet[..4]);
        framed.get_inner_mut().0.read_until = None;
        let (_, bytes) = framed.read_pdu().unwrap();
        assert_eq!(&bytes[..], &packet[..]);
        assert!(framed.peek().is_empty());
    }

    #[test]
    #[cfg(windows)]
    fn pending_frame_bounds_all_reads_without_idle_spin() {
        let start = Instant::now();
        let pacer = FramePacer::new(start + Duration::from_micros(3250));
        let until = pacer.read_until(start, true);
        assert_eq!(poll_millis(start, until).unwrap(), 4);
        assert_eq!(
            poll_millis(start + Duration::from_millis(3), until).unwrap(),
            1
        );
        assert_eq!(
            poll_millis(until, until).unwrap_err().kind(),
            ErrorKind::WouldBlock
        );
        assert_eq!(pacer.read_until(until, false), until + IO_TICK);
        assert_eq!(pacer.read_until(start + IO_TICK, true), until);
        assert_eq!(
            FramePacer::new(start + Duration::from_secs(1)).read_until(start, true),
            start + IO_TICK
        );
    }

    #[test]
    fn backpressure_retries_once_per_interval_and_resumes_cadence() {
        for fps in [15u64, 24, 30, 60] {
            let interval = Duration::from_nanos(1_000_000_000u64.div_ceil(fps));
            let start = Instant::now();
            let mut pacer = FramePacer::new(start);
            assert!(pacer.full(start, interval));
            assert_eq!(pacer.due, start + IO_TICK);
            assert!(!pacer.full(pacer.due, interval));
            assert_eq!(pacer.due, start + interval);
            assert!(pacer.full(pacer.due, interval));
            let accepted = pacer.due + interval / 2;
            pacer.sent(accepted, interval);
            assert_eq!(pacer.due, accepted + interval);
            assert!(pacer.full(pacer.due, interval));
        }
    }

    #[test]
    fn pacing_tolerates_windows_tick_jitter_without_catchup_bursts() {
        let start = Instant::now();
        let mut due = start;
        let mut count = 0;
        let interval = Duration::from_nanos(16_666_667);
        for i in 0..64 {
            let tick = start + Duration::from_micros(15_625 * i);
            if tick >= due {
                count += 1;
                due = next_deadline(due, tick, interval);
            }
        }
        assert_eq!(count, 60);
        let later = start + Duration::from_secs(60);
        assert!(next_deadline(due, later, interval) >= later + interval / 2);
    }
    #[test]
    fn negotiated_input_path() {
        assert!(!fast_input(InputFlags::empty()));
        assert!(fast_input(InputFlags::FASTPATH_INPUT));
        assert!(fast_input(InputFlags::FASTPATH_INPUT_2));
        let InputEvent::ScanCode(key) =
            slow_event(&Event::KeyboardEvent(K::EXTENDED | K::RELEASE, 0x4d)).unwrap()
        else {
            panic!()
        };
        assert_eq!(key.key_code, 0x4d);
        assert_eq!(key.flags.bits(), 0x8100);
        let InputEvent::Unicode(unit) =
            slow_event(&Event::UnicodeKeyboardEvent(K::RELEASE, 65)).unwrap()
        else {
            panic!()
        };
        assert_eq!(unit.flags.bits(), 0x8000);
    }
    #[test]
    #[cfg(windows)]
    fn display_requests_keep_nla() {
        let mut options = crate::quality::Options::default();
        for (width, height, scale) in [
            (1920, 1080, 100),
            (1280, 720, 100),
            (1600, 900, 100),
            (1920, 1080, 100),
            (2560, 1440, 150),
            (3840, 2160, 200),
        ] {
            for depth in [if width == 1280 { 16 } else { 32 }, 16, 24, 32] {
                let cfg = options.configure(config("test"));
                assert_eq!(
                    (
                        cfg.desktop_size.width,
                        cfg.desktop_size.height,
                        cfg.desktop_scale_factor
                    ),
                    (width, height, scale)
                );
                assert!(matches!(
                    cfg.compression_type,
                    Some(ironrdp_pdu::rdp::client_info::CompressionType::Rdp61)
                ));
                assert_eq!(cfg.bitmap.map_or(32, |b| b.color_depth), depth);
                assert!(cfg.enable_credssp && !cfg.enable_standard_rdp_security);
                options.cycle(170);
            }
            options.cycle(169);
        }
    }
    #[test]
    fn activation_size_limits() {
        assert!(desktop(0, 600).is_err());
        assert!(desktop(3841, 1080).is_err());
        assert_eq!(desktop(80, 60).unwrap().data().len(), 80 * 60 * 4);
    }
    #[test]
    fn nla_only() {
        assert!(allowed(Protocol::HYBRID) && allowed(Protocol::HYBRID_EX));
        assert!(!allowed(Protocol::empty()));
        assert!(!allowed(Protocol::SSL));
        assert!(!allowed(Protocol::SSL | Protocol::HYBRID));
        let cfg = config("LAB\\operator");
        assert!(cfg.enable_credssp && !cfg.enable_tls && !cfg.enable_standard_rdp_security);
        assert_eq!(cfg.domain.as_deref(), Some("LAB"));
    }
    #[test]
    fn pin_is_additional_and_fails_closed() {
        assert_eq!(decode_pin("AQI=").unwrap(), vec![1, 2]);
        assert!(decode_pin(" ").is_err());
        assert_eq!(binding(&[1], &[2]).unwrap_err(), "leaf pin mismatch");
        assert!(binding(&[1], &[]).is_err());
    }
    #[test]
    fn stop_and_disconnect_cancel_setup() {
        let (tx, rx) = std::sync::mpsc::channel();
        let rx = Inbox::from(rx);
        assert!(pending(&rx));
        assert!(tx.send(Input::Stop).is_ok());
        assert!(!pending(&rx));
        drop(tx);
        assert!(!pending(&rx));
    }
    #[test]
    fn pointer_edges_and_bounds() {
        let mut held = 0;
        let mut at = |buttons| {
            events(
                Input::Pointer {
                    x: 100,
                    y: 80,
                    buttons,
                },
                &mut held,
                100,
                80,
            )
            .unwrap()
        };
        let press = at(1);
        assert!(
            matches!(&press[..],[Event::MouseEvent(m),Event::MouseEvent(b)] if m.flags==F::MOVE && m.x_position==99 && m.y_position==79 && b.flags==(F::LEFT_BUTTON|F::DOWN))
        );
        assert_eq!(at(1).len(), 1);
        assert!(
            matches!(&at(2)[..],[_,Event::MouseEvent(l),Event::MouseEvent(r)] if l.flags==F::LEFT_BUTTON && r.flags==(F::RIGHT_BUTTON|F::DOWN))
        );
        assert!(matches!(&at(0)[..],[_,Event::MouseEvent(r)] if r.flags==F::RIGHT_BUTTON));
    }
    #[test]
    fn tls_diagnostics() {
        use rustls::CertificateError as Cert;
        for (cert, expected) in [
            (Cert::UnknownIssuer, "TLS: untrusted certificate issuer"),
            (Cert::NotValidForName, "TLS: certificate name mismatch"),
            (Cert::Expired, "TLS: certificate expired"),
        ] {
            let err = io::Error::new(
                ErrorKind::InvalidData,
                rustls::Error::InvalidCertificate(cert),
            );
            assert_eq!(tls_failure(&err), expected);
        }
    }
    #[test]
    fn release_after_desktop_resize() {
        let mut screen = Screen::new(100, 80).unwrap();
        let pointer = |buttons| Input::Pointer {
            x: 90,
            y: 70,
            buttons,
        };
        events(pointer(3), &mut screen.held, 100, 80).unwrap();
        assert_eq!(screen.held, 3);
        screen.resize(60, 40).unwrap();
        let release = events(pointer(0), &mut screen.held, 60, 40).unwrap();
        assert!(matches!(
            &release[..],
            [Event::MouseEvent(m), Event::MouseEvent(l), Event::MouseEvent(r)]
                if (m.x_position, m.y_position) == (59, 39)
                    && l.flags == F::LEFT_BUTTON && r.flags == F::RIGHT_BUTTON
        ));
    }
    #[test]
    fn keyboard_edges() {
        let key = events(
            Input::Key {
                scan: 0x14d,
                down: false,
            },
            &mut 0,
            1,
            1,
        )
        .unwrap();
        assert!(
            matches!(&key[..],[Event::KeyboardEvent(flags,0x4d)] if *flags==(K::EXTENDED|K::RELEASE))
        );
        assert_eq!(
            events(Input::Text("a\u{1f600}".as_bytes().to_vec()), &mut 0, 1, 1)
                .unwrap()
                .len(),
            6
        );
        assert!(events(Input::Text(vec![255]), &mut 0, 1, 1).is_err());
    }
}

#[cfg(test)]
#[test]
fn nla_upgrade_starts_tls_and_rejects_invalid_peer() {
    use std::{net::TcpListener, thread};
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut header = [0u8; 4];
        socket.read_exact(&mut header).unwrap();
        let len = u16::from_be_bytes([header[2], header[3]]);
        let mut hello = vec![0; len as usize - 4];
        socket.read_exact(&mut hello).unwrap();
        socket
            .write_all(&[3, 0, 0, 19, 14, 208, 0, 0, 0, 0, 0, 2, 0, 8, 0, 2, 0, 0, 0])
            .unwrap();
        let mut record = [0u8; 5];
        socket.read_exact(&mut record).unwrap();
        assert_eq!(record[0], 22);
        // Consume the ClientHello before closing. Unread data can make
        // Winsock reset the connection and discard the fatal alert.
        let mut body = vec![0; usize::from(u16::from_be_bytes([record[3], record[4]]))];
        socket.read_exact(&mut body).unwrap();
        assert_eq!(body.first(), Some(&1));
        socket.write_all(&[21, 3, 3, 0, 2, 2, 40]).unwrap();
        socket.shutdown(std::net::Shutdown::Write).unwrap();
        let _ = std::io::copy(&mut socket, &mut std::io::sink());
    });
    let (_input, rx) = std::sync::mpsc::channel();
    let (tx, out) = std::sync::mpsc::sync_channel(1);
    let req = Request {
        #[cfg(windows)]
        quality: Default::default(),
        host: "127.0.0.1".into(),
        port,
        user: "fixture".into(),
        password: zeroize::Zeroizing::new("synthetic".into()),
        pin: String::new(),
    };
    let status = run(req, rx.into(), tx);
    peer.join().unwrap();
    assert_eq!(status, Err("TLS: server rejected handshake"));
    assert!(out.try_recv().is_err());
}
