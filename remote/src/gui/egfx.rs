//! ActiveStage finds this exact processor type and composites into DecodedImage.
//! Its default handler offers AVC444 only for YUV-capable decoders, AVC420
//! for RGB decoders and V8 when decoder creation or readiness fails.
use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};

struct Desktop;
impl GraphicsPipelineHandler for Desktop {}

fn enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value == Some(std::ffi::OsStr::new("1"))
}

pub(super) fn pipeline() -> Option<GraphicsPipelineClient> {
    pipeline_with(
        std::env::var_os("WRT_RDP_GFX").as_deref(),
        crate::avc::Decoder::create,
    )
}

fn pipeline_with(
    value: Option<&std::ffi::OsStr>,
    create: fn() -> Option<Box<dyn ironrdp_egfx::decode::H264Decoder>>,
) -> Option<GraphicsPipelineClient> {
    if !enabled(value) {
        return None;
    }
    // IronRDP filters AVC sets at channel open. With no decoder the default
    // handler retains V8 (software codecs), so keep the graphics DVC alive.
    let decoder = create();
    let has_avc = decoder.is_some();
    let client = GraphicsPipelineClient::new(Box::new(Desktop), decoder);
    Some(if has_avc {
        // Never share reference frames across independently encoded surfaces.
        client.with_h264_decoder_factory(Box::new(create))
    } else {
        client
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::{
        decode::{DecodedFrame, DecoderResult, H264Decoder},
        pdu::{CapabilitiesV81Flags, CapabilitySet, GfxPdu},
    };
    #[test]
    fn requires_explicit_opt_in() {
        assert!(pipeline_with(None, || panic!("unexpected decoder probe")).is_none());
        for value in ["", "true", "0", "01", "1 "] {
            assert!(!enabled(Some(value.as_ref())));
        }
        assert!(enabled(Some("1".as_ref())));
    }
    struct Rgb(bool);
    impl H264Decoder for Rgb {
        fn wait_until_ready(&mut self) -> bool {
            self.0
        }
        fn decode(&mut self, _: &[u8]) -> DecoderResult<DecodedFrame> {
            unreachable!()
        }
    }

    fn advertised(ready: bool) -> Vec<CapabilitySet> {
        let mut client = GraphicsPipelineClient::new(Box::new(Desktop), Some(Box::new(Rgb(ready))));
        let messages = client.start(1).unwrap();
        let bytes = ironrdp_pdu::encode_vec(messages[0].as_ref()).unwrap();
        let GfxPdu::CapabilitiesAdvertise(caps) = ironrdp_pdu::decode(&bytes).unwrap() else {
            panic!("missing advertisement")
        };
        assert!(caps.1.is_empty());
        caps.0
            .iter()
            .map(|c| c.parsed().unwrap().unwrap())
            .collect()
    }

    #[test]
    fn rgb_offers_avc420_and_v8_only() {
        assert!(matches!(advertised(true).as_slice(),
            [CapabilitySet::V8_1 { flags }, CapabilitySet::V8 { .. }]
            if flags.contains(CapabilitiesV81Flags::AVC420_ENABLED)));
    }

    #[test]
    fn unavailable_at_channel_open_offers_only_v8() {
        assert!(matches!(
            advertised(false).as_slice(),
            [CapabilitySet::V8 { .. }]
        ));
    }
}

#[cfg(all(test, windows))]
#[test]
#[ignore = "requires WRT_RDP_GFX=1 and D3D11 AVC hardware"]
fn synthetic_avc420_output() {
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::pdu::*;

    use ironrdp_pdu::{encode_vec, geometry::ExclusiveRectangle};

    let mut client = pipeline().expect("enable WRT_RDP_GFX=1 with a working native AVC decoder");
    let messages = client.start(1).unwrap();
    let bytes = encode_vec(messages[0].as_ref()).unwrap();
    let GfxPdu::CapabilitiesAdvertise(caps) = ironrdp_pdu::decode(&bytes).unwrap() else {
        panic!("missing capabilities")
    };
    let selected = caps
        .0
        .iter()
        .filter_map(|cap| cap.parsed().unwrap())
        .find(|cap| match cap {
            CapabilitySet::V8_1 { flags } => flags.contains(CapabilitiesV81Flags::AVC420_ENABLED),
            _ => false,
        })
        .expect("AVC420 not advertised");
    map_test_surface(&mut client, &selected);
    let rect = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 128,
        bottom: 128,
    };
    // Red then blue detects stale output and swapped color channels.
    for (frame_id, data, channel) in [(1, idr(81, 90, 240), 0), (2, idr(41, 240, 110), 2)] {
        send(
            &mut client,
            GfxPdu::StartFrame(StartFramePdu {
                frame_id,
                timestamp: Timestamp {
                    milliseconds: 0,
                    seconds: 0,
                    minutes: 0,
                    hours: 0,
                },
            }),
        );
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
        send(
            &mut client,
            GfxPdu::WireToSurface1(WireToSurface1Pdu {
                surface_id: 7,
                codec_id: Codec1Type::Avc420,
                pixel_format: PixelFormat::XRgb,
                destination_rectangle: rect.clone(),
                bitmap_data,
            }),
        );
        send(&mut client, GfxPdu::EndFrame(EndFramePdu { frame_id }));
        assert_eq!(client.dropped_updates(), 0);
        let updates = client.drain_output();
        assert_eq!(updates.len(), 1);
        let update = &updates[0];
        assert_eq!(
            update.region,
            ExclusiveRectangle {
                left: 16,
                top: 8,
                right: 144,
                bottom: 136
            }
        );
        assert_eq!(update.data.len(), 128 * 128 * 4);
        for (index, p) in update.data.as_chunks::<4>().0.iter().enumerate() {
            assert!(
                p[channel] > 250 && p[1] < 4 && p[2 - channel] < 4 && p[3] == 255,
                "frame {frame_id} pixel {index}: {p:?}"
            );
        }
    }
}

#[cfg(test)]
fn send(client: &mut GraphicsPipelineClient, pdu: ironrdp_egfx::pdu::GfxPdu) {
    use ironrdp_dvc::DvcProcessor;
    let wire = ironrdp_graphics::zgfx::wrap_uncompressed(&ironrdp_pdu::encode_vec(&pdu).unwrap());
    client.process(1, &wire).unwrap();
}

#[cfg(test)]
fn map_test_surface(
    client: &mut GraphicsPipelineClient,
    selected: &ironrdp_egfx::pdu::CapabilitySet,
) {
    use ironrdp_egfx::pdu::*;
    send(
        client,
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(selected)),
    );
    assert!(client.is_active());
    send(
        client,
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 160,
            height: 160,
            monitors: vec![],
        }),
    );
    assert_eq!(client.take_output_reset(), Some((160, 160)));
    send(
        client,
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 7,
            width: 128,
            height: 128,
            pixel_format: PixelFormat::XRgb,
        }),
    );
    send(
        client,
        GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
            surface_id: 7,
            output_origin_x: 16,
            output_origin_y: 8,
        }),
    );
}

