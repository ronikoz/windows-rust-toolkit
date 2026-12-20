//! Loopback only. No host arguments, profiles, stored credentials or trust changes.
use ironrdp_pdu::rdp::{
    headers::{BasicSecurityHeader, BasicSecurityHeaderFlags},
    multitransport::{MultitransportRequestPdu, MultitransportResponsePdu, RequestedProtocol},
};
use ironrdp_rdpeudp_tokio::{
    TunnelConfig, UdpAcceptConfig, UdpTransportConfig, accept_udp, connect_udp_with_socket,
};
use ironrdp_tls::CertificateValidation;
use rustls::pki_types::PrivatePkcs8KeyDer;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
    time::timeout,
};
use tokio_rustls::{TlsAcceptor, TlsConnector};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LOCAL: &str = "127.0.0.1:0";

#[cfg(windows)]
fn video() -> windows::core::Result<bool> {
    use windows::{
        Win32::Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::Common::DXGI_FORMAT_NV12,
        },
        core::Interface,
    };
    // SAFETY: use the default hardware adapter, a local output pointer and
    // initialized COM objects. No media or remote data enters this probe.
    unsafe {
        let mut device = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            Default::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
        let video: ID3D11VideoDevice = device.unwrap().cast()?;
        for i in 0..video.GetVideoDecoderProfileCount() {
            let profile = video.GetVideoDecoderProfile(i)?;
            if profile == D3D11_DECODER_PROFILE_H264_VLD_NOFGT
                && video
                    .CheckVideoDecoderFormat(&profile, DXGI_FORMAT_NV12)?
                    .as_bool()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

// Private fixed-size lab records. No RDP virtual channel framing.
async fn tcp_record(
    tx: &mut (impl tokio::io::AsyncWrite + Unpin),
    rx: &mut (impl tokio::io::AsyncRead + Unpin),
    payload: &[u8],
) -> Result<()> {
    tx.write_all(payload).await?;
    let mut received = vec![0; payload.len()];
    rx.read_exact(&mut received).await?;
    if received != payload {
        return Err("TCP record mismatch".into());
    }
    Ok(())
}

async fn trial(block: bool, wrong_pin: bool) -> Result<()> {
    let tcp = TcpListener::bind(LOCAL).await?;
    let main = TcpStream::connect(tcp.local_addr()?).await?;
    let (peer, _) = tcp.accept().await?;
    let socket = UdpSocket::bind(LOCAL).await?;
    let addr = socket.local_addr()?;
    let identity = rcgen::generate_simple_self_signed(vec!["localhost".into()])?;
    let cert = identity.cert.der().clone();
    let provider = rustls::crypto::CryptoProvider::get_default().ok_or("missing TLS provider")?;
    let server = rustls::ServerConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(
            vec![cert.clone()],
            PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der()).into(),
        )?;
    let server = Arc::new(server);
    let mut trust = rustls::RootCertStore::empty();
    trust.add(cert.clone())?;
    let client = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .with_root_certificates(trust)
        .with_no_client_auth();
    let (mut main, mut peer) = tokio::try_join!(
        TlsConnector::from(Arc::new(client)).connect("localhost".try_into()?, main),
        TlsAcceptor::from(server.clone()).accept(peer)
    )?;
    let mut security_cookie = [0u8; 16];
    provider
        .secure_random
        .fill(&mut security_cookie)
        .map_err(|_| "random source")?;
    let tunnel = TunnelConfig {
        request_id: 1,
        security_cookie,
    };
    // Exercise only the multitransport request/response payload over
    // this TLS connection. The test does not emulate MCS, CredSSP or a GFX server.
    let request = MultitransportRequestPdu {
        security_header: BasicSecurityHeader {
            flags: BasicSecurityHeaderFlags::TRANSPORT_REQ,
        },
        request_id: tunnel.request_id,
        requested_protocol: RequestedProtocol::UdpFecR,
        security_cookie,
    };
    peer.write_all(&ironrdp_core::encode_vec(&request)?).await?;
    let mut wire = [0u8; 28];
    main.read_exact(&mut wire).await?;
    let received = ironrdp_core::decode::<MultitransportRequestPdu>(&wire)?;
    if received.requested_protocol != RequestedProtocol::UdpFecR {
        return Err("unsupported tunnel".into());
    }
    let mut cfg = UdpTransportConfig::new(
        addr,
        "localhost".into(),
        TunnelConfig {
            request_id: received.request_id,
            security_cookie: received.security_cookie,
        },
    );
    cfg.tls.certificate_validation = CertificateValidation::Strict;
    cfg.tls.certificate_validation_callback = Some(Arc::new(move |leaf, _, _| {
        !wrong_pin && leaf == cert.as_ref()
    }));
    cfg.handshake_timeout = Duration::from_millis(750);
    let mut accept = None;
    let mut blackhole = None;
    if !block {
        let settings = UdpAcceptConfig {
            tls_config: server,
            tunnel_config: tunnel,
            connection_config: Default::default(),
            accept_timeout: Duration::from_secs(4),
        };
        accept = Some(tokio::spawn(accept_udp(socket, settings)));
    } else {
        blackhole = Some(socket);
    }
    let start = Instant::now();
    let result = timeout(
        Duration::from_secs(5),
        connect_udp_with_socket(cfg, UdpSocket::bind(LOCAL).await?),
    )
    .await?;
    let response = if result.is_ok() {
        MultitransportResponsePdu::success(received.request_id)
    } else {
        MultitransportResponsePdu::abort(received.request_id)
    };
    main.write_all(&ironrdp_core::encode_vec(&response)?)
        .await?;
    let mut reply = [0u8; 12];
    peer.read_exact(&mut reply).await?;
    let status = ironrdp_core::decode::<MultitransportResponsePdu>(&reply)?;
    if status.request_id != request.request_id || status.is_success() != result.is_ok() {
        return Err("wrong response".into());
    }
    let mut udp = if status.is_success() {
        Some((result?, accept.ok_or("missing listener")?.await??))
    } else {
        if let Some(task) = accept {
            task.abort();
            let _ = task.await;
        }
        None
    };
    drop(blackhole);
    if udp.is_some() == (block || wrong_pin) {
        return Err("unexpected negotiation outcome".into());
    }
    let setup = start.elapsed();
    let mut via_udp = 0;
    let mut via_tcp = 0;
    for n in 0..40u8 {
        // Inject loss at a known delivery boundary. Never replay ambiguous sends.
        if n == 32 {
            udp.take();
        }
        tcp_record(&mut main, &mut peer, &[b'C', n]).await?;
        let mut message = vec![n; 4096];
        message[0] = b'D';
        if let Some((client, server)) = udp.as_mut() {
            client.send(message.clone()).await?;
            let data = server.recv().await.ok_or("missing payload")?;
            if data != message {
                return Err("different payload".into());
            }
            server.send(data).await?;
            if client.recv().await != Some(message) {
                return Err("different echo".into());
            }
            via_udp += 1;
        } else {
            tcp_record(&mut main, &mut peer, &message).await?;
            tcp_record(&mut peer, &mut main, &message).await?;
            via_tcp += 1;
        }
    }
    let expected = if block || wrong_pin { (0, 40) } else { (32, 8) };
    if (via_udp, via_tcp) != expected {
        return Err("incorrect lab routing".into());
    }
    println!(
        "loopback lab only block={block} wrong_pin={wrong_pin} setup={setup:?} control_tcp=40 display_udp={via_udp} display_tcp={via_tcp}"
    );
    Ok(())
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    // Match the Ring backend selected by the pinned IronRDP UDP lab crate.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    #[cfg(windows)]
    println!("H.264 VLD NV12 hardware capability {:?}", video());
    for (block, bad) in [(false, false), (true, false), (false, true)] {
        timeout(Duration::from_secs(12), trial(block, bad)).await??;
    }
    Ok(())
}

#[test]
fn hybrid_loopback() -> Result<()> {
    main()
}
