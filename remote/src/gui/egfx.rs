//! ActiveStage finds this exact processor type and composites into DecodedImage.
//! Its default handler offers AVC444 only for YUV-capable decoders, AVC420
//! for RGB decoders and V8 when decoder creation or readiness fails.
use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};

struct Desktop;
impl GraphicsPipelineHandler for Desktop {
    fn take_decoder_reset(&mut self) -> bool {
        take_decoder_reset()
    }

    #[cfg(any(debug_assertions, test))]
    fn on_bitmap_updated(&mut self, update: &ironrdp_egfx::client::BitmapUpdate) {
        note_codec(update.codec_id);
    }

    #[cfg(any(debug_assertions, test))]
    fn on_frame_complete(&mut self, _id: u32) {
        OUTPUT.with_borrow_mut(|o| o.lab.finish_frame());
    }

    #[cfg(any(debug_assertions, test))]
    fn on_reset_graphics(&mut self, _width: u32, _height: u32) {
        OUTPUT.with_borrow_mut(|o| o.lab.current = Default::default());
    }
}

use crate::avc::{Decoder, Picture, Texture};
use ironrdp_egfx::decode::{DecodedFrame, DecoderResult, H264Decoder};
use ironrdp_pdu::geometry::ExclusiveRectangle;
use std::sync::{Arc, Mutex};
type Frame = (u16, u16, Texture);
#[derive(Default)]
struct Output {
    direct_pictures: u64,
    reset_pending: bool,
    decoder_resets: u8,
    active: bool,
    failed: bool,
    recovery: Option<Refresh>,
    #[cfg(any(debug_assertions, test))]
    lab: Lab,
    #[cfg(test)]
    inject_loss: bool,
    ready: Option<Frame>,
    reset: bool,
    fallback: bool,
    fallback_damage: bool,
    legacy: Option<LegacyUpdate>,
}
// Each RDP worker processes both DVC routes synchronously on its own thread.
// One latest completed frame, no stream of textures when the UI is busy.
thread_local! {
    static OUTPUT:std::cell::RefCell<Output>=Default::default();
}
/// Per RDP worker, reset on pipeline creation. Direct pictures count completed
/// textures handed to the ready slot, not wire updates or monitor refreshes.
pub fn diagnostics() -> (u64, u64, u64) {
    let (restarts, failures) = crate::avc::diagnostics();
    (
        OUTPUT.with_borrow(|o| o.direct_pictures),
        restarts,
        failures,
    )
}

/// Per-pipeline counts, read on the RDP worker. No frame or session data.
#[cfg(any(debug_assertions, test))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LabCounters {
    // EGFX frames observed via direct input or CPU bitmap callbacks. A frame
    // containing both codecs contributes once to each, irrespective of tiles.
    pub avc420_frames: u64,
    pub avc444_frames: u64,
    pub submissions: u64,
    pub direct_frames: u64,
    pub decoder_restarts: u64,
    pub failures: u64,
    pub injected: u64,
    pub suppressed: u64,
    pub refresh_requests: u64,
    pub recovered: u64,
}

#[cfg(any(debug_assertions, test))]
#[derive(Default)]
struct Lab {
    at: Option<u64>,
    counts: LabCounters,
    current: FrameCodecs,
}

#[cfg(any(debug_assertions, test))]
#[derive(Default)]
struct FrameCodecs {
    avc420: bool,
    avc444: bool,
}

#[cfg(any(debug_assertions, test))]
fn note_codec(codec: ironrdp_egfx::pdu::Codec1Type) {
    use ironrdp_egfx::pdu::Codec1Type;
    OUTPUT.with_borrow_mut(|o| match codec {
        Codec1Type::Avc420 => o.lab.current.avc420 = true,
        Codec1Type::Avc444 | Codec1Type::Avc444v2 => o.lab.current.avc444 = true,
        _ => (),
    });
}

