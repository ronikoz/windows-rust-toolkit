//! Local AVC420 decoder. All COM references live on one MTA thread.
use ironrdp_egfx::decode::{DecodedFrame, DecoderError, DecoderResult, H264Decoder, Yuv420Frame};
use std::{
    mem::ManuallyDrop,
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::Common::DXGI_FORMAT_NV12,
        },
        Media::MediaFoundation::*,
        System::Com::*,
    },
};

const LIMIT: usize = 8 << 20;
const SAMPLE_DURATION: i64 = 333_333; // Media Foundation 100 ns units
const WAIT: Duration = Duration::from_secs(5);
use std::sync::atomic::{AtomicUsize, Ordering};
const MAX_WORKERS: usize = 4;
static WORKERS: AtomicUsize = AtomicUsize::new(0);
// The worker owns its slot even if a driver stalls beyond the caller timeout.
struct Slot;
impl Slot {
    fn acquire() -> Option<Self> {
        WORKERS
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < MAX_WORKERS).then_some(n + 1)
            })
            .ok()?;
        Some(Self)
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        WORKERS.fetch_sub(1, Ordering::Relaxed);
    }
}
thread_local! {
    #[cfg(test)]
    pub(crate) static CPU_FRAMES:std::cell::Cell<u64>=const{std::cell::Cell::new(0)};
    static RESTARTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static FAILURES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static DECODED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(super) fn reset_diagnostics() {
    RESTARTS.set(0);
    FAILURES.set(0);
}

pub(super) fn diagnostics() -> (u64, u64) {
    (RESTARTS.get(), FAILURES.get())
}

/// Successful AVC pictures returned on this calling thread across all decoders.
pub fn decoded_frames() -> u64 {
    DECODED.get()
}

pub type Texture = ID3D11Texture2D;
pub(crate) enum Picture {
    Cpu(DecodedFrame),
    Yuv(Yuv420Frame),
    Gpu(Texture),
}
const MAX_HISTORY: usize = 120;
const RESTART_DELAY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct History {
    units: Vec<Arc<[u8]>>,
    bytes: usize,
}
impl History {
    fn record(&mut self, unit: Arc<[u8]>, anchor: bool) {
        if anchor {
            *self = Self::default();
        } else if self.units.is_empty() {
            return;
        }
        // Evicting only the oldest picture would leave an unusable prediction chain.
        if self.units.len() >= MAX_HISTORY || unit.len() > LIMIT - self.bytes {
            *self = Self::default();
            return;
        }
        self.bytes += unit.len();
        self.units.push(unit);
    }
}
#[derive(Clone, Copy)]
enum Output {
    Rgba,
    Yuv,
    Texture {
        width: u32,
        height: u32,
        yuv_fallback: bool,
    },
}

struct DecodeRequest {
    reset: bool,
    bytes: Arc<[u8]>,
    mode: Output,
    replay: Vec<Arc<[u8]>>,
}

pub struct Decoder {
    input: SyncSender<DecodeRequest>,
    output: Receiver<Result<Picture>>,
    gpu_color: bool,
    yuv_enabled: bool,
    history: History,
    restart_at: Option<Instant>,
    failed: bool,
    awaiting_idr: bool,
    #[cfg(any(test, debug_assertions))]
    lose_device: bool,
    reset_pending: bool,
}
impl Decoder {
    #[cfg(test)]
    pub fn create() -> Option<Box<dyn H264Decoder>> {
        Self::start().map(|d| Box::new(d) as _)
    }
    #[cfg(test)]
    fn start() -> Option<Self> {
        Self::configured(
            std::env::var_os("WRT_RDP_GPU_COLOR").as_deref() == Some(std::ffi::OsStr::new("1")),
        )
    }
    pub fn configured(gpu_color: bool) -> Option<Self> {
        Self::spawn_worker(gpu_color, crate::resident::convert)
    }
    #[cfg(test)]
    pub(crate) fn with_converter(
        gpu_color: bool,
        convert: impl FnMut(&IMFDXGIBuffer, u32, u32) -> Result<Texture> + Send + 'static,
    ) -> Option<Self> {
        Self::spawn_worker(gpu_color, convert)
    }
    fn spawn_worker(
        gpu_color: bool,
        mut convert: impl FnMut(&IMFDXGIBuffer, u32, u32) -> Result<Texture> + Send + 'static,
    ) -> Option<Self> {
        let slot = Slot::acquire()?;
        let (input, rx) = sync_channel::<DecodeRequest>(1);
        let (tx, output) = sync_channel(1);
        let (ready, init) = sync_channel(1);
        std::thread::Builder::new()
            .name("avc-mf".into())
            .spawn(move || unsafe {
                let _slot = slot;
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok() {
                    if let Ok(mut engine) = Engine::new() {
                        engine.gpu_color = gpu_color;
                        if ready.send(()).is_ok() {
                            while let Ok(DecodeRequest {
                                reset,
                                bytes,
                                mode,
                                replay,
                            }) = rx.recv()
                            {
                                if reset {
                                    drop(engine);
                                    let Ok(new) = Engine::new() else { break };
                                    engine = new;
                                    engine.gpu_color = gpu_color;
                                }
                                // Restore only decoder references. No presentation, conversion,
                                // or caller-visible counters for these already validated samples.
                                let started = Instant::now();
                                if replay.iter().any(|unit| {
                                    started.elapsed() >= WAIT || engine.picture(unit).is_err()
                                }) {
                                    let _ = tx.send(Err(E_FAIL.into()));
                                    break;
                                }
                                #[cfg(test)]
                                let input_time = engine.time;
                                let result = match mode {
                                    Output::Rgba => engine.frame(&bytes).map(Picture::Cpu),
                                    Output::Yuv => engine.picture(&bytes).and_then(
                                        |(_sample, surface, w, h)| {
                                            yuv_frame(&surface, w, h).map(Picture::Yuv)
                                        },
                                    ),
                                    Output::Texture {
                                        width,
                                        height,
                                        yuv_fallback,
                                    } => engine.picture(&bytes).and_then(
                                        |(_sample, surface, w, h)| {
                                            // NV12 uses even dimensions. A destination-only patch
                                            // can be an odd crop of a larger encoded picture.
                                            let (cw, ch) = conversion_size(width, height, w, h)?;
                                            match convert(&surface, cw, ch) {
                                                Ok(texture) => Ok(Picture::Gpu(texture)),
                                                // Keep the MF sample alive and copy the original
                                                // NV12 planes with their decoded dimensions. The
                                                // destination crop does not describe their stride.
                                                Err(_) if yuv_fallback => {
                                                    yuv_frame(&surface, w, h).map(Picture::Yuv)
                                                }
                                                Err(_) => {
                                                    cpu_frame(&surface, w, h).map(Picture::Cpu)
                                                }
                                            }
                                        },
                                    ),
                                };
                                // The MF clock advances once per ProcessInput, even if
                                // conversion fails. Counting returned frames alone misses retries.
                                #[cfg(test)]
                                if result.is_ok() {
                                    assert_eq!(engine.time - input_time, SAMPLE_DURATION);
                                }
                                let stop = result.is_err();
                                if tx.send(result).is_err() || stop {
                                    break;
                                }
                            }
                        }
                    }
                    let _ = MFShutdown();
                }
                CoUninitialize();
            })
            .ok()?;
        init.recv_timeout(WAIT).ok()?;
        Some(Self {
            input,
            output,
            gpu_color,
            yuv_enabled: false,
            history: History::default(),
            restart_at: None,
            failed: false,
            awaiting_idr: false,
            #[cfg(any(test, debug_assertions))]
            lose_device: false,
            reset_pending: false,
        })
    }
}
impl Decoder {
    pub(crate) fn texture(&mut self, data: &[u8], w: u32, h: u32) -> DecoderResult<Picture> {
        self.submit(
            data,
            Output::Texture {
                width: w,
                height: h,
                yuv_fallback: self.yuv_enabled,
            },
        )
    }

    pub(crate) fn enable_yuv(&mut self) {
        self.yuv_enabled = true;
    }

    fn replacement(&self) -> Option<Self> {
        let mut next = Self::configured(self.gpu_color)?;
        next.yuv_enabled = self.yuv_enabled;
        Some(next)
    }
    /// True only when the last valid submission needs a fresh SPS/PPS/IDR.
    pub(crate) fn needs_keyframe(&self) -> bool {
        self.awaiting_idr
    }

    #[cfg(any(test, debug_assertions))]
    pub(crate) fn lose_device_for_test(&mut self) {
        self.lose_device = true;
    }

    fn exchange(
        &mut self,
        bytes: Arc<[u8]>,
        mode: Output,
        replay: Vec<Arc<[u8]>>,
    ) -> DecoderResult<Picture> {
        #[cfg(any(test, debug_assertions))]
        if std::mem::take(&mut self.lose_device) {
            return Err(DecoderError::msg("Injected AVC device loss"));
        }
        self.input
            .try_send(DecodeRequest {
                reset: std::mem::take(&mut self.reset_pending),
                bytes,
                mode,
                replay,
            })
            .map_err(|_| DecoderError::msg("AVC worker unavailable"))?;
        let picture = self
            .output
            .recv_timeout(WAIT)
            .map_err(|_| DecoderError::msg("AVC worker stalled"))?
            .map_err(|e| DecoderError::new("MF AVC420", e))?;
        if let Picture::Gpu(texture) = &picture {
            // D3D copy commands can return a texture after asynchronous device loss.
            // SAFETY: the texture holds its device alive throughout the query.
            unsafe { texture.GetDevice().and_then(|d| d.GetDeviceRemovedReason()) }
                .map_err(|e| DecoderError::new("AVC device unavailable", e))?;
        }
        Ok(picture)
    }

    fn submit(&mut self, data: &[u8], mode: Output) -> DecoderResult<Picture> {
        // Count an unsuccessful submission once, never each internal replay.
        self.submit_inner(data, mode).inspect_err(|_| {
            if self.awaiting_idr {
                crate::egfx::missing_reference();
            }
            FAILURES.set(FAILURES.get().saturating_add(1));
        })
    }

    fn submit_inner(&mut self, data: &[u8], mode: Output) -> DecoderResult<Picture> {
        self.awaiting_idr = false;
        let (bytes, anchor) = validated(data)?;
        if matches!(mode, Output::Texture {width, height, ..} if !(1..=4096).contains(&width) || !(1..=4096).contains(&height))
        {
            return Err(DecoderError::msg("Invalid AVC destination"));
        }
        let bytes: Arc<[u8]> = bytes.into();
        let result = if self.failed {
            Err(DecoderError::msg("AVC decoder awaiting IDR"))
        } else {
            // Count only real first submissions, across RGB, planar and direct
            // paths. Neither reference replay nor the retry crosses this point.
            #[cfg(any(test, debug_assertions))]
            if crate::egfx::lab_loss_due() {
                self.lose_device_for_test();
            }
            self.exchange(bytes.clone(), mode, Vec::new())
        };
        let frame = match result {
            Ok(frame) => frame,
            Err(error) => {
                self.failed = true;
                self.awaiting_idr = true;
                let history = std::mem::take(&mut self.history);
                if (!anchor && history.units.is_empty())
                    || self.restart_at.is_some_and(|at| Instant::now() < at)
                {
                    // No restart attempted. Accept the first independent picture
                    // a server returns to our redraw request immediately.
                    return Err(error);
                }
                // Never recurse through submit. Only the current picture is retried once.
                self.restart_at = Some(Instant::now() + RESTART_DELAY);
                let Some(mut fresh) = self.replacement() else {
                    return Err(error);
                };
                if !anchor {
                    fresh.history = history;
                }
                let recovered = fresh.exchange(bytes.clone(), mode, fresh.history.units.clone());
                let cooldown = Some(Instant::now() + RESTART_DELAY);
                self.restart_at = cooldown;
                let frame = recovered?;
                fresh.restart_at = cooldown;
                *self = fresh;
                RESTARTS.set(RESTARTS.get().saturating_add(1));
                frame
            }
        };
        self.history.record(bytes, anchor);
        DECODED.set(decoded_frames().saturating_add(1));
        #[cfg(test)]
        if matches!(frame, Picture::Cpu(_)) {
            CPU_FRAMES.set(CPU_FRAMES.get() + 1);
        }
        Ok(frame)
    }
}
impl H264Decoder for Decoder {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        match self.submit(data, Output::Rgba)? {
            Picture::Cpu(f) => Ok(f),
            _ => Err(DecoderError::msg("CPU picture unavailable")),
        }
    }
    fn supports_yuv420(&self) -> bool {
        self.yuv_enabled
    }

    fn decode_yuv420(&mut self, data: &[u8]) -> DecoderResult<Yuv420Frame> {
        if !self.yuv_enabled {
            return Err(DecoderError::msg("AVC YUV output disabled"));
        }
        match self.submit(data, Output::Yuv)? {
            Picture::Yuv(frame) => Ok(frame),
            _ => Err(DecoderError::msg("YUV picture unavailable")),
        }
    }

    fn reset(&mut self) {
        self.history = History::default();
        self.awaiting_idr = false;
        if !self.failed {
            self.reset_pending = true;
        } else if let Some(next) = self.replacement() {
            *self = next;
            RESTARTS.set(RESTARTS.get().saturating_add(1));
        } else {
            FAILURES.set(FAILURES.get().saturating_add(1));
        }
    }
}

