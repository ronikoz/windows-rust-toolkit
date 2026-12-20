//! ActiveStage finds this exact processor type and composites into DecodedImage.
//! Its default handler offers AVC444 only for YUV-capable decoders, AVC420
//! for RGB decoders and V8 when decoder creation or readiness fails.
use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};

struct Desktop;
impl GraphicsPipelineHandler for Desktop {}

use crate::avc::{Decoder, Texture};
use ironrdp_egfx::decode::{DecodedFrame, DecoderResult, H264Decoder};
use ironrdp_pdu::geometry::ExclusiveRectangle;
use std::sync::{Arc, Mutex};
type Frame = (u16, u16, Texture);
#[derive(Default)]
struct Output {
    active: bool,
    failed: bool,
    ready: Option<Frame>,
    reset: bool,
}
// Each RDP worker processes both DVC routes synchronously on its own thread.
// One latest completed frame, no stream of textures when the UI is busy.
thread_local! {
    static OUTPUT:std::cell::RefCell<Output>=Default::default();
}
pub fn active() -> bool {
    OUTPUT.with_borrow(|o| o.active)
}
pub fn take_reset() -> bool {
    OUTPUT.with_borrow_mut(|o| std::mem::take(&mut o.reset))
}
pub fn take_ready() -> Result<Option<Frame>, &'static str> {
    OUTPUT.with_borrow_mut(|o| {
        if o.failed {
            Err("Direct GPU failed. Reconnect with Auto GPU.")
        } else {
            Ok(o.ready.take())
        }
    })
}
struct Shared(Arc<Mutex<Decoder>>);
impl H264Decoder for Shared {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        self.0
            .lock()
            .map_err(|_| ironrdp_egfx::decode::DecoderError::msg("AVC worker unavailable"))?
            .decode(data)
    }
    fn reset(&mut self) {
        if let Ok(mut d) = self.0.lock() {
            d.reset();
        }
    }
}
struct Direct {
    worker: Arc<Mutex<Decoder>>,
    pending: Option<Frame>,
    previous: Option<Texture>,
    compatible: bool,
}
impl GraphicsPipelineHandler for Direct {
    fn direct_enabled(&self) -> bool {
        self.compatible
    }
    fn on_direct_reset(&mut self) {
        self.previous = None;
        self.pending = None;
        // ResetGraphics changes the output, not the AVC reference stream.
        // Shared::reset runs when IronRDP retires the encoded surface.
        OUTPUT.with_borrow_mut(|o| {
            o.ready = None;
            o.reset = o.active;
        });
    }
    fn on_direct_avc420(
        &mut self,
        _id: u16,
        data: &[u8],
        width: u32,
        height: u32,
        dest: &ExclusiveRectangle,
        regions: &[ExclusiveRectangle],
    ) -> bool {
        if !self.compatible {
            return false;
        }
        // With no region list the AVC image starts at the destination origin.
        // Explicit region coordinates are absolute in the decoded desktop.
        let (dw, dh) = if regions.is_empty() {
            (
                u32::from(dest.right.saturating_sub(dest.left)),
                u32::from(dest.bottom.saturating_sub(dest.top)),
            )
        } else {
            (width, height)
        };
        let texture = self
            .worker
            .lock()
            .ok()
            .and_then(|mut d| d.texture(data, dw, dh).ok())
            .and_then(|decoded| {
                crate::compose::compose(
                    self.previous.as_ref(),
                    &decoded,
                    width,
                    height,
                    dest,
                    regions,
                )
                .ok()
            });
        OUTPUT.with_borrow_mut(|o| {
            o.active = true;
            if let Some(t) = texture {
                // Keep the most recent composition even if the UI skips a frame.
                self.previous = Some(t.clone());
                self.pending = Some((width as u16, height as u16, t));
            } else {
                o.failed = true;
            }
        });
        true
    }
    fn on_frame_complete(&mut self, _id: u32) {
        if let Some(frame) = self.pending.take() {
            OUTPUT.with_borrow_mut(|o| o.ready = Some(frame));
        }
    }
    fn on_close(&mut self) {
        if active() {
            OUTPUT.with_borrow_mut(|o| o.failed = true);
        }
    }
    fn on_bitmap_updated(&mut self, _update: &ironrdp_egfx::client::BitmapUpdate) {
        self.compatible = false;
    }
}