#[cfg(any(debug_assertions, test))]
impl Lab {
    fn finish_frame(&mut self) {
        let frame = std::mem::take(&mut self.current);
        let c = &mut self.counts;
        c.avc420_frames = c.avc420_frames.saturating_add(u64::from(frame.avc420));
        c.avc444_frames = c.avc444_frames.saturating_add(u64::from(frame.avc444));
    }

    fn parse(value: &str) -> Option<u64> {
        if value.len() > 20 || !value.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        value.parse().ok().filter(|&n| n != 0)
    }

    fn advance(&mut self, forced: bool) -> bool {
        let c = &mut self.counts;
        c.submissions = c.submissions.saturating_add(1);
        if !forced && self.at != Some(c.submissions) {
            return false;
        }
        self.at = None;
        c.injected = c.injected.saturating_add(1);
        true
    }
}

#[cfg(any(debug_assertions, test))]
pub fn lab_counters() -> LabCounters {
    let (direct_frames, decoder_restarts, failures) = diagnostics();
    LabCounters {
        direct_frames,
        decoder_restarts,
        failures,
        ..OUTPUT.with_borrow(|o| o.lab.counts)
    }
}

#[cfg(any(debug_assertions, test))]
pub(super) fn lab_loss_due() -> bool {
    OUTPUT.with_borrow_mut(|o| {
        #[cfg(test)]
        let forced = std::mem::take(&mut o.inject_loss);
        #[cfg(not(test))]
        let forced = false;
        o.lab.advance(forced)
    })
}

// A compatibility decoder with no replay anchor can stall indefinitely.
// Limit renegotiation even when a peer repeatedly sends unusable pictures.
pub(super) fn missing_reference() {
    OUTPUT.with_borrow_mut(|o| {
        if !o.active && o.decoder_resets < 2 {
            o.reset_pending = true;
        }
    });
}
fn take_decoder_reset() -> bool {
    OUTPUT.with_borrow_mut(|o| {
        if std::mem::take(&mut o.reset_pending) && !o.active {
            o.decoder_resets += 1;
            return true;
        }
        false
    })
}
#[test]
fn missing_reference_reset_is_per_pipeline_and_bounded() {
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    for attempt in 0..4 {
        missing_reference();
        missing_reference();
        assert_eq!(take_decoder_reset(), attempt < 2);
        assert!(!take_decoder_reset());
    }
    OUTPUT.with_borrow_mut(|o| {
        *o = Output {
            active: true,
            ..Default::default()
        }
    });
    missing_reference();
    assert!(!take_decoder_reset());
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
}

// Bound redraw requests even if every subsequent update is unusable.
struct Refresh {
    next: std::time::Instant,
    remaining: u8,
}
impl Refresh {
    fn due(&mut self, now: std::time::Instant) -> bool {
        if self.remaining == 0 || now < self.next {
            return false;
        }
        self.remaining -= 1;
        self.next = now + std::time::Duration::from_secs(2);
        true
    }
}
fn lost_baseline() {
    OUTPUT.with_borrow_mut(|o| {
        o.ready = None;
        if o.recovery.is_none() {
            o.reset = true;
            o.recovery = Some(Refresh {
                next: std::time::Instant::now(),
                remaining: 3,
            });
        }
    })
}
pub fn refresh_due() -> bool {
    OUTPUT.with_borrow_mut(|o| {
        let due = o
            .recovery
            .as_mut()
            .is_some_and(|r| r.due(std::time::Instant::now()));
        #[cfg(any(debug_assertions, test))]
        if due {
            let c = &mut o.lab.counts;
            c.refresh_requests = c.refresh_requests.saturating_add(1);
        }
        due
    })
}
#[cfg(test)]
pub(crate) fn lose_device_for_test() {
    OUTPUT.with_borrow_mut(|o| o.inject_loss = true);
}
#[test]
fn lab_loss_is_one_based_bounded_and_once() {
    for invalid in ["", "0", "-1", "+1", " 2", "1.2", "18446744073709551616"] {
        assert_eq!(Lab::parse(invalid), None);
    }
    let mut lab = Lab {
        at: Lab::parse("2"),
        ..Default::default()
    };
    assert!(!lab.advance(false));
    assert!(lab.advance(false));
    assert!(!lab.advance(false));
    assert_eq!(lab.counts.submissions, 3);
    assert_eq!(lab.counts.injected, 1);
}