#[cfg(test)]
fn annex(data: &[u8]) -> DecoderResult<Vec<u8>> {
    validated(data).map(|(bytes, _)| bytes)
}

fn validated(data: &[u8]) -> DecoderResult<(Vec<u8>, bool)> {
    let bad = || DecoderError::msg("Invalid AVC access unit");
    if !(4..=LIMIT).contains(&data.len()) {
        return Err(bad());
    }
    let mut out = data.to_vec();
    if !data.starts_with(&[0, 0, 1]) && !data.starts_with(&[0, 0, 0, 1]) {
        let mut rest = &mut out[..];
        while !rest.is_empty() {
            let prefix = rest.get_mut(..4).ok_or_else(bad)?;
            let n = u32::from_be_bytes(prefix.try_into().unwrap()) as usize;
            if n == 0 {
                return Err(bad());
            }
            prefix.copy_from_slice(&[0, 0, 0, 1]);
            rest = rest.get_mut(4 + n..).ok_or_else(bad)?;
        }
    }
    // Scan once, copying only when an SPS needs a low-delay VUI.
    let mut fixed = Vec::new();
    let mut from = 0;
    let mut starts = out
        .windows(3)
        .enumerate()
        .filter(|(_, b)| *b == [0, 0, 1])
        .map(|(i, _)| i)
        .peekable();
    let mut count = 0;
    let mut sets = ParameterSets::default();
    while let Some(start) = starts.next() {
        count += 1;
        let h = *out.get(start + 3).ok_or_else(bad)?;
        if count > 4096 || h & 128 != 0 || !matches!(h & 31, 1 | 5..=12) {
            return Err(bad());
        }
        let end = starts.peek().copied().unwrap_or(out.len());
        let nal = out.get(start + 4..end).ok_or_else(bad)?;
        sets.observe(h & 31, nal);
        if h & 31 == 7 {
            if let Some(new) = sps(nal).ok_or_else(bad)? {
                fixed.extend_from_slice(&out[from..start + 4]);
                fixed.extend(new);
                from = end;
            }
        }
    }
    if count == 0 {
        return Err(bad());
    }
    if from != 0 {
        fixed.extend_from_slice(&out[from..]);
        if fixed.len() > LIMIT {
            return Err(bad());
        }
        out = fixed;
    }
    Ok((out, sets.idr && !sets.dependent))
}