pub(super) fn pipeline(direct: bool, gpu_color: bool) -> Option<GraphicsPipelineClient> {
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    let create =
        move || Decoder::configured(gpu_color).map(|d| Box::new(d) as Box<dyn H264Decoder>);
    if direct {
        let worker = Arc::new(Mutex::new(Decoder::configured(true)?));
        let handler = Direct {
            worker: worker.clone(),
            pending: None,
            previous: None,
            compatible: true,
        };
        return Some(
            GraphicsPipelineClient::new(Box::new(handler), Some(Box::new(Shared(worker))))
                .with_h264_decoder_factory(Box::new(create)),
        );
    }
    pipeline_with(create)
}

fn pipeline_with(
    create: impl Fn() -> Option<Box<dyn H264Decoder>> + Send + 'static,
) -> Option<GraphicsPipelineClient> {
    let decoder = create();
    let has_avc = decoder.is_some();
    let client = GraphicsPipelineClient::new(Box::new(Desktop), decoder);
    Some(if has_avc {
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

    let mut client =
        pipeline(false, true).expect("enable WRT_RDP_GFX=1 with a working native AVC decoder");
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

    let mut client = pipeline_with(|| None).unwrap();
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

#[test]
#[ignore = "requires WRT_TEST_AVC and hardware D3D11"]
fn direct_desktop() {
    use ironrdp_egfx::pdu::*;
    use ironrdp_pdu::{encode_vec, geometry::ExclusiveRectangle};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let mut client = pipeline(true, true).unwrap();
    setup_full(&mut client);
    let (bytes, starts) = crate::avc::clip();
    let cpu = crate::avc::CPU_FRAMES.get();
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            std::ptr::null(),
            WS_POPUP,
            0,
            0,
            1920,
            1080,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        )
    };
    assert!(!hwnd.is_null());
    let renderer = crate::gpu::Renderer::default();
    let rect = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    for (offset, kind, update) in [
        (0, "full", rect.clone()),
        (
            300,
            "partial",
            ExclusiveRectangle {
                left: 320,
                top: 180,
                right: 1600,
                bottom: 900,
            },
        ),
    ] {
        let mut times = Vec::new();
        for (i, span) in starts.windows(2).enumerate() {
            let now = std::time::Instant::now();
            let frame_id = offset + i as u32 + 1;
            let data = &bytes[span[0]..span[1]];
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
                rectangles: vec![update.clone()],
                quant_qual_vals: vec![QuantQuality {
                    quantization_parameter: 22,
                    progressive: false,
                    quality: 100,
                }],
                data,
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

            assert!(client.drain_output().is_empty());
            let (w, h, t) = take_ready().unwrap().expect("missing direct picture");
            assert_eq!((w, h), (1920, 1080));
            assert!(unsafe {
                renderer.present_direct(hwnd, (1920, 1080), &t, "test".into(), |_| {
                    windows_sys::Win32::Foundation::RECT {
                        left: 0,
                        top: 0,
                        right: 1920,
                        bottom: 1080,
                    }
                })
            });
            times.push(now.elapsed());
        }
        assert_eq!(cpu, crate::avc::CPU_FRAMES.get());
        times.sort_unstable();
        eprintln!(
            "300 EGFX {kind} direct submissions p50 {:?}, p95 {:?}, over 16.67ms {}",
            times[149],
            times[284],
            times.iter().filter(|t| t.as_micros() > 16667).count()
        );
    }
    // Keep the same channel, hidden pane and presenter for both new desktops.
    let small = idr(81, 90, 240);
    for (frame_id, width, height, data) in [
        (601, 128u16, 128u16, small.as_slice()),
        (602, 1920, 1080, &bytes[starts[0]..starts[1]]),
    ] {
        send(
            &mut client,
            GfxPdu::DeleteSurface(DeleteSurfacePdu { surface_id: 7 }),
        );
        send(
            &mut client,
            GfxPdu::ResetGraphics(ResetGraphicsPdu {
                width: width.into(),
                height: height.into(),
                monitors: vec![],
            }),
        );
        assert_eq!(client.take_output_reset(), Some((width, height)));
        send(
            &mut client,
            GfxPdu::CreateSurface(CreateSurfacePdu {
                surface_id: 7,
                width,
                height,
                pixel_format: PixelFormat::XRgb,
            }),
        );
        send(
            &mut client,
            GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
                surface_id: 7,
                output_origin_x: 0,
                output_origin_y: 0,
            }),
        );
        assert!(take_reset());
        assert!(take_ready().unwrap().is_none());
        let rect = ExclusiveRectangle {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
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
            data,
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

        assert!(client.drain_output().is_empty());

        let (w, h, t) = take_ready().unwrap().unwrap();
        assert_eq!((w, h), (width, height));
        assert!(unsafe {
            renderer.present_direct(hwnd, (1920, 1080), &t, format!("{width}x{height}"), |_| {
                windows_sys::Win32::Foundation::RECT {
                    left: 0,
                    top: 0,
                    right: 1920,
                    bottom: 1080,
                }
            })
        });
    }
    assert_eq!(cpu, crate::avc::CPU_FRAMES.get());
    drop(renderer);
    unsafe {
        DestroyWindow(hwnd);
    }
}