#[test]
fn codec_frames_deduplicate_regions_views_and_fallback() {
    use ironrdp_egfx::pdu::Codec1Type::*;
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    let mut desktop = Desktop;
    for codec in [Avc420, Avc420, Avc444, Avc444v2, Planar] {
        note_codec(codec);
    }
    desktop.on_frame_complete(1);
    desktop.on_frame_complete(2);
    note_codec(Avc420);
    desktop.on_reset_graphics(128, 128);
    desktop.on_frame_complete(3);
    let c = lab_counters();
    assert_eq!(
        (c.avc420_frames, c.avc444_frames, c.direct_frames),
        (1, 1, 0)
    );
}

#[test]
fn redraw_requests_are_bounded_and_spaced() {
    let t = std::time::Instant::now();
    let mut r = Refresh {
        next: t,
        remaining: 3,
    };
    for i in 0..4 {
        let now = t + std::time::Duration::from_secs(i * 2);
        assert_eq!(r.due(now), i < 3);
        assert!(!r.due(now));
    }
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
// A classic bitmap can arrive outside the graphics DVC. Preserve only
// its exact changed rectangles, since the CPU desktop can otherwise be stale.
struct LegacyUpdate {
    size: (u16, u16),
    pixels: Vec<u8>,
    regions: Vec<ironrdp_pdu::geometry::InclusiveRectangle>,
}
impl LegacyUpdate {
    fn merge(self, w: u16, h: u16, rgba: &mut [u8]) -> Option<()> {
        let pitch = usize::from(w) * 4;
        if self.size != (w, h)
            || self.pixels.len() != pitch * usize::from(h)
            || rgba.len() != self.pixels.len()
            || self.regions.is_empty()
            || self.regions.len() > 4096
        {
            return None;
        }
        let mut budget = rgba.len() * 4;
        for r in self.regions {
            if r.left > r.right || r.right >= w || r.top > r.bottom || r.bottom >= h {
                return None;
            }
            let row = usize::from(r.right - r.left + 1) * 4;
            budget = budget.checked_sub(row * usize::from(r.bottom - r.top + 1))?;
            for y in r.top..=r.bottom {
                let i = usize::from(y) * pitch + usize::from(r.left) * 4;
                for (dst, src) in rgba[i..i + row]
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(self.pixels[i..i + row].as_chunks::<4>().0)
                {
                    *dst = [src[2], src[1], src[0], 255];
                }
            }
        }
        Some(())
    }
}

pub fn restore_bitmap(
    stage: &mut ironrdp_session::ActiveStage,
    image: &mut ironrdp_session::image::DecodedImage,
) -> Result<(), &'static str> {
    let regions = stage.take_damage_regions();
    let mut channel = stage
        .get_dvc_mut::<GraphicsPipelineClient>()
        .ok_or("Missing graphics channel")?;
    let client = channel.processor_mut();
    OUTPUT.with_borrow_mut(|o| {
        o.legacy = Some(LegacyUpdate {
            size: (image.width(), image.height()),
            pixels: image.data().to_vec(),
            regions,
        })
    });
    let restored = client.restore_direct();
    OUTPUT.with_borrow_mut(|o| o.legacy = None);
    if !restored {
        return Err("Unable to restore desktop for bitmap");
    }
    let output = ironrdp_session::composite_graphics_pipeline(client, image)
        .map_err(|_| "Desktop bitmap recovery failed")?;
    if output.region.is_none() {
        return Err("Missing recovered desktop");
    }
    Ok(())
}
pub fn note_cpu_damage() {
    OUTPUT.with_borrow_mut(|o| {
        if o.fallback {
            o.fallback_damage = true;
        }
    });
}
pub fn fallback_damage() -> bool {
    OUTPUT.with_borrow(|o| o.fallback_damage)
}
pub fn fallback_pending() -> bool {
    OUTPUT.with_borrow(|o| o.fallback)
}
pub fn take_fallback() -> bool {
    OUTPUT.with_borrow_mut(|o| std::mem::take(&mut o.fallback))
}