// Only an IDR whose slices reference parameter sets supplied earlier in this
// very access unit can seed a new decoder. Unknown headers never seed replay.
#[derive(Default)]
struct ParameterSets {
    sps: u32,
    pps: [u64; 4],
    idr: bool,
    dependent: bool,
}
impl ParameterSets {
    fn observe(&mut self, kind: u8, nal: &[u8]) {
        if kind == 1 {
            self.dependent = true;
            return;
        }
        if !matches!(kind, 5 | 7 | 8) {
            return;
        }
        // Only the leading Exp-Golomb identifiers are needed, even for large slices.
        let mut prefix = [0u8; 128];
        let mut n = 0;
        let mut zeros = 0;
        for &byte in nal {
            if zeros == 2 && byte == 3 {
                zeros = 0;
                continue;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            for bit in (0..8).rev() {
                prefix[n] = (byte >> bit) & 1;
                n += 1;
            }
            if n == prefix.len() {
                break;
            }
        }
        let mut bits = Bits(&prefix[..n]);
        let mut id = |limit| bits.ue().filter(|v| *v < limit).map(|v| v as usize);
        match kind {
            7 => {
                if bits.read(24).is_some() {
                    if let Some(s) = bits.ue().filter(|&s| s < 32) {
                        self.sps |= 1 << s;
                    }
                }
            }
            8 => {
                if let Some(p) = id(256) {
                    let mask = 1u64 << (p % 64);
                    self.pps[p / 64] &= !mask;
                    if id(32).is_some_and(|s| self.sps & (1 << s) != 0) {
                        self.pps[p / 64] |= mask;
                    }
                }
            }
            5 => {
                self.idr = true;
                if id(65536).is_none()
                    || !matches!(id(10), Some(2 | 4 | 7 | 9))
                    || !id(256).is_some_and(|p| self.pps[p / 64] & (1 << (p % 64)) != 0)
                {
                    self.dependent = true;
                }
            }
            _ => unreachable!(),
        }
    }
}

struct Bits<'a>(&'a [u8]);
impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<u32> {
        let (v, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(v.iter().fold(0, |a, &b| (a << 1) | u32::from(b)))
    }
    fn ue(&mut self) -> Option<u32> {
        let n = self.0.iter().position(|&b| b == 1)?;
        if n > 30 {
            return None;
        }
        self.read(n)?;
        Some(self.read(n + 1)? - 1)
    }
}

