//! Reliable UDP sideband for an authenticated blocking RDP session.
use ironrdp_connector::{ClientConnector, MultitransportResult, Written};
use ironrdp_core::WriteBuf;
use ironrdp_dvc::{pdu::SoftSyncTunnelType, DrdynvcClient, DvcMessageBatch};
use ironrdp_rdpeudp_tokio::{MultitransportBootstrap, UdpTlsConfig, UdpTransport};
use ironrdp_session::{image::DecodedImage, ActiveStage, ActiveStageOutput};
use std::{net::SocketAddr, sync::Arc, time::Duration};
use tokio::runtime::Runtime;

type Session<T> = Result<T, &'static str>;

const OPEN_TIMEOUT: Duration = Duration::from_secs(4);

/// Decide whether to advertise reliable UDP and Soft-Sync. A server request
/// still needs negotiated Soft-Sync and an authenticated reliable tunnel.
pub(crate) fn select(graphics: bool, has_dvc: bool) -> bool {
    eligible(
        std::env::var_os("WRT_RDP_UDP").as_deref(),
        graphics,
        has_dvc,
    )
}

fn eligible(mode: Option<&std::ffi::OsStr>, graphics: bool, has_dvc: bool) -> bool {
    has_dvc
        && match mode {
            None => graphics,
            Some(value) => match value.to_str() {
                Some("1") => true,
                Some("auto") => graphics,
                _ => false, // Forced TCP, malformed or unrecognized setting.
            },
        }
}

pub(crate) struct Hybrid {
    peer: SocketAddr,
    name: String,
    leaf: Vec<u8>,
    link: Option<Link>,
    attempted: bool,
    graphics_bytes: u64,
}

struct Link {
    transport: UdpTransport,
    runtime: Runtime,
}

impl Hybrid {
    pub(crate) fn new(peer: SocketAddr, name: String, leaf: Vec<u8>) -> Self {
        Self {
            peer,
            name,
            leaf,
            link: None,
            attempted: false,
            graphics_bytes: 0,
        }
    }

    /// Inbound graphics DVC payload bytes accepted over reliable UDP this session.
    pub(crate) fn graphics_bytes(&self) -> u64 {
        self.graphics_bytes
    }

    pub(crate) fn preactivate(
        &mut self,
        connector: &mut ClientConnector,
        buf: &mut WriteBuf,
    ) -> Session<Written> {
        if connector.multitransport_soft_sync_negotiated() == Some(true)
            && connector
                .get_static_channel_processor::<DrdynvcClient>()
                .is_some()
            && connector
                .multitransport_request()
                .is_some_and(|req| self.try_open(req))
        {
            return connector
                .complete_multitransport(MultitransportResult::Success, buf)
                .map_err(|_| "RDP UDP negotiation response");
        }
        connector
            .skip_multitransport(buf)
            .map_err(|_| "RDP UDP decline")
    }

    pub(crate) fn try_open(
        &mut self,
        request: &ironrdp_pdu::rdp::multitransport::MultitransportRequestPdu,
    ) -> bool {
        use ironrdp_pdu::rdp::multitransport::RequestedProtocol;
        // A peer cannot force repeated TLS handshakes or replace a live tunnel.
        if self.attempted || request.requested_protocol != RequestedProtocol::UdpFecR {
            return false;
        }
        self.attempted = true;
        self.link = self.connect(MultitransportBootstrap::new(request.clone()));
        self.link.is_some()
    }

    pub(crate) fn attach(&mut self, stage: &mut ActiveStage) -> Session<()> {
        if self
            .link
            .as_ref()
            .is_some_and(|link| !link.transport.is_alive())
        {
            // No channel has migrated yet. Keep the original authenticated TCP session.
            self.link = None;
        }
        if self.link.is_some() {
            stage
                .enable_reliable_udp_dvc_tunnel()
                .map_err(|_| "RDP UDP channel unavailable")?;
        }
        Ok(())
    }

    pub(crate) fn poll(
        &mut self,
        stage: &mut ActiveStage,
        image: &mut DecodedImage,
    ) -> Session<Vec<ActiveStageOutput>> {
        self.drain(stage, image)
    }

    pub(crate) fn route(
        &mut self,
        stage: &mut ActiveStage,
        batch: DvcMessageBatch,
    ) -> Session<Option<Vec<u8>>> {
        match stage.dvc_tunnel_for_channel(batch.channel_id()) {
            None => stage
                .encode_dvc_messages(batch.into_messages())
                .map(Some)
                .map_err(|_| "RDP TCP DVC encoding"),
            Some(SoftSyncTunnelType::RELIABLE_UDP) => {
                self.link
                    .as_mut()
                    .ok_or("RDP UDP unavailable")?
                    .send(batch)?;
                Ok(None)
            }
            _ => Err("RDP unsupported DVC tunnel"),
        }
    }
}