// A conversion failure can occur after MF has consumed a predictive frame.
// Return that exact decoded picture to IronRDP on its synchronous CPU path.
struct Worker {
    decoder: Decoder,
    replay: Option<Picture>,
}
struct Shared(Arc<Mutex<Worker>>);
impl H264Decoder for Shared {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        let mut worker = self
            .0
            .lock()
            .map_err(|_| ironrdp_egfx::decode::DecoderError::msg("AVC worker unavailable"))?;
        if let Some(picture) = worker.replay.take() {
            return match picture {
                Picture::Cpu(frame) => Ok(frame),
                _ => Err(ironrdp_egfx::decode::DecoderError::msg(
                    "Expected RGB replay",
                )),
            };
        }
        worker.decoder.decode(data)
    }
    fn supports_yuv420(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|worker| worker.decoder.supports_yuv420())
    }
    fn decode_yuv420(&mut self, data: &[u8]) -> DecoderResult<ironrdp_egfx::decode::Yuv420Frame> {
        let mut worker = self
            .0
            .lock()
            .map_err(|_| ironrdp_egfx::decode::DecoderError::msg("AVC worker unavailable"))?;
        match worker.replay.take() {
            Some(Picture::Yuv(frame)) => Ok(frame),
            Some(_) => Err(ironrdp_egfx::decode::DecoderError::msg(
                "Expected planar replay",
            )),
            None => worker.decoder.decode_yuv420(data),
        }
    }
    fn reset(&mut self) {
        if let Ok(mut worker) = self.0.lock() {
            worker.replay = None;
            worker.decoder.reset();
        }
    }
}
struct Direct {
    worker: Arc<Mutex<Worker>>,
    pending: Option<Frame>,
    previous: Option<Frame>,
    size: Option<(u16, u16)>,
}
impl GraphicsPipelineHandler for Direct {
    fn take_decoder_reset(&mut self) -> bool {
        take_decoder_reset()
    }

