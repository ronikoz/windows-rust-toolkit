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
    let mut deliver = |stage: &mut ActiveStage, image: &mut DecodedImage, pdus: Vec<GfxPdu>| {
        for pdu in pdus {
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
        let mut cpu_update = false;
        while side.graphics_bytes() < sent {
            assert!(std::time::Instant::now() < deadline, "UDP graphics timeout");
            let outputs = side.poll(stage, image).unwrap();
            for output in outputs {
                match output {
                    ActiveStageOutput::GraphicsUpdate(_) => {
                        assert!(
                            !direct || !crate::egfx::active(),
                            "mixed CPU update during direct presentation at {} bytes",
                            side.graphics_bytes()
                        );
                        cpu_update = true;
                    }
                    ActiveStageOutput::Terminate(_)
                    | ActiveStageOutput::DeactivateAll
                    | ActiveStageOutput::ServerRedirection(_) => {
                        panic!("graphics session interrupted")
                    }
                    _ => {}
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(sent, side.graphics_bytes());
        assert!(stage.reliable_udp_dvc_tunnel_in_use());
        assert_eq!(
            stage.dvc_tunnel_for_channel(1),
            Some(SoftSyncTunnelType::RELIABLE_UDP)
        );
        cpu_update
    };
    deliver(
        &mut stage,
        &mut image,
        vec![
            GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(&selected)),
            reset(size, size),
        ],
    );
    let frames: u32 = if direct { 11 } else { 2 };
    let mut surface_id = 7;
    let (mut width, mut height) = (128, 128);
    let mut expected = vec![RED; 128 * 128];
    for frame_id in 1..=frames {
        if frame_id == 4 {
            // Frame 3 was deliberately left unread. Reset must invalidate it
            // before any new frame can overwrite the stale ready slot.
            (width, height) = (160, 144);
            deliver(&mut stage, &mut image, vec![reset(width, height)]);
            assert!(
                crate::egfx::take_ready().unwrap().is_none(),
                "pre-reset texture survived reset"
            );
            deliver(
                &mut stage,
                &mut image,
                vec![GfxPdu::DeleteSurface(DeleteSurfacePdu { surface_id })],
            );
            surface_id = 8;
            expected = vec![RED; usize::from(width) * usize::from(height)];
        }
        if matches!(frame_id, 1 | 4) {
            deliver(
                &mut stage,
                &mut image,
                vec![
                    GfxPdu::CreateSurface(CreateSurfacePdu {
                        surface_id,
                        width,
                        height,
                        pixel_format: PixelFormat::XRgb,
                    }),
                    GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
                        surface_id,
                        output_origin_x: if direct { 0 } else { 16 },
                        output_origin_y: if direct { 0 } else { 8 },
                    }),
                ],
            );
        }
        if frame_id == 10 {
            // Frame 9 was verified blue after SolidFill fallback. Restart on a
            // full red IDR without resetting the surface, DVC or UDP tunnel.
            assert!(crate::egfx::active());
            assert!(crate::egfx::take_ready().unwrap().is_none());
            crate::egfx::lose_device_for_test();
        }
        let full = rect(0, 0, width, height);
        let dest = match frame_id {
            2 if direct => rect(32, 16, 96, 80),
            5 => rect(112, 96, 160, 144),
            6 => rect(16, 8, 144, 136),
            7 => rect(8, 8, 40, 40),
            8 => rect(56, 48, 104, 96),
            // Only this blue patch may change on the recovered red texture.
            11 => rect(32, 32, 96, 80),
            _ => full.clone(),
        };
        let color = if matches!(frame_id, 2 | 5 | 7..=9 | 11) {
            BLUE
        } else {
            RED
        };
        let (data, rectangles) = if frame_id == 6 {
            // Empty region list copies from (0,0) of a destination-sized IDR.
            (crate::egfx::idr(81, 90, 240), vec![])
        } else if direct {
            // Nonempty regions use absolute coordinates in BOTH textures.
            // Uniform chroma avoids sampling a color boundary at the dirty edge.
            (surface_idr(width, height, color), vec![dest.clone()])
        } else {
            let [y, cb, cr] = color;
            (crate::egfx::idr(y, cb, cr), vec![full])
        };
        let bitmap_data = encode_vec(&Avc420BitmapStream {
            quant_qual_vals: rectangles
                .iter()
                .map(|_| QuantQuality {
                    quantization_parameter: 22,
                    progressive: false,
                    quality: 100,
                })
                .collect(),
            rectangles,
            data: &data,
        })
        .unwrap();
        let wire = GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id,
            codec_id: Codec1Type::Avc420,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: dest.clone(),
            bitmap_data,
        });
        let mut pdus = vec![
            GfxPdu::StartFrame(StartFramePdu {
                frame_id,
                timestamp: Timestamp {
                    milliseconds: 0,
                    seconds: 0,
                    minutes: 0,
                    hours: 0,
                },
            }),
            wire,
        ];
        // Keep frame 7 queued and frame 8 pending. The fill crosses the edge
        // of the new blue patch, so fallback needs the latest composition.
        let fill = rect(80, 64, 128, 112);
        if frame_id == 8 {
            assert!(crate::egfx::active());
            assert!(!crate::egfx::take_fallback());
            pdus.push(GfxPdu::SolidFill(SolidFillPdu {
                surface_id,
                fill_pixel: Color {
                    b: 0,
                    g: 255,
                    r: 0,
                    xa: 255,
                },
                rectangles: vec![fill.clone()],
            }));
        }
        pdus.push(GfxPdu::EndFrame(EndFramePdu { frame_id }));
        let cpu_update = deliver(&mut stage, &mut image, pdus);
        assert_eq!(crate::avc::decoded_frames() - before, u64::from(frame_id));
        if direct {
            assert_eq!(crate::avc::CPU_FRAMES.get(), cpu_before);
            for y in dest.top..dest.bottom {
                for x in dest.left..dest.right {
                    expected[usize::from(y * width + x)] = color;
                }
            }
            if frame_id == 8 {
                assert!(cpu_update, "SolidFill produced no CPU graphics update");
                assert!(!crate::egfx::active());
                assert!(crate::egfx::take_fallback(), "missing fallback event");
                assert!(!crate::egfx::take_fallback(), "duplicate fallback event");
                assert!(
                    crate::egfx::take_ready().unwrap().is_none(),
                    "stale direct frame"
                );
                assert_eq!((image.width(), image.height()), (width, height));
                check_fallback(&image, &expected, &fill);
                continue;
            }
            assert!(crate::egfx::active(), "frame {frame_id} was not direct");
            assert!(
                !crate::egfx::take_fallback(),
                "unexpected fallback on frame {frame_id}"
            );
            assert!(!cpu_update);
            if frame_id < 8 {
                assert!(image
                    .data()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| p[..3] == [0; 3]));
            }
            if matches!(frame_id, 3 | 7) {
                continue;
            }
            let (w, h, texture) = crate::egfx::take_ready()
                .unwrap()
                .expect("missing direct texture");
            assert_eq!((w, h), (width, height));
            let rgba = crate::resident::readback(&texture, w.into(), h.into()).unwrap();
            assert_eq!(rgba.len(), expected.len() * 4);
            for (i, (pixel, &target)) in rgba.as_chunks::<4>().0.iter().zip(&expected).enumerate() {
                let channel = if target == RED { 0 } else { 2 };
                assert!(
                    pixel[channel] > 245 && pixel[2 - channel] < 10 && pixel[1] < 10,
                    "frame {frame_id} at ({}, {}) expected YCbCr {target:?}, got RGBA {pixel:?}",
                    i % usize::from(w),
                    i / usize::from(w)
                );
            }
            continue;
        }
        let channel = if color == RED { 2 } else { 0 };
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
    assert_eq!(crate::avc::decoded_frames() - before, u64::from(frames));
    eprintln!("verified {sent} graphics payload bytes over encrypted UDP, {frames} hardware decoded frames");
}