impl Hybrid {
    fn connect(&self, mut bootstrap: MultitransportBootstrap) -> Option<Link> {
        if self.name.is_empty()
            || self.leaf.is_empty()
            || tokio::runtime::Handle::try_current().is_ok()
        {
            return None;
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("rdp-udp")
            .enable_all()
            .build()
            .ok()?;
        // Strict verification first. Only the authenticated TCP peer's exact
        // certificate can override a platform trust failure for this session.
        let leaf = self.leaf.clone();
        let tls = UdpTlsConfig {
            certificate_validation: ironrdp_tls::CertificateValidation::Strict,
            certificate_validation_endpoint: self.peer.to_string(),
            certificate_validation_callback: Some(Arc::new(move |der, _, _| {
                der == leaf.as_slice()
            })),
        };
        let connected = runtime.block_on(async {
            tokio::time::timeout(
                OPEN_TIMEOUT,
                bootstrap.connect(self.peer, self.name.clone(), Default::default(), tls),
            )
            .await
        });
        if !matches!(connected, Ok(Ok(()))) {
            // The TLS implementation can still be unwinding a blocking task.
            runtime.shutdown_background();
            return None;
        }
        Some(Link {
            transport: bootstrap.take_transport().filter(UdpTransport::is_alive)?,
            runtime,
        })
    }

    fn drain(
        &mut self,
        stage: &mut ActiveStage,
        image: &mut DecodedImage,
    ) -> Session<Vec<ActiveStageOutput>> {
        let mut outputs = Vec::new();
        let Some(link) = self.link.as_mut() else {
            return Ok(outputs);
        };
        // The server can send data before the TCP Soft-Sync response. Leave
        // those packets queued until the stage has installed the channel map.
        if !stage.reliable_udp_dvc_tunnel_in_use() {
            if !link.transport.is_alive() {
                stage
                    .disable_reliable_udp_dvc_tunnel()
                    .map_err(|_| "RDP UDP disable failed")?;
                self.link = None;
            }
            return Ok(outputs);
        }
        for _ in 0..16 {
            let Some(data) = link.try_receive()? else {
                break;
            };
            let Some((batch, events)) = process_payload(stage, image, &data)? else {
                continue;
            };
            self.graphics_bytes = self.graphics_bytes.saturating_add(graphics_payload_bytes(
                stage,
                batch.channel_id(),
                &data,
            ));
            if !batch.messages().is_empty() {
                // The validated ingress tunnel owns this response, including a
                // rejected CREATE or completed CLOSE without a channel mapping.
                link.send(batch)?;
            }
            outputs.extend(events);
        }
        Ok(outputs)
    }
}

impl Link {
    fn try_receive(&mut self) -> Session<Option<Vec<u8>>> {
        self.runtime.block_on(async {
            tokio::select! {
                biased;
                data = self.transport.recv() => data.map(Some).ok_or("RDP UDP disconnected; reconnect over TCP"),
                _ = std::future::ready(()) => Ok(None),
            }
        })
    }

    fn send(&mut self, batch: DvcMessageBatch) -> Session<()> {
        self.runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(250), async {
                for message in batch.into_messages() {
                    let data = message
                        .encode_unframed_pdu()
                        .map_err(|_| "RDP UDP DVC encoding")?;
                    self.transport
                        .send(data)
                        .await
                        .map_err(|_| "RDP UDP send failed")?;
                }
                Ok(())
            })
            .await
            .map_err(|_| "RDP UDP send timeout")?
        })
    }
}

// Called only after process_dvc_tunnel validates the route and accepts the PDU.
// A declined channel can also yield an empty successful batch. Resolve the
// current processor each time because channel IDs can be reused after CLOSE.
fn graphics_payload_bytes(stage: &ActiveStage, id: u32, data: &[u8]) -> u64 {
    use ironrdp_egfx::client::GraphicsPipelineClient;
    let Some(&header) = data.first() else {
        return 0;
    };
    // MS-RDPEDYC DATA_FIRST also carries a total length. Count only the
    // fragment actually delivered, including for compressed wire payloads.
    let width = |bits: u8| 1usize << (bits & 3);
    let length_field = match header >> 4 {
        2 | 6 => width(header >> 2),
        3 | 7 => 0,
        _ => return 0,
    };
    if stage
        .get_dvc_by_channel_id::<GraphicsPipelineClient>(id)
        .is_none()
    {
        return 0;
    }
    data.len().saturating_sub(1 + width(header) + length_field) as u64
}

type TunnelUpdate = (DvcMessageBatch, Vec<ActiveStageOutput>);
fn process_payload(
    stage: &mut ActiveStage,
    image: &mut DecodedImage,
    data: &[u8],
) -> Session<Option<TunnelUpdate>> {
    // Continuous auto-detection may carry subheaders without channel data.
    let Some(header) = data.first() else {
        return Ok(None);
    };
    stage
        .process_dvc_tunnel(image, SoftSyncTunnelType::RELIABLE_UDP, data)
        .map(Some)
        .map_err(|_| match header >> 4 {
            1 => "UDP channel create rejected",
            2 | 3 => "UDP channel data rejected",
            4 => "UDP channel close rejected",
            6 | 7 => "UDP compressed data rejected",
            _ => "UDP unexpected channel command",
        })
}