    fn direct_enabled(&self) -> bool {
        !OUTPUT.with_borrow(|o| o.failed)
    }
    fn take_direct_snapshot(&mut self) -> Option<Vec<u8>> {
        let (width, height) = self.size?;
        let snapshot = self.previous.as_ref().and_then(|(_, _, texture)| {
            crate::resident::readback(texture, width.into(), height.into()).ok()
        });
        let mut pixels = if let Some(pixels) = snapshot {
            pixels
        } else {
            // Never substitute stale pixels from the pre-direct CPU desktop.
            if self.previous.is_some() {
                lost_baseline();
            }
            // Reset invalidates the old output before the next picture.
            if width > 3840 || height > 2160 {
                return None;
            }
            let mut black = vec![0; usize::from(width) * usize::from(height) * 4];
            for pixel in black.as_chunks_mut::<4>().0 {
                pixel[3] = 255;
            }
            black
        };
        OUTPUT.with_borrow_mut(|o| {
            if let Some(update) = o.legacy.take() {
                update.merge(width, height, &mut pixels)?;
            }
            o.ready = None;
            o.active = false;
            o.reset = o.recovery.is_some();
            o.fallback = true;
            o.fallback_damage = false;
            Some(())
        })?;
        self.previous = None;
        self.pending = None;
        Some(pixels)
    }
    fn on_surface_created(&mut self, surface: &ironrdp_egfx::client::Surface) {
        self.size = Some((surface.width, surface.height));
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
        #[cfg(any(debug_assertions, test))]
        note_codec(ironrdp_egfx::pdu::Codec1Type::Avc420);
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
        let full = |r: &ExclusiveRectangle| {
            r.left == 0
                && r.top == 0
                && u32::from(r.right) == width
                && u32::from(r.bottom) == height
        };
        let complete = if regions.is_empty() {
            full(dest)
        } else {
            regions.iter().any(full)
        };
        let mut waiting = false;
        let result = self.worker.lock().ok().and_then(|mut worker| {
            #[cfg(any(debug_assertions, test))]
            let injected = OUTPUT.with_borrow(|o| o.lab.counts.injected);
            let picture = worker.decoder.texture(data, dw, dh).ok();
            #[cfg(any(debug_assertions, test))]
            if OUTPUT.with_borrow(|o| o.lab.counts.injected != injected) {
                self.previous = None;
                self.pending = None;
                lost_baseline();
            }
            if picture.is_none() {
                waiting = worker.decoder.needs_keyframe();
                return None;
            }
            // Keep decoding references but never publish a patch on a lost base.
            if !complete && OUTPUT.with_borrow(|o| o.recovery.is_some()) {
                waiting = true;
                return None;
            }
            let decoded = match picture? {
                picture @ (Picture::Cpu(_) | Picture::Yuv(_)) => {
                    worker.replay = Some(picture);
                    return Some(None);
                }
                Picture::Gpu(t) => t,
            };
            // A device may disappear after MF returned the sample.
            // SAFETY: each texture retains its owning device for this query.
            let removed = |t: &Texture| unsafe {
                t.GetDevice()
                    .and_then(|d| d.GetDeviceRemovedReason())
                    .is_err()
            };
            let prior = self.previous.as_ref().map(|(_, _, t)| t);
            if !complete && prior.is_some_and(removed) {
                waiting = true;
                return None;
            }
            match crate::compose::compose(prior, &decoded, width, height, dest, regions) {
                Ok(output) => Some(Some(output)),
                Err(_) => {
                    if worker.decoder.supports_yuv420() {
                        // Never feed a consumed picture back into the decoder or
                        // pass an RGB readback to the two-view YUV compositor.
                        waiting = true;
                        return None;
                    }
                    let w = dw.next_multiple_of(2);
                    let h = dh.next_multiple_of(2);
                    let pixels = crate::resident::readback(&decoded, w, h).ok()?;
                    worker.replay = Some(Picture::Cpu(DecodedFrame::new(pixels, w, h)));
                    Some(None)
                }
            }
        });
        match result {
            Some(Some(texture)) => {
                let frame = (width as u16, height as u16, texture);
                self.size = Some((frame.0, frame.1));
                self.previous = Some(frame.clone());
                self.pending = Some(frame);
                OUTPUT.with_borrow_mut(|o| {
                    o.active = true;
                    #[cfg(any(debug_assertions, test))]
                    if o.recovery.is_some() {
                        let c = &mut o.lab.counts;
                        c.recovered = c.recovered.saturating_add(1);
                    }
                    o.recovery = None;
                });
                true
            }
            Some(None) => {
                if complete {
                    OUTPUT.with_borrow_mut(|o| o.recovery = None);
                }
                false
            }
            None if waiting => {
                self.previous = None;
                self.pending = None;
                lost_baseline();
                OUTPUT.with_borrow_mut(|o| {
                    o.active = true;
                    #[cfg(any(debug_assertions, test))]
                    {
                        let c = &mut o.lab.counts;
                        c.suppressed = c.suppressed.saturating_add(1);
                    }
                });
                true
            }
            None => {
                // A failed decode cannot safely be resubmitted as an inter-frame.
                OUTPUT.with_borrow_mut(|o| o.failed = true);
                true
            }
        }
    }
    #[cfg(any(debug_assertions, test))]
    fn on_bitmap_updated(&mut self, update: &ironrdp_egfx::client::BitmapUpdate) {
        note_codec(update.codec_id);
    }
    #[cfg(any(debug_assertions, test))]
    fn on_reset_graphics(&mut self, _width: u32, _height: u32) {
        OUTPUT.with_borrow_mut(|o| o.lab.current = Default::default());
    }
    fn on_frame_complete(&mut self, _id: u32) {
        #[cfg(any(debug_assertions, test))]
        OUTPUT.with_borrow_mut(|o| o.lab.finish_frame());
        if let Some(frame) = self.pending.take() {
            OUTPUT.with_borrow_mut(|o| {
                o.direct_pictures = o.direct_pictures.saturating_add(1);
                o.ready = Some(frame);
            });
        }
    }
    fn on_close(&mut self) {
        if active() {
            OUTPUT.with_borrow_mut(|o| o.failed = true);
        }
    }
}