#[cfg(test)]
#[test]
fn failed_decoder_creation_renders_v8_planar_frames() {
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::pdu::*;
    use ironrdp_graphics::rdp6::{BitmapStreamEncoder, RgbChannels};
    use ironrdp_pdu::geometry::ExclusiveRectangle;

    let mut client = pipeline_with(Some("1".as_ref()), || None).unwrap();
    let messages = client.start(1).unwrap();
    let bytes = ironrdp_pdu::encode_vec(messages[0].as_ref()).unwrap();
    let GfxPdu::CapabilitiesAdvertise(caps) = ironrdp_pdu::decode(&bytes).unwrap() else {
        panic!("missing capabilities")
    };
    assert!(caps.1.is_empty());
    assert_eq!(caps.0.len(), 1);
    let selected = caps.0[0].parsed().unwrap().unwrap();
    assert!(matches!(selected, CapabilitySet::V8 { .. }));
    map_test_surface(&mut client, &selected);
    assert!(!client.codec_capabilities().avc420 && !client.codec_capabilities().avc444);

    for (frame_id, rgb) in [(1, [220, 40, 10]), (2, [15, 60, 230])] {
        let mut bitmap_data = vec![0; 128 * 128 * 4];
        let len = BitmapStreamEncoder::new(128, 128)
            .encode_bitmap::<RgbChannels>(&rgb.repeat(128 * 128), &mut bitmap_data, true)
            .unwrap();
        bitmap_data.truncate(len);
        send(
            &mut client,
            GfxPdu::StartFrame(StartFramePdu {
                frame_id,
                timestamp: Timestamp {
                    milliseconds: 0,
                    seconds: 0,
                    minutes: 0,
                    hours: 0,
                },
            }),
        );
        send(
            &mut client,
            GfxPdu::WireToSurface1(WireToSurface1Pdu {
                surface_id: 7,
                codec_id: Codec1Type::Planar,
                pixel_format: PixelFormat::XRgb,
                destination_rectangle: ExclusiveRectangle {
                    left: 0,
                    top: 0,
                    right: 128,
                    bottom: 128,
                },
                bitmap_data,
            }),
        );
        send(&mut client, GfxPdu::EndFrame(EndFramePdu { frame_id }));
        assert_eq!(client.dropped_updates(), 0);
        let updates = client.drain_output();
        assert_eq!(updates.len(), 1);
        assert_eq!(
            updates[0].region,
            ExclusiveRectangle {
                left: 16,
                top: 8,
                right: 144,
                bottom: 136
            }
        );
        assert_eq!(updates[0].data.len(), 128 * 128 * 4);
        assert!(updates[0]
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [rgb[0], rgb[1], rgb[2], 255]));
    }
}

#[cfg(test)]
// Match avc::synthetic's baseline 128x128 Annex B IDR. Each I_PCM
// macroblock contains one luma plane and two subsampled chroma planes.
pub(crate) fn idr(y: u8, cb: u8, cr: u8) -> Vec<u8> {
    let mut bytes = vec![
        0, 0, 0, 1, 103, 66, 192, 30, 244, 16, 35, 32, 0, 0, 0, 1, 104, 206, 60, 128, 0, 0, 0, 1,
        101, 184, 64, 160, 208,
    ];
    for block in 0..64 {
        if block != 0 {
            bytes.extend([13, 0]);
        }
        bytes.extend([y; 256]);
        bytes.extend([cb; 64]);
        bytes.extend([cr; 64]);
    }
    bytes.push(128);
    bytes
}