#[test]
fn standalone_control_is_not_a_dynamic_channel_packet() {
    let mut stage = ironrdp_session::ActiveStageBuilder {
        static_channels: Default::default(),
        user_channel_id: 1001,
        io_channel_id: 1003,
        message_channel_id: None,
        share_id: 1,
        compression_type: None,
        enable_server_pointer: false,
        pointer_software_rendering: false,
    }
    .build();
    let mut image = DecodedImage::new(
        ironrdp_graphics::image_processing::PixelFormat::BgrA32,
        64,
        64,
    );
    assert!(matches!(
        process_payload(&mut stage, &mut image, &[]),
        Ok(None)
    ));
    assert!(matches!(
        process_payload(&mut stage, &mut image, &[0x30]),
        Err("UDP channel data rejected")
    ));
}

#[test]
fn graphics_accounting_uses_live_processor_and_fragment_sizes() {
    use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};
    struct Handler;
    impl GraphicsPipelineHandler for Handler {}
    let mut channels = DrdynvcClient::new();
    channels
        .attach_established_dynamic_channel(
            513,
            GraphicsPipelineClient::new(Box::new(Handler), None),
        )
        .unwrap();
    channels
        .attach_established_dynamic_channel(
            7,
            ironrdp_displaycontrol::client::DisplayControlClient::new(|_| Ok(vec![])),
        )
        .unwrap();
    let mut builder = ironrdp_session::ActiveStageBuilder {
        static_channels: Default::default(),
        user_channel_id: 1001,
        io_channel_id: 1003,
        message_channel_id: None,
        share_id: 1,
        compression_type: None,
        enable_server_pointer: false,
        pointer_software_rendering: false,
    };
    builder.static_channels.insert(channels);
    let mut stage = builder.build();
    let count = |id, data: &[u8]| graphics_payload_bytes(&stage, id, data);
    assert_eq!(count(513, &[0x29, 1, 2, 0, 0, 1, 0, 9, 8]), 2);
    assert_eq!(count(513, &[0x31, 1, 2, 9, 8, 7]), 3);
    assert_eq!(count(513, &[0x72, 1, 2, 0, 0, 9]), 1);
    assert_eq!(count(513, &[0x41, 1, 2]), 0);
    assert_eq!(count(7, &[0x30, 7, 9]), 0);
    assert_eq!(count(8, &[0x30, 8, 9]), 0);
    stage
        .get_svc_processor_mut::<DrdynvcClient>()
        .unwrap()
        .close_channel(513);
    assert_eq!(graphics_payload_bytes(&stage, 513, &[0x31, 1, 2, 9]), 0);
}

#[cfg(test)]
#[path = "udp_graphics_test.rs"]
mod udp_graphics_test;

#[test]
fn selection_requires_managed_channels_and_defaults_to_graphics() {
    use std::ffi::OsStr;
    for (mode, without_graphics, with_graphics) in [
        (None, false, true),
        (Some("auto"), false, true),
        (Some("1"), true, true),
        (Some("0"), false, false),
        (Some(""), false, false),
        (Some("invalid"), false, false),
    ] {
        let mode = mode.map(OsStr::new);
        for (graphics, expected) in [(false, without_graphics), (true, with_graphics)] {
            assert!(!eligible(mode, graphics, false));
            assert_eq!(
                eligible(mode, graphics, true),
                expected,
                "{mode:?} graphics={graphics}"
            );
        }
    }
}

#[test]
fn silent_udp_peer_leaves_tcp_in_place_and_cannot_trigger_retries() {
    use ironrdp_pdu::rdp::{
        headers::{BasicSecurityHeader, BasicSecurityHeaderFlags},
        multitransport::{MultitransportRequestPdu, RequestedProtocol},
    };
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let peer = socket.local_addr().unwrap();
    let mut request = MultitransportRequestPdu {
        security_header: BasicSecurityHeader {
            flags: BasicSecurityHeaderFlags::TRANSPORT_REQ,
        },
        request_id: 1,
        requested_protocol: RequestedProtocol::UdpFecL,
        security_cookie: [0; 16],
    };
    let mut side = Hybrid::new(peer, "localhost".into(), vec![1]);
    assert!(!side.try_open(&request));
    assert!(!side.attempted);
    request.requested_protocol = RequestedProtocol::UdpFecR;
    let mut missing_identity = Hybrid::new(peer, "localhost".into(), Vec::new());
    assert!(!missing_identity.try_open(&request));
    socket.set_nonblocking(true).unwrap();
    assert_eq!(
        socket.peek_from(&mut [0; 2048]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    let start = std::time::Instant::now();
    assert!(!side.try_open(&request));
    assert!(socket.peek_from(&mut [0; 2048]).is_ok());
    assert!(side.attempted && side.link.is_none());
    assert!(!side.try_open(&request));
    assert!(start.elapsed() < OPEN_TIMEOUT + Duration::from_secs(2));
}