// Accept progressive 8-bit 4:2:0. Validate coded size before the MFT
// allocates its reference surfaces. RDP supplies pictures in display order.
fn sps(nal: &[u8]) -> Option<Option<Vec<u8>>> {
    if nal.len() > 4096 {
        return None;
    }
    let mut bits = Vec::new();
    let mut zeros = 0;
    for &b in nal {
        if zeros == 2 && b == 3 {
            zeros = 0;
            continue;
        }
        zeros = if b == 0 { zeros + 1 } else { 0 };
        bits.extend((0..8).rev().map(|i| (b >> i) & 1));
    }
    let mut r = Bits(&bits);
    let profile = r.read(8)?;
    r.read(16)?;
    if r.ue()? > 31 {
        return None;
    }
    match profile {
        66 | 77 | 88 => (),
        100 => {
            if r.ue()? != 1 || r.ue()? != 0 || r.ue()? != 0 || r.read(2)? != 0 {
                return None;
            }
        }
        _ => return None,
    }
    r.ue()?;
    match r.ue()? {
        0 => {
            r.ue()?;
        }
        1 => {
            r.read(1)?;
            r.ue()?;
            r.ue()?;
            let n = r.ue()?;
            if n > 255 {
                return None;
            }
            for _ in 0..n {
                r.ue()?;
            }
        }
        2 => (),
        _ => return None,
    }
    let refs = r.ue()?;
    if refs > 16 {
        return None;
    }
    r.read(1)?;
    let w = r.ue()? + 1;
    let h = r.ue()? + 1;
    if w > 256 || h > 256 || w * h > 256 * 144 || w * h * refs > 184320 || r.read(1)? == 0 {
        return None;
    }
    r.read(1)?;
    if r.read(1)? != 0 {
        for _ in 0..4 {
            r.ue()?;
        }
    }
    // Without a reorder limit the Microsoft decoder can hold the first
    // picture indefinitely while the peer waits for its acknowledgement.
    let vui = r.read(1)? != 0;
    if vui {
        if r.read(1)? != 0 && r.read(8)? == 255 {
            r.read(32)?;
        }
        if r.read(1)? != 0 {
            r.read(1)?;
        }
        if r.read(1)? != 0 {
            r.read(4)?;
            if r.read(1)? != 0 {
                r.read(24)?;
            }
        }
        if r.read(1)? != 0 {
            r.ue()?;
            r.ue()?;
        }
        if r.read(1)? != 0 {
            r.read(32)?;
            r.read(32)?;
            r.read(1)?;
        }
        if r.read(2)? != 0 {
            return Some(None);
        } // Preserve HRD parameters.
        r.read(1)?;
        if r.read(1)? != 0 {
            return Some(None);
        }
    }
    let pos = bits.len() - r.0.len() - 1;
    if r.read(1)? != 1 || r.0.iter().any(|&b| b != 0) {
        return None;
    }
    bits.truncate(pos);
    if !vui {
        bits.extend([1, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    bits.extend([1, 1]); // restriction present, motion vectors over boundaries
    for value in [2, 1, 16, 16, 0, refs.max(1)] {
        let n = 32 - (value + 1).leading_zeros();
        bits.extend(std::iter::repeat_n(0, (n - 1) as usize));
        bits.extend((0..n).rev().map(|i| (((value + 1) >> i) & 1) as u8));
    }
    bits.push(1);
    bits.resize(bits.len().next_multiple_of(8), 0);
    let mut out = Vec::new();
    for chunk in bits.as_chunks::<8>().0 {
        let b = chunk.iter().fold(0, |a, &b| (a << 1) | b);
        if b <= 3 && out.ends_with(&[0, 0]) {
            out.push(3)
        }
        out.push(b);
    }
    Some(Some(out))
}

struct Engine {
    m: IMFTransform,
    _manager: IMFDXGIDeviceManager,
    time: i64,
    gpu_color: bool,
}
impl Engine {
    unsafe fn new() -> Result<Self> {
        let mut dev = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            Default::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            None,
        )?;
        let dev = dev.ok_or(E_FAIL)?;
        let video = dev.cast::<ID3D11VideoDevice>()?;
        if !video
            .CheckVideoDecoderFormat(&D3D11_DECODER_PROFILE_H264_VLD_NOFGT, DXGI_FORMAT_NV12)?
            .as_bool()
        {
            return Err(E_FAIL.into());
        }
        let _ = dev
            .cast::<ID3D11Multithread>()?
            .SetMultithreadProtected(true);
        let mut token = 0;
        let mut manager = None;
        MFCreateDXGIDeviceManager(&mut token, &mut manager)?;
        let manager = manager.ok_or(E_FAIL)?;
        manager.ResetDevice(&dev, token)?;
        let m: IMFTransform = CoCreateInstance(&CMSH264DecoderMFT, None, CLSCTX_INPROC_SERVER)?;
        m.GetAttributes()?.SetUINT32(&MF_LOW_LATENCY, 1)?;
        m.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize)?;
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        m.SetInputType(0, &t, 0)?;
        let engine = Self {
            m,
            _manager: manager,
            time: 0,
            gpu_color: std::env::var_os("WRT_RDP_GPU_COLOR").as_deref()
                == Some(std::ffi::OsStr::new("1")),
        };
        engine.negotiate()?;
        engine
            .m
            .ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        engine
            .m
            .ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        Ok(engine)
    }
    unsafe fn negotiate(&self) -> Result<()> {
        for i in 0..16 {
            let t = self.m.GetOutputAvailableType(0, i)?;
            if t.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12 {
                if let Ok(size) = t.GetUINT64(&MF_MT_FRAME_SIZE) {
                    dimensions(size)?;
                }
                return self.m.SetOutputType(0, &t, 0);
            }
        }
        Err(E_FAIL.into())
    }
    unsafe fn picture(&mut self, data: &[u8]) -> Result<(IMFSample, IMFDXGIBuffer, usize, usize)> {
        let sample = MFCreateSample()?;
        let b = MFCreateMemoryBuffer(data.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        b.Unlock()?;
        b.SetCurrentLength(data.len() as u32)?;
        sample.AddBuffer(&b)?;
        sample.SetSampleTime(self.time)?;
        sample.SetSampleDuration(SAMPLE_DURATION)?;
        self.time += SAMPLE_DURATION;
        self.m.ProcessInput(0, &sample, 0)?;
        for _ in 0..3 {
            let mut out = MFT_OUTPUT_DATA_BUFFER::default();
            let status = self
                .m
                .ProcessOutput(0, std::slice::from_mut(&mut out), &mut 0);
            drop(ManuallyDrop::take(&mut out.pEvents));
            let s = ManuallyDrop::take(&mut out.pSample);
            if status
                .as_ref()
                .is_err_and(|e| e.code() == MF_E_TRANSFORM_STREAM_CHANGE)
            {
                self.negotiate()?;
                continue;
            }
            status?;
            let s = s.ok_or(E_FAIL)?;
            let buffer = s.GetBufferByIndex(0)?;
            let (w, h) = dimensions(
                self.m
                    .GetOutputCurrentType(0)?
                    .GetUINT64(&MF_MT_FRAME_SIZE)?,
            )?;
            return Ok((s, buffer.cast()?, w, h));
        }
        Err(E_FAIL.into())
    }
    unsafe fn frame(&mut self, data: &[u8]) -> Result<DecodedFrame> {
        // Hold the MF sample until the device has consumed this array slice.
        let (_sample, surface, w, h) = self.picture(data)?;
        if self.gpu_color {
            let (width, height) = (w as u32, h as u32);
            let pixels = crate::resident::convert(&surface, width, height)
                .and_then(|texture| crate::resident::readback(&texture, width, height));
            if let Ok(pixels) = pixels {
                return Ok(DecodedFrame::new(pixels, width, height));
            }
            // Fall back on the SAME picture. Never feed an inter-frame twice.
            self.gpu_color = false;
        }
        cpu_frame(&surface, w, h)
    }
}

unsafe fn cpu_frame(surface: &IMFDXGIBuffer, w: usize, h: usize) -> Result<DecodedFrame> {
    rgba(&copy_nv12(surface, w, h)?, w, h)
}

// AVC444 combines two decoded views. Preserve the exact samples from the
// decoder, including chroma values that a round trip through RGB would clip.
unsafe fn yuv_frame(surface: &IMFDXGIBuffer, w: usize, h: usize) -> Result<Yuv420Frame> {
    let mut nv = copy_nv12(surface, w, h)?;
    let (u, v) = nv[w * h..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| (pair[0], pair[1]))
        .unzip();
    nv.truncate(w * h);
    Yuv420Frame::new(w as u16, h as u16, nv, w, u, v, w / 2).map_err(|_| E_FAIL.into())
}

unsafe fn copy_nv12(surface: &IMFDXGIBuffer, w: usize, h: usize) -> Result<Vec<u8>> {
    let planar = surface.cast::<IMF2DBuffer>()?;
    let len = w * h * 3 / 2;
    if planar.GetContiguousLength()? as usize != len {
        return Err(E_FAIL.into());
    }
    let mut nv = vec![0; len];
    planar.ContiguousCopyTo(&mut nv)?;
    Ok(nv)
}

fn conversion_size(
    width: u32,
    height: u32,
    decoded_w: usize,
    decoded_h: usize,
) -> Result<(u32, u32)> {
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err(E_FAIL.into());
    }
    let w = width.next_multiple_of(2);
    let h = height.next_multiple_of(2);
    if w as usize > decoded_w || h as usize > decoded_h {
        return Err(E_FAIL.into());
    }
    Ok((w, h))
}
#[test]
fn odd_patch_uses_even_nv12_crop_and_rejects_short_source() {
    assert_eq!(conversion_size(63, 55, 128, 128).unwrap(), (64, 56));
    assert!(conversion_size(63, 55, 62, 56).is_err());
    assert!(conversion_size(u32::MAX, 2, 32, 32).is_err());
}
fn dimensions(size: u64) -> Result<(usize, usize)> {
    let w = (size >> 32) as usize;
    let h = size as u32 as usize;
    if w == 0 || h == 0 || w > 4096 || h > 4096 || (w | h) & 1 != 0 || w * h > 4096 * 2304 {
        return Err(E_FAIL.into());
    }
    Ok((w, h))
}
fn rgba(nv: &[u8], w: usize, h: usize) -> Result<DecodedFrame> {
    use yuv::{YuvBiPlanarImage, YuvConversionMode, YuvRange, YuvStandardMatrix};
    let (y_plane, uv_plane) = nv.split_at_checked(w * h).ok_or(E_FAIL)?;
    let width = w as u32;
    let height = h as u32;
    let image = YuvBiPlanarImage {
        y_plane,
        uv_plane,
        y_stride: width,
        uv_stride: width,
        width,
        height,
    };
    let mut pixels = vec![0; w * h * 4];
    yuv::yuv_nv12_to_rgba(
        &image,
        &mut pixels,
        width * 4,
        YuvRange::Limited,
        YuvStandardMatrix::Bt601,
        YuvConversionMode::Balanced,
    )
    .map_err(|_| E_FAIL)?;
    Ok(DecodedFrame::new(pixels, width, height))
}

#[test]
fn nv12_range_and_truncation() {
    let pic = rgba(&[16, 235, 16, 235, 128, 128], 2, 2).unwrap();
    assert_eq!(&pic.data()[..8], &[0, 0, 0, 255, 255, 255, 255, 255]);
    assert!(rgba(&[0; 5], 2, 2).is_err());
}

#[cfg(test)]
fn red_idr() -> Vec<u8> {
    // Baseline 128x128 IDR, 64 uncompressed I_PCM macroblocks.
    let mut data = vec![
        0, 0, 0, 1, 103, 66, 192, 30, 244, 16, 35, 32, 0, 0, 0, 1, 104, 206, 60, 128, 0, 0, 0, 1,
        101, 184, 64, 160, 208,
    ];
    for i in 0..64 {
        if i > 0 {
            data.extend([13, 0]);
        }
        data.extend([81; 256]);
        data.extend([90; 64]);
        data.extend([240; 64]);
    }
    data.push(128);
    data
}

#[test]
fn replay_requires_matching_local_parameter_sets_and_bounded_history() {
    let data = red_idr();
    assert!(validated(&data).unwrap().1);
    assert!(!validated(&data[12..]).unwrap().1);
    assert!(!validated(&data[20..]).unwrap().1);
    let mut mismatch = data;
    mismatch[17] = 0x50; // PPS 1 instead of the IDR's PPS 0.
    assert!(!validated(&mismatch).unwrap().1);
    let mut history = History::default();
    let unit: Arc<[u8]> = Arc::from([1u8]);
    for i in 0..=MAX_HISTORY {
        history.record(unit.clone(), i == 0);
    }
    assert!(history.units.is_empty());
    history.record(unit.clone(), false);
    assert!(history.units.is_empty());
    history.record(unit.clone(), true);
    history.bytes = LIMIT;
    history.record(unit, false);
    assert!(history.units.is_empty());
}

#[test]
#[ignore = "requires D3D11 AVC hardware"]
fn predictive_device_loss_replays_without_duplicate_output() {
    reset_diagnostics();
    let idr = red_idr();
    let p1 = [0, 0, 0, 1, 65, 226, 66, 128, 131];
    let p2 = [0, 0, 0, 1, 65, 228, 130, 128, 131];
    let mut d = Decoder::configured(false).unwrap();
    for direct in [false, true] {
        let before = decoded_frames();
        let expected = d.decode(&idr).unwrap();
        d.decode(&p1).unwrap();
        d.lose_device_for_test();
        if direct {
            let Picture::Gpu(t) = d.texture(&p2, 128, 128).unwrap() else {
                panic!("missing GPU frame")
            };
            let pixels = crate::resident::readback(&t, 128, 128).unwrap();
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0] > 220 && p[1] < 35 && p[2] < 35));
        } else {
            assert_eq!(d.decode(&p2).unwrap().data(), expected.data());
        }
        assert!(!d.needs_keyframe());
        assert_eq!(decoded_frames() - before, 3);
        d.restart_at = None;
    }
    assert_eq!(diagnostics(), (2, 0));
    d.history = History::default();
    d.lose_device_for_test();
    assert!(d.decode(&p1).is_err() && d.needs_keyframe());
    assert!(d.decode(&[]).is_err() && !d.needs_keyframe());
    assert!(d.decode(&p2).is_err() && d.needs_keyframe());
    assert!(d.decode(&idr).is_ok() && !d.needs_keyframe());
    d.lose_device_for_test();
    assert!(d.decode(&idr).is_err() && d.needs_keyframe());
    assert_eq!(diagnostics(), (3, 4));
    d.restart_at = Some(Instant::now());
    assert!(d.decode(&idr).is_ok() && !d.needs_keyframe());
    assert_eq!(diagnostics(), (4, 4));
}

