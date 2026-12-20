use ironrdp_connector as c;
use std::{
    net::TcpStream,
    os::windows::io::AsRawSocket,
    time::{Duration, Instant},
};
use windows_sys::Win32::Networking::WinSock::{TCP_INFO_v0, WSAIoctl, SIO_TCP_INFO};

pub const ACCELERATION: i32 = 177;
pub const TRANSPORT: i32 = 178;
pub const CONTROLS: [i32; 5] = [169, 170, 171, ACCELERATION, TRANSPORT];

#[derive(Clone, Copy, PartialEq)]
enum Acceleration {
    Classic,
    Auto,
    Direct,
}

#[derive(Clone, Copy)]
enum Transport {
    Auto,
    Tcp,
    Udp,
}

#[derive(Clone, Copy)]
pub struct Options {
    size: usize,
    color: usize,
    speed: usize,
    acceleration: Acceleration,
    gpu_color: bool,
    transport: Transport,
}

impl Transport {
    fn from_env(mode: Option<&std::ffi::OsStr>) -> Self {
        match mode {
            None => Self::Auto,
            Some(value) if value == "auto" => Self::Auto,
            Some(value) if value == "1" => Self::Udp,
            _ => Self::Tcp,
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        use std::env::var_os;
        use std::ffi::OsStr;
        let enabled = |name: &str| var_os(name).as_deref() == Some(OsStr::new("1"));
        Self {
            size: 0,
            color: 0,
            speed: 0,
            acceleration: if enabled("WRT_RDP_GFX") {
                Acceleration::Auto
            } else {
                Acceleration::Classic
            },
            gpu_color: enabled("WRT_RDP_GPU_COLOR"),
            transport: Transport::from_env(var_os("WRT_RDP_UDP").as_deref()),
        }
    }
}

const SIZES: [(u16, u16, u32); 6] = [
    (1920, 1080, 100),
    (1280, 720, 100),
    (1600, 900, 100),
    (1920, 1080, 100),
    (2560, 1440, 150),
    (3840, 2160, 200),
];
const COLORS: [u32; 4] = [32, 16, 24, 32];
const FPS: [u32; 5] = [0, 15, 24, 30, 60];
impl Options {
    pub fn cycle(&mut self, id: i32) {
        match id {
            169 => self.size = (self.size + 1) % SIZES.len(),
            170 => {
                self.color = (self.color + 1) % COLORS.len();
                if COLORS[self.color] != 32 {
                    self.acceleration = Acceleration::Classic;
                }
            }
            171 => self.speed = (self.speed + 1) % FPS.len(),
            ACCELERATION => {
                self.acceleration = match self.acceleration {
                    Acceleration::Classic => Acceleration::Auto,
                    Acceleration::Auto => Acceleration::Direct,
                    Acceleration::Direct => Acceleration::Classic,
                };
                self.gpu_color = self.acceleration != Acceleration::Classic;
                if self.gpu_color && COLORS[self.color] != 32 {
                    self.color = 3;
                }
            }
            TRANSPORT => {
                self.transport = match self.transport {
                    Transport::Auto => Transport::Tcp,
                    Transport::Tcp => Transport::Udp,
                    Transport::Udp => Transport::Auto,
                }
            }
            _ => (),
        }
    }
    pub fn direct(self) -> bool {
        self.acceleration == Acceleration::Direct
    }

    pub fn udp(self, graphics: bool, dvc: bool) -> bool {
        dvc && match self.transport {
            Transport::Auto => graphics,
            Transport::Tcp => false,
            Transport::Udp => true,
        }
    }

    pub fn hint(self) -> &'static str {
        if self.direct() {
            "Experimental Direct GPU · Single desktop only · Auto fallback"
        } else {
            "Display and transport   /   Click or press Space to cycle"
        }
    }

