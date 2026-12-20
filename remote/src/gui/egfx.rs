//! ActiveStage finds this exact processor type and composites into DecodedImage.
//! Its default handler offers AVC444 only for YUV-capable decoders, AVC420
//! for RGB decoders and V8 when readiness fails at channel open.
use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};

struct Desktop;
impl GraphicsPipelineHandler for Desktop {}

fn enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value == Some(std::ffi::OsStr::new("1"))
}

pub(super) fn pipeline() -> Option<GraphicsPipelineClient> {
    use crate::avc::Decoder;
    if !enabled(std::env::var_os("WRT_RDP_GFX").as_deref()) {
        return None;
    }
    // Never share reference frames across independently encoded surfaces.
    Some(
        GraphicsPipelineClient::new(Box::new(Desktop), Some(Decoder::create()?))
            .with_h264_decoder_factory(Box::new(Decoder::create)),
    )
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
        assert!(!enabled(None));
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
    use ironrdp_graphics::zgfx::wrap_uncompressed;
    use ironrdp_pdu::{encode_vec, geometry::ExclusiveRectangle};

    // Match avc::synthetic's baseline 128x128 Annex B IDR. Each I_PCM
    // macroblock contains one luma plane and two subsampled chroma planes.
    fn idr(y: u8, cb: u8, cr: u8) -> Vec<u8> {
        let mut bytes = vec![
            0, 0, 0, 1, 103, 66, 192, 30, 244, 16, 35, 32, 0, 0, 0, 1, 104, 206, 60, 128, 0, 0, 0,
            1, 101, 184, 64, 160, 208,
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

    fn send(client: &mut GraphicsPipelineClient, pdu: GfxPdu) {
        let wire = wrap_uncompressed(&encode_vec(&pdu).unwrap());
        client.process(1, &wire).unwrap();
    }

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
    send(
        &mut client,
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(&selected)),
    );
    assert!(client.is_active());
    send(
        &mut client,
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 160,
            height: 160,
            monitors: vec![],
        }),
    );
    assert_eq!(client.take_output_reset(), Some((160, 160)));
    send(
        &mut client,
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 7,
            width: 128,
            height: 128,
            pixel_format: PixelFormat::XRgb,
        }),
    );
    send(
        &mut client,
        GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
            surface_id: 7,
            output_origin_x: 16,
            output_origin_y: 8,
        }),
    );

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