// CPU image is BGRA. Check every pixel, including both partial frames,
// the remnant of frame 5 at the far edge, and untouched red background.
fn check_fallback(image: &DecodedImage, expected: &[[u8; 3]], fill: &ExclusiveRectangle) {
    for y in 0..image.height() {
        for x in 0..image.width() {
            let offset = usize::from(y) * image.stride() + usize::from(x) * 4;
            let pixel = &image.data()[offset..offset + 3];
            let channel =
                if (fill.left..fill.right).contains(&x) && (fill.top..fill.bottom).contains(&y) {
                    1
                } else if expected[usize::from(y * image.width() + x)] == RED {
                    2
                } else {
                    0
                };
            assert!(
                pixel
                    .iter()
                    .enumerate()
                    .all(|(i, &v)| if i == channel { v > 245 } else { v < 10 }),
                "fallback ({x},{y}) expected BGR channel {channel}, got {pixel:?}"
            );
        }
    }
}

const RED: [u8; 3] = [81, 90, 240];
const BLUE: [u8; 3] = [41, 240, 110];

fn rect(left: u16, top: u16, right: u16, bottom: u16) -> ExclusiveRectangle {
    ExclusiveRectangle {
        left,
        top,
        right,
        bottom,
    }
}

fn reset(width: u16, height: u16) -> GfxPdu {
    GfxPdu::ResetGraphics(ResetGraphicsPdu {
        width: width.into(),
        height: height.into(),
        monitors: vec![],
    })
}

// Baseline Annex B I_PCM. The two SPS dimensions use equal-length Exp-Golomb
// codes for 8x8 and 10x9 macroblock grids. Keep PPS and slice headers unchanged.
fn surface_idr(width: u16, height: u16, [y, cb, cr]: [u8; 3]) -> Vec<u8> {
    let mut bytes = crate::egfx::idr(y, cb, cr);
    if (width, height) == (128, 128) {
        return bytes;
    }
    assert_eq!((width, height), (160, 144));
    assert_eq!(&bytes[9..11], &[0x10, 0x23]);
    bytes[9..11].copy_from_slice(&[0x14, 0x27]);
    assert_eq!(bytes.pop(), Some(128)); // rbsp_trailing_bits
                                        // Repeat 26 complete I_PCM macroblocks, including each mb_type and padding.
    let block_bytes = 2 + 256 + 64 + 64;
    bytes.extend_from_within(bytes.len() - 26 * block_bytes..);
    bytes.push(128);
    bytes
}