    pub fn labels(self) -> [&'static str; 5] {
        [
            [
                "Auto size",
                "720p",
                "900p",
                "1080p",
                "1440p 150%",
                "4K 200%",
            ][self.size],
            ["Auto color", "16 bit", "24 bit", "32 bit"][self.color],
            ["Auto FPS", "15 FPS", "24 FPS", "30 FPS", "60 FPS"][self.speed],
            match self.acceleration {
                Acceleration::Classic => "Acceleration · Classic",
                Acceleration::Auto => "Acceleration · Auto GPU",
                Acceleration::Direct => "Acceleration · Direct GPU",
            },
            match self.transport {
                Transport::Auto => "Transport · Auto",
                Transport::Tcp => "Transport · TCP",
                Transport::Udp => "Transport · UDP",
            },
        ]
    }
    pub fn configure(self, mut cfg: c::Config) -> c::Config {
        let (width, height, scale) = SIZES[self.size];
        // Request RDP 6.1 bulk compression. The server still chooses which
        // packets benefit and can send uncompressed data at any time.
        cfg.compression_type = Some(ironrdp_pdu::rdp::client_info::CompressionType::Rdp61);
        cfg.desktop_size = c::DesktopSize { width, height };
        cfg.desktop_scale_factor = scale;
        cfg.device_scale_factor = Some(if scale == 100 {
            100
        } else {
            if scale == 150 {
                140
            } else {
                180
            }
        });
        let depth =
            if self.color == 0 && self.size == 1 && self.acceleration == Acceleration::Classic {
                16
            } else {
                COLORS[self.color]
            };
        if depth != 32 {
            cfg.bitmap = Some(c::BitmapConfig {
                color_depth: depth,
                lossy_compression: false,
                codecs: ironrdp_pdu::rdp::capability_sets::BitmapCodecs(vec![]),
                drawing_orders: false,
            });
        }
        cfg
    }
    pub fn attach(self, connector: &mut c::ClientConnector) {
        let depth = connector
            .config
            .bitmap
            .as_ref()
            .map_or(32, |b| b.color_depth);
        let channels = self.channels(depth, || {
            crate::egfx::pipeline(self.direct(), self.gpu_color)
        });
        connector.config.support_dyn_vc_gfx_protocol = channels.as_ref().is_some_and(|dvc| {
            dvc.has_channel_name_of_type::<ironrdp_egfx::client::GraphicsPipelineClient>(
                ironrdp_egfx::CHANNEL_NAME,
            )
        });
        if let Some(channels) = channels {
            connector.attach_static_channel(channels);
        }
    }

    fn channels(
        self,
        depth: u32,
        create: impl FnOnce() -> Option<ironrdp_egfx::client::GraphicsPipelineClient>,
    ) -> Option<ironrdp_dvc::DrdynvcClient> {
        let gfx = (self.acceleration != Acceleration::Classic && depth == 32)
            .then(create)
            .flatten();
        if self.size != 0 && gfx.is_none() {
            return None;
        }
        // A graphics update can span many transport fragments (including
        // a full 3840x2160 BGRA screen). Keep control-only sessions small.
        let limit = if gfx.is_some() {
            ironrdp_dvc::DEFAULT_MAX_MESSAGE_SIZE
        } else {
            65536
        };
        let mut channels = ironrdp_dvc::DrdynvcClient::new()
            .with_max_message_size(limit)
            .with_max_transport_message_size(65536);
        if self.size == 0 {
            channels.attach_dynamic_channel(
                ironrdp_displaycontrol::client::DisplayControlClient::new(|_| Ok(vec![])),
            );
        }
        if let Some(gfx) = gfx {
            channels.attach_dynamic_channel(gfx);
        }
        Some(channels)
    }
}

fn stats(socket: &TcpStream) -> Option<(u64, u32)> {
    use std::mem::{size_of_val, zeroed};
    let version = 0u32;
    let mut returned = 0;
    // Synchronous read of fixed-size TCP_INFO v0 for this socket only.
    unsafe {
        let mut info: TCP_INFO_v0 = zeroed();
        let size = size_of_val(&info) as u32;
        let result = WSAIoctl(
            socket.as_raw_socket() as _,
            SIO_TCP_INFO,
            (&version as *const u32).cast(),
            4,
            (&mut info as *mut TCP_INFO_v0).cast(),
            size,
            &mut returned,
            std::ptr::null_mut(),
            None,
        );
        (result == 0 && returned == size && info.RttUs > 0).then_some((info.BytesIn, info.RttUs))
    }
}