pub(super) fn pipeline(direct: bool, gpu_color: bool) -> Option<GraphicsPipelineClient> {
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    crate::avc::reset_diagnostics();
    let create =
        move || Decoder::configured(gpu_color).map(|d| Box::new(d) as Box<dyn H264Decoder>);
    #[cfg(all(debug_assertions, not(test)))]
    OUTPUT.with_borrow_mut(|o| {
        o.lab.at = std::env::var("WRT_LAB_LOSS_AT")
            .ok()
            .as_deref()
            .and_then(Lab::parse);
    });
    if direct {
        let planar = || {
            let mut decoder = Decoder::configured(true)?;
            decoder.enable_yuv();
            Some(decoder)
        };
        return Some(direct_client(planar()?, move || {
            planar().map(|d| Box::new(d) as Box<dyn H264Decoder>)
        }));
    }
    pipeline_with(create)
}

fn direct_client(
    decoder: Decoder,
    create: impl Fn() -> Option<Box<dyn H264Decoder>> + Send + 'static,
) -> GraphicsPipelineClient {
    let worker = Arc::new(Mutex::new(Worker {
        decoder,
        replay: None,
    }));
    let handler = Direct {
        worker: worker.clone(),
        pending: None,
        previous: None,
        size: None,
    };
    GraphicsPipelineClient::new(Box::new(handler), Some(Box::new(Shared(worker))))
        .with_h264_decoder_factory(Box::new(create))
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
            submit_picture(&mut client, frame_id, data, &rect, &update);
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

#[cfg(test)]
fn submit_picture(
    client: &mut GraphicsPipelineClient,
    frame_id: u32,
    data: &[u8],
    rect: &ExclusiveRectangle,
    update: &ExclusiveRectangle,
) {
    use ironrdp_egfx::pdu::*;
    use ironrdp_pdu::encode_vec;
    send(
        client,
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
        client,
        GfxPdu::WireToSurface1(WireToSurface1Pdu {
            surface_id: 7,
            codec_id: Codec1Type::Avc420,
            pixel_format: PixelFormat::XRgb,
            destination_rectangle: rect.clone(),
            bitmap_data,
        }),
    );
    send(client, GfxPdu::EndFrame(EndFramePdu { frame_id }));
}

#[test]
#[ignore = "requires WRT_TEST_AVC and D3D11"]
fn predictive_fallback_and_recovery() {
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    let mut calls = 0;
    let decoder = Decoder::with_converter(true, move |surface, w, h| {
        calls += 1;
        if calls == 2 {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        crate::resident::convert(surface, w, h)
    })
    .unwrap();
    let mut client = direct_client(decoder, || None);
    setup_full(&mut client);
    let (bytes, starts) = crate::avc::clip();
    let before = crate::avc::decoded_frames();
    let full = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let patch = ExclusiveRectangle {
        left: 100,
        top: 40,
        right: 1200,
        bottom: 720,
    };
    for (i, span) in starts.windows(2).take(5).enumerate() {
        let partial = i == 1 || i == 2;
        submit_picture(
            &mut client,
            i as u32 + 1,
            &bytes[span[0]..span[1]],
            &full,
            if partial { &patch } else { &full },
        );
        assert_eq!(crate::avc::decoded_frames() - before, i as u64 + 1);
        assert_eq!(client.dropped_updates(), 0);
        assert_eq!(take_fallback(), i == 1);
        assert_eq!(take_ready().unwrap().is_some(), !partial);
        assert_eq!(active(), !partial);
        assert_eq!(client.drain_output().is_empty(), !partial);
    }
    // Simulate a classic bitmap between frames, then a predictive GPU update.
    let mut bgra = vec![0; 1920 * 1080 * 4];
    bgra[4..8].copy_from_slice(&[2, 21, 224, 0]);
    OUTPUT.with_borrow_mut(|o| {
        o.legacy = Some(LegacyUpdate {
            size: (1920, 1080),
            pixels: bgra,
            regions: vec![ironrdp_pdu::geometry::InclusiveRectangle {
                left: 1,
                top: 0,
                right: 1,
                bottom: 0,
            }],
        })
    });
    assert!(client.restore_direct());
    assert!(take_fallback() && !active());
    let updates = client.drain_output();
    assert_eq!(updates.len(), 1);
    assert_eq!(&updates[0].data[4..8], &[224, 21, 2, 255]);
    submit_picture(&mut client, 6, &bytes[starts[5]..starts[6]], &full, &full);
    assert!(active() && take_ready().unwrap().is_some());
    assert_eq!(crate::avc::decoded_frames() - before, 6);
}

#[test]
fn legacy_damage_preserves_gaps_and_swizzles_bgra() {
    use ironrdp_pdu::geometry::InclusiveRectangle;
    let pixel = |x| InclusiveRectangle {
        left: x,
        top: 0,
        right: x,
        bottom: 0,
    };
    let mut rgba = vec![7; 12];
    let update = |x| LegacyUpdate {
        size: (3, 1),
        pixels: [9, 5, 3, 0].repeat(3),
        regions: vec![pixel(0), pixel(x)],
    };
    update(2).merge(3, 1, &mut rgba).unwrap();
    assert_eq!(rgba, [3, 5, 9, 255, 7, 7, 7, 7, 3, 5, 9, 255]);
    assert!(update(3).merge(3, 1, &mut rgba).is_none());
}

#[test]
#[ignore = "requires WRT_TEST_AVC and D3D11"]
fn lost_desktop_waits_for_complete_picture() {
    crate::avc::reset_diagnostics();
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    verify_recovery(
        direct_client(Decoder::configured(true).unwrap(), || None),
        true,
    );
}

#[test]
#[ignore = "requires WRT_TEST_AVC and D3D11"]
fn scheduled_compatibility_loss() {
    let mut client = pipeline(false, false).unwrap();
    OUTPUT.with_borrow_mut(|o| o.lab.at = Lab::parse("2"));
    setup_full(&mut client);
    let (bytes, starts) = crate::avc::clip();
    let full = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    for (i, span) in starts.windows(2).take(3).enumerate() {
        submit_picture(
            &mut client,
            i as u32 + 1,
            &bytes[span[0]..span[1]],
            &full,
            &full,
        );
        assert!(!client.drain_output().is_empty());
    }
    assert_eq!(client.dropped_updates(), 0);
    assert_eq!(diagnostics(), (0, 1, 0));
    let c = lab_counters();
    assert_eq!(
        (c.avc420_frames, c.avc444_frames, c.submissions, c.injected),
        (3, 0, 3, 1)
    );
}

#[test]
#[ignore = "requires WRT_TEST_AVC and D3D11"]
fn scheduled_desktop_loss() {
    let client = pipeline(true, true).unwrap();
    OUTPUT.with_borrow_mut(|o| o.lab.at = Lab::parse("2"));
    verify_recovery(client, false);
}

#[cfg(test)]
fn verify_recovery(mut client: GraphicsPipelineClient, manual: bool) {
    setup_full(&mut client);
    let (bytes, starts) = crate::avc::clip();
    let full = ExclusiveRectangle {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let patch = ExclusiveRectangle {
        left: 40,
        top: 40,
        right: 160,
        bottom: 144,
    };
    for (i, span) in starts.windows(2).take(4).enumerate() {
        if manual && i == 1 {
            lose_device_for_test();
        }
        let partial = i == 1 || i == 2;
        submit_picture(
            &mut client,
            i as u32 + 1,
            &bytes[span[0]..span[1]],
            &full,
            if partial { &patch } else { &full },
        );
        assert_eq!(take_reset(), i == 1);
        assert_eq!(refresh_due(), i == 1);
        let frame = take_ready().unwrap();
        assert_eq!(frame.is_some(), !partial);
        if let Some((w, h, t)) = frame {
            let pixels = crate::resident::readback(&t, w.into(), h.into()).unwrap();
            assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[0] > 100));
        }
        assert!(active());
        assert_eq!(client.dropped_updates(), 0);
    }
    assert_eq!(
        lab_counters(),
        LabCounters {
            avc420_frames: 4,
            avc444_frames: 0,
            submissions: 4,
            direct_frames: 2,
            decoder_restarts: 1,
            failures: 0,
            injected: 1,
            suppressed: 2,
            refresh_requests: 1,
            recovered: 1,
        }
    );
}

#[test]
fn compatibility_failure_acknowledges_before_reset_and_accepts_confirmation() {
    use ironrdp_dvc::DvcProcessor;
    use ironrdp_egfx::pdu::*;
    use ironrdp_pdu::encode_vec;
    struct Planar;
    impl H264Decoder for Planar {
        fn supports_yuv420(&self) -> bool {
            true
        }
        fn decode(&mut self, _: &[u8]) -> DecoderResult<DecodedFrame> {
            unreachable!()
        }
    }
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
    let mut client = GraphicsPipelineClient::new(Box::new(Desktop), Some(Box::new(Planar)));
    client.start(1).unwrap();
    let caps = CapabilitySet::V10_6 {
        flags: CapabilitiesV104Flags::SMALL_CACHE,
    };
    let confirm = || GfxPdu::CapabilitiesConfirm(CapabilitiesConfirmPdu::from_typed(&caps));
    send(&mut client, confirm());
    assert!(client.is_active());
    send(
        &mut client,
        GfxPdu::StartFrame(StartFramePdu {
            frame_id: 42,
            timestamp: Timestamp {
                milliseconds: 0,
                seconds: 0,
                minutes: 0,
                hours: 0,
            },
        }),
    );
    missing_reference();
    let end = GfxPdu::EndFrame(EndFramePdu { frame_id: 42 });
    let wire = ironrdp_graphics::zgfx::wrap_uncompressed(&encode_vec(&end).unwrap());
    let responses = client.process(1, &wire).unwrap();
    assert_eq!(responses.len(), 2);
    let pdus: Vec<GfxPdu> = responses
        .iter()
        .map(|p| ironrdp_pdu::decode(&encode_vec(p.as_ref()).unwrap()).unwrap())
        .collect();
    assert!(matches!(&pdus[0],GfxPdu::FrameAcknowledge(a) if a.frame_id==42));
    assert!(matches!(&pdus[1], GfxPdu::CapabilitiesAdvertise(_)));
    assert!(!client.is_active());
    send(&mut client, confirm());
    assert!(client.is_active());
    OUTPUT.with_borrow_mut(|o| *o = Output::default());
}