#[test]
#[ignore = "requires D3D11 AVC hardware"]
fn opt_in_yuv420_preserves_planes_fallback_and_restart() {
    fn check(frame: &Yuv420Frame) {
        assert_eq!((frame.width(), frame.height()), (128, 128));
        for y in 0..128 {
            assert_eq!(frame.luma_row(y).unwrap(), &[81; 128]);
        }
        for y in 0..64 {
            assert_eq!(frame.u_row(y).unwrap(), &[90; 64]);
            assert_eq!(frame.v_row(y).unwrap(), &[240; 64]);
        }
    }

    let idr = red_idr();
    let mut d = Decoder::with_converter(true, |_, _, _| Err(E_FAIL.into())).unwrap();
    let before = (decoded_frames(), CPU_FRAMES.get());
    assert!(!d.supports_yuv420());
    assert!(d.decode_yuv420(&idr).is_err());
    d.enable_yuv();
    assert!(d.supports_yuv420());
    check(&d.decode_yuv420(&idr).unwrap());

    // A failed odd-crop conversion must return the full, original NV12 picture.
    let p1 = [0, 0, 0, 1, 65, 226, 66, 128, 131];
    let Picture::Yuv(frame) = d.texture(&p1, 63, 55).unwrap() else {
        panic!("expected YUV fallback");
    };
    check(&frame);
    d.lose_device_for_test();
    let p2 = [0, 0, 0, 1, 65, 228, 130, 128, 131];
    check(&d.decode_yuv420(&p2).unwrap());
    assert!(d.supports_yuv420());
    assert_eq!(decoded_frames() - before.0, 3);
    assert_eq!(CPU_FRAMES.get(), before.1);

    d.reset();
    assert!(d.supports_yuv420());
    assert_eq!(d.decode(&idr).unwrap().data().len(), 128 * 128 * 4);
    assert!(matches!(d.texture(&p1, 128, 128).unwrap(), Picture::Gpu(_)));
}

