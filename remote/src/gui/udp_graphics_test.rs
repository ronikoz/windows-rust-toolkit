//! Real encrypted loopback and native graphics decode. Only the server PDUs,
//! endpoint identity and established DVC are fixtures. No profiles or accounts.
use super::*;
use ironrdp_dvc::pdu::*;
use ironrdp_egfx::pdu::*;
use ironrdp_pdu::{
    encode_vec,
    geometry::ExclusiveRectangle,
    rdp::{
        headers::{BasicSecurityHeader, BasicSecurityHeaderFlags},
        multitransport::{MultitransportRequestPdu, RequestedProtocol},
    },
};
use ironrdp_rdpeudp_tokio::{accept_udp, TunnelConfig, UdpAcceptConfig};
use ironrdp_svc::SvcProcessor;
use rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};

#[test]
#[ignore = "requires WRT_TEST_OPENSSL, WRT_RDP_GFX=1 and hardware D3D11"]
fn encrypted_graphics_to_native_pixels() {
    encrypted(false);
}

#[test]
#[ignore = "requires OpenSSL and D3D11"]
fn encrypted_graphics_to_direct_texture() {
    encrypted(true);
}

fn encrypted(direct: bool) {
    let cpu_before = crate::avc::CPU_FRAMES.get();
    let size = if direct { 128 } else { 160 };
    let exe = std::path::PathBuf::from(std::env::var_os("WRT_TEST_OPENSSL").unwrap());
    assert!(exe.is_absolute());
    let output = std::process::Command::new(exe)
        .args([
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-nodes",
            "-subj",
            "/CN=localhost",
            "-days",
            "1",
            "-keyout",
            "-",
            "-out",
            "-",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let cert = CertificateDer::from_pem_slice(&output.stdout).unwrap();
    let key = PrivateKeyDer::from_pem_slice(&output.stdout).unwrap();
    let server = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(vec![cert.clone()], key)
    .unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let socket = rt
        .block_on(tokio::net::UdpSocket::bind("127.0.0.1:0"))
        .unwrap();
    let mut side = Hybrid::new(
        socket.local_addr().unwrap(),
        "localhost".into(),
        cert.as_ref().to_vec(),
    );
    let mut security_cookie = [0; 16];
    server
        .crypto_provider()
        .secure_random
        .fill(&mut security_cookie)
        .unwrap();
    let config = UdpAcceptConfig {
        tls_config: Arc::new(server),
        tunnel_config: TunnelConfig {
            request_id: 1,
            security_cookie,
        },
        connection_config: Default::default(),
        accept_timeout: Duration::from_secs(5),
    };
    let task = rt.spawn(accept_udp(socket, config));
    assert!(side.try_open(&MultitransportRequestPdu {
        security_header: BasicSecurityHeader {
            flags: BasicSecurityHeaderFlags::TRANSPORT_REQ
        },
        request_id: 1,
        requested_protocol: RequestedProtocol::UdpFecR,
        security_cookie
    }));
    let server = rt.block_on(task).unwrap().unwrap();
    let selected = CapabilitySet::V8_1 {
        flags: CapabilitiesV81Flags::AVC420_ENABLED,
    };
    let mut channels =
        DrdynvcClient::new().with_dynamic_channel(crate::egfx::pipeline(direct, true).unwrap());
    let create = DrdynvcServerPdu::Create(CreateRequestPdu::new(
        1,
        ironrdp_egfx::CHANNEL_NAME.to_owned(),
    ));
    assert!(!channels
        .process(&encode_vec(&create).unwrap())
        .unwrap()
        .is_empty());
    assert!(channels
        .get_dvc_mut::<ironrdp_egfx::client::GraphicsPipelineClient>()
        .is_some());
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
    side.attach(&mut stage).unwrap();
    let sync =
        DrdynvcServerPdu::SoftSyncRequest(SoftSyncRequestPdu::new(vec![SoftSyncChannelList::new(
            SoftSyncTunnelType::RELIABLE_UDP,
            vec![1],
        )]));
    stage
        .get_svc_processor_mut::<DrdynvcClient>()
        .unwrap()
        .process(&encode_vec(&sync).unwrap())
        .unwrap();
    assert!(stage.reliable_udp_dvc_tunnel_in_use());
    let mut image = DecodedImage::new(
        ironrdp_graphics::image_processing::PixelFormat::BgrA32,
        size,
        size,
    );
    let before = crate::avc::decoded_frames();
    let mut sent = 0u64;
    let rect = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 128,
        bottom: 128,
    };
    let mut pdus = vec![
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(&selected)),
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: size.into(),
            height: size.into(),
            monitors: vec![],
        }),
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 7,
            width: 128,
            height: 128,
            pixel_format: PixelFormat::XRgb,
        }),
        GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
            surface_id: 7,
            output_origin_x: if direct { 0 } else { 16 },
            output_origin_y: if direct { 0 } else { 8 },
        }),
    ];
    for (frame_id, data, channel) in [
        (1, crate::egfx::idr(81, 90, 240), 2),
        (2, crate::egfx::idr(41, 240, 110), 0),
    ] {
        let bitmap_data = encode_vec(&Avc420BitmapStream {
            rectangles: vec![rect.clone()],
            quant_qual_vals: vec![QuantQuality {
                quantization_parameter: 22,
                progressive: false,
                quality: 100,
            }],
            data: &data,
        })
        .unwrap();
        pdus.extend([
            GfxPdu::StartFrame(StartFramePdu {
                frame_id,
                timestamp: Timestamp {
                    milliseconds: 0,
                    seconds: 0,
                    minutes: 0,
                    hours: 0,
                },
            }),
            GfxPdu::WireToSurface1(WireToSurface1Pdu {
                surface_id: 7,
                codec_id: Codec1Type::Avc420,
                pixel_format: PixelFormat::XRgb,
                destination_rectangle: rect.clone(),
                bitmap_data,
            }),
            GfxPdu::EndFrame(EndFramePdu { frame_id }),
        ]);
        for pdu in pdus.drain(..) {
            let packet = ironrdp_graphics::zgfx::wrap_uncompressed(&encode_vec(&pdu).unwrap());
            sent += packet.len() as u64;
            let wire = encode_vec(&DrdynvcServerPdu::Data(DrdynvcDataPdu::Data(DataPdu::new(
                1, packet,
            ))))
            .unwrap();
            rt.block_on(async {
                tokio::time::timeout(Duration::from_secs(2), server.send(wire))
                    .await
                    .unwrap()
                    .unwrap()
            });
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while side.graphics_bytes() < sent {
            assert!(std::time::Instant::now() < deadline, "UDP graphics timeout");
            side.poll(&mut stage, &mut image).unwrap();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(sent, side.graphics_bytes());
        assert_eq!(crate::avc::decoded_frames() - before, u64::from(frame_id));
        if direct {
            assert_eq!(crate::avc::CPU_FRAMES.get(), cpu_before);
            let (w, h, texture) = crate::egfx::take_ready()
                .unwrap()
                .expect("missing direct texture");
            assert_eq!((w, h), (128, 128));
            assert!(image
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[..3] == [0; 3]));
            // Only this test reads the resulting texture to verify RGB.
            let rgba = crate::resident::readback(&texture, 128, 128).unwrap();
            assert!(rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[2 - channel] > 245 && p[channel] < 10 && p[1] < 10));
            continue;
        }
        for y in 8..136 {
            for x in 16..144 {
                let offset = (y * 160 + x) * 4;
                let pixel = &image.data()[offset..offset + 4];
                assert!(
                    pixel[channel] > 250 && pixel[2 - channel] < 4 && pixel[1] < 4,
                    "unexpected {pixel:?}"
                );
            }
        }
    }
    assert_eq!(crate::avc::decoded_frames() - before, 2);
    eprintln!(
        "verified {sent} graphics payload bytes over encrypted UDP, two hardware decoded frames"
    );
}