#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub enqueued: Option<Instant>,
    pub udp_gfx_bytes: u64,
    pub avc_frames: u64,
    pub direct_frames: u64,
    pub restarts: u64,
    pub decode_failures: u64,
    pub gfx: bool,
    pub udp: bool,
    pub cap: u32,
    pub delivered: Option<u32>,
    pub network: Option<(u64, u32)>,
}
pub struct Adaptive {
    delivered: Option<u32>,
    submitted: u32,
    recent: [u32; 30],
    cursor: usize,
    network: Option<(u64, u32)>,
    options: Options,
    tier: usize,
    vote: i8,
    last: Instant,
    bytes: Option<u64>,
    full: u8,
    last_resize: Instant,
    pending: Option<(u16, u16)>,
    disabled: bool,
}
impl Adaptive {
    pub fn new(options: Options) -> Self {
        let now = Instant::now();
        Self {
            network: None,
            delivered: None,
            submitted: 0,
            recent: [u32::MAX; 30],
            cursor: 0,
            options,
            tier: 2,
            vote: 0,
            last: now,
            bytes: None,
            full: 0,
            last_resize: now,
            pending: None,
            disabled: false,
        }
    }
    fn cap(&self) -> u32 {
        let mut fps = FPS[self.options.speed];
        if fps == 0 {
            fps = [15, 24, 30, 60][self.tier];
        }
        fps
    }
    pub fn sample(&self) -> Sample {
        Sample {
            enqueued: None,
            udp_gfx_bytes: 0,
            avc_frames: 0,
            direct_frames: 0,
            restarts: 0,
            decode_failures: 0,
            gfx: false,
            udp: false,
            cap: self.cap(),
            delivered: self.delivered,
            network: self.network,
        }
    }
    pub fn interval(&self) -> Duration {
        Duration::from_nanos(1_000_000_000u64.div_ceil(self.cap() as u64))
    }
    pub fn submitted(&mut self) {
        self.submitted = self.submitted.saturating_add(1);
    }
    pub fn congested(&mut self) {
        self.full = self.full.saturating_add(1);
    }
    fn observe(&mut self, kbps: u64, rtt: u32, full: bool) {
        // Passive throughput is demand, not link capacity. Never downgrade an idle desktop.
        // A compressed, moving desktop can use well below 100 kb/s. Use
        // traffic only as an activity gate, never as a capacity estimate.
        let active = kbps >= 16;
        // Detect persistent queuing on a normally fast route. Age out the
        // low-water mark so a route change cannot suppress recovery forever.
        self.recent[self.cursor] = if active { rtt } else { u32::MAX };
        self.cursor = (self.cursor + 1) % self.recent.len();
        let base = self.recent.iter().copied().min().unwrap_or(rtt);
        let inflated = rtt >= base.saturating_mul(2) && rtt.saturating_sub(base) >= 50_000;
        let change = if full || (active && (rtt >= 180_000 || inflated)) {
            -1
        } else if active && rtt <= 80_000 {
            1
        } else {
            0
        };
        if change == 0 || self.vote.signum() != change {
            self.vote = 0;
        }
        self.vote += change;
        if self.vote <= -3 {
            self.tier = self.tier.saturating_sub(1);
            self.vote = 0;
        }
        if self.vote >= 8 {
            self.tier = (self.tier + 1).min(3);
            self.vote = 0;
        }
    }
    pub fn poll(
        &mut self,
        socket: &TcpStream,
        current: (u16, u16),
        supported: bool,
    ) -> Option<(u16, u16)> {
        let elapsed = self.last.elapsed();
        if elapsed < Duration::from_secs(1) {
            return None;
        }
        self.last = Instant::now();
        self.delivered = Some(
            (std::mem::take(&mut self.submitted) as f64 / elapsed.as_secs_f64()).round() as u32,
        );
        let full = std::mem::take(&mut self.full);
        if let Some((bytes, rtt)) = stats(socket) {
            let previous = self.bytes.replace(bytes)?;
            let kbps =
                bytes.saturating_sub(previous).saturating_mul(8) / elapsed.as_millis() as u64;
            self.network = Some((kbps, rtt / 1000));
            self.observe(kbps, rtt, full >= 3);
        } else {
            self.network = None;
            self.bytes = None;
            self.vote = 0;
            return None;
        }
        self.resize(current, supported)
    }
    fn resize(&mut self, current: (u16, u16), supported: bool) -> Option<(u16, u16)> {
        if self.options.size != 0 || self.disabled || !supported {
            return None;
        }
        if let Some(target) = self.pending {
            if current == target {
                self.pending = None;
            } else {
                if self.last_resize.elapsed() > Duration::from_secs(15) {
                    self.disabled = true;
                }
                return None;
            }
        }
        let (w, h, _) = SIZES[1 + self.tier.min(2)];
        if current == (w, h) || self.last_resize.elapsed() < Duration::from_secs(15) {
            return None;
        }
        self.pending = Some((w, h));
        self.last_resize = Instant::now();
        Some((w, h))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_policy_requires_dvc_and_defaults_to_graphics() {
        for (mode, resize_only, graphics) in [
            (None, false, true),
            (Some("auto"), false, true),
            (Some("0"), false, false),
            (Some("1"), true, true),
            (Some(""), false, false),
            (Some("invalid"), false, false),
        ] {
            let options = Options {
                transport: Transport::from_env(mode.map(std::ffi::OsStr::new)),
                ..Default::default()
            };
            for (offered, expected) in [(false, resize_only), (true, graphics)] {
                assert!(!options.udp(offered, false));
                assert_eq!(
                    options.udp(offered, true),
                    expected,
                    "{mode:?} graphics={offered}"
                );
            }
        }
    }

    #[test]
    fn dialog_cycles_and_enforces_compatible_modes() {
        let mut options = Options {
            acceleration: Acceleration::Classic,
            transport: Transport::Auto,
            ..Default::default()
        };
        assert!(options
            .channels(32, || panic!("classic created decoder"))
            .is_some());
        assert!(!options.udp(false, true));
        assert!(options.udp(true, true));
        options.cycle(TRANSPORT);
        assert!(!options.udp(true, true));
        options.cycle(TRANSPORT);
        assert!(options.udp(false, true));
        assert!(!options.udp(true, false));
        options.cycle(TRANSPORT);
        assert!(!options.udp(false, true));
        options.cycle(170);
        options.cycle(ACCELERATION);
        assert!(options.gpu_color && !options.direct());
        assert_eq!(options.labels()[1], "32 bit");
        options.cycle(ACCELERATION);
        assert!(options.direct() && options.hint().contains("Auto fallback"));
        options.cycle(ACCELERATION);
        assert!(options.acceleration == Acceleration::Classic);
    }

    #[test]
    fn classic_fallback_preserves_auto_resize() {
        let fixed = Options {
            size: 1,
            ..Default::default()
        };
        for depth in [16, 24] {
            assert!(fixed
                .channels(depth, || panic!("unexpected decoder"))
                .is_none());
        }
        assert!(fixed.channels(32, || None).is_none());
        let auto = Options::default().channels(32, || None).unwrap();
        assert!(auto.has_channel_name(ironrdp_displaycontrol::CHANNEL_NAME));
        assert!(!auto.has_channel_name(ironrdp_egfx::CHANNEL_NAME));
    }

    #[test]
    fn graphics_shares_drdynvc_with_auto_resize_only() {
        use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};
        struct Handler;
        impl GraphicsPipelineHandler for Handler {}
        for size in [0, 3] {
            let options = Options {
                size,
                acceleration: Acceleration::Auto,
                ..Default::default()
            };
            let channels = options
                .channels(32, || {
                    Some(GraphicsPipelineClient::new(Box::new(Handler), None))
                })
                .unwrap();
            assert!(channels
                .has_channel_name_of_type::<GraphicsPipelineClient>(ironrdp_egfx::CHANNEL_NAME));
            assert_eq!(
                channels.has_channel_name(ironrdp_displaycontrol::CHANNEL_NAME),
                size == 0
            );
        }
    }
    #[test]
    fn idle_and_spikes_do_not_degrade() {
        let mut a = Adaptive::new(Options::default());
        for _ in 0..50 {
            a.observe(0, 300000, false);
        }
        a.observe(600, 250000, false);
        a.observe(600, 250000, false);
        assert_eq!(a.tier, 2);
        a.observe(600, 250000, false);
        assert_eq!(a.tier, 1);
        for _ in 0..7 {
            a.observe(6000, 20000, false);
        }
        assert_eq!(a.tier, 1);
        a.observe(6000, 20000, false);
        assert_eq!(a.tier, 2);
    }
    #[test]
    fn direct_resize_tracks_acknowledgement() {
        let mut a = Adaptive::new(Options {
            acceleration: Acceleration::Direct,
            ..Options::default()
        });
        a.tier = 0;
        a.last_resize -= Duration::from_secs(16);
        assert_eq!(a.resize((1920, 1080), true), Some((1280, 720)));
        assert_eq!(a.resize((1280, 720), true), None);
        assert!(a.pending.is_none() && !a.disabled);
        a.tier = 2;
        a.last_resize -= Duration::from_secs(16);
        assert_eq!(a.resize((1280, 720), true), Some((1920, 1080)));
    }
    #[test]
    fn resize_requires_support_and_acknowledgement() {
        let mut a = Adaptive::new(Options::default());
        a.tier = 0;
        let current = (1920, 1080);
        assert_eq!(a.resize(current, true), None);
        a.last_resize -= Duration::from_secs(16);
        assert_eq!(a.resize(current, false), None);
        assert_eq!(a.resize(current, true), Some((1280, 720)));
        a.last_resize -= Duration::from_secs(16);
        assert_eq!(a.resize(current, true), None);
        assert!(a.disabled);
    }
    #[test]
    fn windows_socket_reports_received_bytes() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut rx = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut tx, _) = listener.accept().unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        tx.write_all(&[42; 4096]).unwrap();
        rx.read_exact(&mut [0; 4096]).unwrap();
        let (received, _) = stats(&rx).expect("Windows TCP statistics");
        assert!(received >= 4096);
    }
    #[test]
    fn recovery_does_not_require_full_hd_traffic_at_720p() {
        let mut a = Adaptive::new(Options::default());
        a.tier = 0;
        for _ in 0..16 {
            a.observe(48, 25000, false);
        }
        assert_eq!(a.tier, 2);
    }
    #[test]
    fn keepalive_does_not_trigger_recovery() {
        let mut a = Adaptive::new(Options::default());
        a.tier = 0;
        for _ in 0..30 {
            a.observe(2, 18000, false);
        }
        assert_eq!(a.tier, 0);
    }
    #[test]
    fn relative_delay_requires_sustained_load_and_ages_out() {
        let mut a = Adaptive::new(Options::default());
        a.observe(300, 10000, false);
        for _ in 0..2 {
            a.observe(300, 70000, false);
        }
        assert_eq!(a.tier, 2);
        a.observe(300, 70000, false);
        assert_eq!(a.tier, 1);
        for _ in 0..48 {
            a.observe(300, 70000, false);
        }
        assert!(a.tier >= 2);
    }
    #[test]
    fn manual_fps_is_fixed() {
        let mut a = Adaptive::new(Options {
            speed: 4,
            ..Default::default()
        });
        for _ in 0..10 {
            a.observe(500, 250000, true);
        }
        assert_eq!(a.tier, 0);
        assert_eq!(a.interval().as_micros(), 16666);
    }
}