#[test]
#[ignore = "requires D3D11 AVC hardware"]
fn direct_conversion_failure_recovers_same_picture() {
    let mut calls = 0;
    let mut decoder = Decoder::with_converter(true, move |surface, w, h| {
        calls += 1;
        if calls == 2 {
            assert_eq!((w, h), (64, 56));
            return Err(E_FAIL.into());
        }
        crate::resident::convert(surface, w, h)
    })
    .unwrap();
    let before = (decoded_frames(), CPU_FRAMES.get());
    assert!(matches!(
        decoder.texture(&red_idr(), 128, 128).unwrap(),
        Picture::Gpu(_)
    ));
    // Fail conversion of a predictive picture, then continue the same stream.
    let p1 = [0, 0, 0, 1, 65, 226, 66, 128, 131];
    let Picture::Cpu(frame) = decoder.texture(&p1, 63, 55).unwrap() else {
        panic!("expected CPU recovery");
    };
    assert_eq!((frame.width(), frame.height()), (128, 128));
    assert_eq!(frame.data().len(), 128 * 128 * 4);
    assert!(frame
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| p[0] > 250 && p[1] < 4 && p[2] < 4 && p[3] == 255));
    let p2 = [0, 0, 0, 1, 65, 228, 130, 128, 131];
    assert!(matches!(
        decoder.texture(&p2, 128, 128).unwrap(),
        Picture::Gpu(_)
    ));
    assert_eq!(decoded_frames() - before.0, 3);
    assert_eq!(CPU_FRAMES.get() - before.1, 1);
}