#[cfg(test)]
fn setup_full(client: &mut GraphicsPipelineClient) {
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::pdu::*;
    use ironrdp_pdu::encode_vec;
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
        client,
        GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(&selected)),
    );
    assert!(client.is_active());
    send(
        client,
        GfxPdu::ResetGraphics(ResetGraphicsPdu {
            width: 1920,
            height: 1080,
            monitors: vec![],
        }),
    );
    assert_eq!(client.take_output_reset(), Some((1920, 1080)));
    send(
        client,
        GfxPdu::CreateSurface(CreateSurfacePdu {
            surface_id: 7,
            width: 1920,
            height: 1080,
            pixel_format: PixelFormat::XRgb,
        }),
    );
    send(
        client,
        GfxPdu::MapSurfaceToOutput(MapSurfaceToOutputPdu {
            surface_id: 7,
            output_origin_x: 0,
            output_origin_y: 0,
        }),
    );
}

#[test]
fn partial_regions_allowed_after_direct_commit() {
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::pdu::*;
    use ironrdp_pdu::{encode_vec, geometry::ExclusiveRectangle};
    struct Probe;
    impl GraphicsPipelineHandler for Probe {
        fn direct_enabled(&self) -> bool {
            true
        }
        fn on_direct_avc420(
            &mut self,
            _id: u16,
            _data: &[u8],
            _w: u32,
            _h: u32,
            _dest: &ExclusiveRectangle,
            _regions: &[ExclusiveRectangle],
        ) -> bool {
            true
        }
    }
    impl H264Decoder for Probe {
        fn decode(&mut self, _: &[u8]) -> DecoderResult<DecodedFrame> {
            panic!("unexpected CPU decode")
        }
    }
    let mut client = GraphicsPipelineClient::new(Box::new(Probe), Some(Box::new(Probe)));
    setup_full(&mut client);
    let rect = |left, right| ExclusiveRectangle {
        left,
        right,
        top: 0,
        bottom: 1080,
    };
    for (frame_id, end) in [(1, 960), (2, 959)] {
        send(
            &mut client,
            GfxPdu::StartFrame(StartFramePdu {
                frame_id,
                timestamp: Timestamp {
                    hours: 0,
                    minutes: 0,
                    seconds: 0,
                    milliseconds: 0,
                },
            }),
        );
        let stream = Avc420BitmapStream {
            rectangles: vec![rect(0, end), rect(960, 1920)],
            quant_qual_vals: (0..2)
                .map(|_| QuantQuality {
                    quantization_parameter: 22,
                    progressive: false,
                    quality: 100,
                })
                .collect(),
            data: &[1],
        };
        let pdu = GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id: 7,
            codec_id: Codec1Type::Avc420,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: rect(0, 1920),
            bitmap_data: encode_vec(&stream).unwrap(),
        });
        let wire = ironrdp_graphics::zgfx::wrap_uncompressed(&encode_vec(&pdu).unwrap());
        client.process(1, &wire).unwrap();
        send(&mut client, GfxPdu::EndFrame(EndFramePdu { frame_id }));
        assert!(client.drain_output().is_empty());
    }
}