#[test]
#[ignore = "requires D3D11 AVC hardware"]
fn synthetic() {
    let mut data = red_idr();
    let mut d = Decoder::create().unwrap();
    let before = decoded_frames();
    assert!(d.decode(&[]).is_err());
    assert_eq!(decoded_frames(), before);
    // A dropped decoder releases its slot only after MFShutdown on its worker.
    let deadline = std::time::Instant::now() + WAIT;
    let mut slots = Vec::new();
    while slots.len() < MAX_WORKERS - 1 {
        if let Some(slot) = Slot::acquire() {
            slots.push(slot);
        } else {
            assert!(
                std::time::Instant::now() < deadline,
                "AVC worker cleanup timed out"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    assert!(Decoder::create().is_none());
    drop(slots);
    for blue in [false, true] {
        if blue {
            for b in &mut data[29..] {
                *b = match *b {
                    81 => 41,
                    90 => 240,
                    240 => 110,
                    x => x,
                };
            }
        }
        for frame in [
            &data[..],
            &[0, 0, 0, 1, 65, 226, 66, 128, 131],
            &[0, 0, 0, 1, 65, 228, 130, 128, 131],
            &[0, 0, 0, 1, 65, 230, 194, 128, 131],
        ] {
            let pic = d.decode(frame).unwrap();
            assert_eq!((pic.width(), pic.height()), (128, 128));
            assert!(pic
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[if blue { 2 } else { 0 }] > 250
                    && p[1] < 4
                    && p[if blue { 0 } else { 2 }] < 4
                    && p[3] == 255));
        }
    }
    d.reset();
    let pic = d.decode(&data).unwrap();
    assert!(pic.data()[2] > 250);
    assert_eq!(decoded_frames() - before, 9);
    assert_eq!(std::thread::spawn(decoded_frames).join().unwrap(), 0);
}
#[test]
fn malformed_and_limits() {
    for input in [
        &[][..],
        &[0, 0, 0, 0],
        &[0, 0, 0, 2, 65],
        &[0, 0, 1, 103],
        &[0, 0, 1, 255],
        &[0, 0, 0, 1],
    ] {
        assert!(annex(input).is_err());
    }
    assert!(annex(&vec![0; LIMIT + 1]).is_err());
    assert!(dimensions((4096u64 << 32) | 4096).is_err());
    assert!(dimensions((128u64 << 32) | 127).is_err());
    assert_eq!(
        annex(&[0, 0, 0, 2, 65, 128]).unwrap(),
        [0, 0, 0, 1, 65, 128]
    );
    let fixed = annex(&[0, 0, 1, 103, 66, 192, 30, 244, 16, 35, 32]).unwrap();
    assert_eq!(annex(&fixed).unwrap(), fixed);
}

#[test]
#[ignore = "requires WRT_TEST_AVC with 300 AUD-delimited pictures and D3D11 video"]
fn clip_timing() {
    let (bytes, starts) = clip();
    let mut decoder = Decoder::create().unwrap();
    let before = decoded_frames();
    let mut times = Vec::with_capacity(300);
    for span in starts.windows(2) {
        let start = std::time::Instant::now();
        let frame = decoder.decode(&bytes[span[0]..span[1]]).unwrap();
        times.push(start.elapsed());
        assert!(frame.width() >= 1920 && frame.height() >= 1080);
    }
    assert_eq!(decoded_frames() - before, 300);
    times.sort_unstable();
    eprintln!(
        "300 AVC pictures, p50 {:?}, p95 {:?}",
        times[149], times[284]
    );
}

#[cfg(test)]
pub(crate) fn clip() -> (Vec<u8>, Vec<usize>) {
    let bytes = std::fs::read(std::env::var_os("WRT_TEST_AVC").expect("set WRT_TEST_AVC")).unwrap();
    let mut starts: Vec<_> = bytes
        .windows(5)
        .enumerate()
        .filter_map(|(i, w)| (w == [0, 0, 0, 1, 9]).then_some(i))
        .collect();
    assert_eq!(starts.len(), 300);
    starts.push(bytes.len());

    (bytes, starts)
}

#[test]
#[ignore = "requires WRT_TEST_AVC and D3D11 video processor"]
fn resident_clip() {
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dxgi::{Common::*, *},
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let (bytes, starts) = clip();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
        {
            let mut engine = Engine::new().unwrap();
            let hwnd = CreateWindowExW(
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
            );
            assert!(!hwnd.is_null());
            let mut chain: Option<IDXGISwapChain1> = None;
            let mut times = Vec::new();
            let begin = std::time::Instant::now();
            for (i, pair) in starts.windows(2).enumerate() {
                let now = std::time::Instant::now();
                let data = annex(&bytes[pair[0]..pair[1]]).unwrap();
                let (_sample, surface, w, h) = engine.picture(&data).unwrap();
                let texture = crate::resident::convert(&surface, w as _, h as _).unwrap();
                let device = texture.GetDevice().unwrap();
                let swap = chain.get_or_insert_with(|| {
                    let factory: IDXGIFactory2 = device
                        .cast::<IDXGIDevice>()
                        .unwrap()
                        .GetAdapter()
                        .unwrap()
                        .GetParent()
                        .unwrap();
                    factory
                        .CreateSwapChainForHwnd(
                            &device,
                            HWND(hwnd),
                            &DXGI_SWAP_CHAIN_DESC1 {
                                Width: 1920,
                                Height: 1080,
                                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                                SampleDesc: DXGI_SAMPLE_DESC {
                                    Count: 1,
                                    Quality: 0,
                                },
                                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                                BufferCount: 2,
                                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                                ..Default::default()
                            },
                            None,
                            None,
                        )
                        .unwrap()
                });
                assert!(w >= 1920 && h >= 1080);
                let back: ID3D11Texture2D = swap.GetBuffer(0).unwrap();
                device.GetImmediateContext().unwrap().CopySubresourceRegion(
                    &back,
                    0,
                    0,
                    0,
                    0,
                    &texture,
                    0,
                    Some(&D3D11_BOX {
                        right: 1920,
                        bottom: 1080,
                        back: 1,
                        ..Default::default()
                    }),
                );
                swap.Present(0, DXGI_PRESENT(0)).ok().unwrap();
                times.push(now.elapsed());
                if i == 0 || i == 299 {
                    let pixels = crate::resident::readback(&texture, w as _, h as _).unwrap();
                    let mut nv = vec![0; w * h * 3 / 2];
                    surface
                        .cast::<IMF2DBuffer>()
                        .unwrap()
                        .ContiguousCopyTo(&mut nv)
                        .unwrap();
                    let reference = rgba(&nv, w, h).unwrap();
                    assert_eq!(pixels.len(), reference.data().len());
                    let error = pixels
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(reference.data().as_chunks::<4>().0.iter())
                        .map(|(a, b)| (0..3).map(|k| a[k].abs_diff(b[k]) as u64).sum::<u64>())
                        .sum::<u64>() as f64
                        / (w * h * 3) as f64;
                    eprintln!("frame {i} mean RGB error {error:.3}");
                    assert!(error < 5.);
                }
            }
            drop(chain);
            DestroyWindow(hwnd);
            times.sort_unstable();
            eprintln!(
                "300 GPU conversions + hidden DXGI presents incl two validation reads {:?}, submit p50 {:?} p95 {:?}",
                begin.elapsed(),
                times[149],
                times[284]
            );
        }
        MFShutdown().unwrap();
        CoUninitialize();
    }
}
