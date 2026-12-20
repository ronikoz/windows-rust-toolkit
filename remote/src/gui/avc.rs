//! Local AVC420 decoder. All COM references live on one MTA thread.
use ironrdp_egfx::decode::{DecodedFrame, DecoderError, DecoderResult, H264Decoder};
use std::{
    mem::ManuallyDrop,
    sync::mpsc::{sync_channel, Receiver, SyncSender},
    time::Duration,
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
    static DECODED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Successful AVC pictures returned on this calling thread across all decoders.
pub fn decoded_frames() -> u64 {
    DECODED.get()
}

pub struct Decoder {
    input: SyncSender<(bool, Vec<u8>)>,
    output: Receiver<Result<DecodedFrame>>,
    failed: bool,
    reset_pending: bool,
}
impl Decoder {
    pub fn create() -> Option<Box<dyn H264Decoder>> {
        Self::start().map(|d| Box::new(d) as _)
    }
    fn start() -> Option<Self> {
        let slot = Slot::acquire()?;
        let (input, rx) = sync_channel::<(bool, Vec<u8>)>(1);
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
                        if ready.send(()).is_ok() {
                            while let Ok((reset, bytes)) = rx.recv() {
                                if reset {
                                    drop(engine);
                                    let Ok(new) = Engine::new() else { break };
                                    engine = new;
                                }
                                let result = engine.frame(&bytes);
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
            failed: false,
            reset_pending: false,
        })
    }
}
impl H264Decoder for Decoder {
    fn decode(&mut self, data: &[u8]) -> DecoderResult<DecodedFrame> {
        let bytes = annex(data)?;
        if self.failed {
            return Err(DecoderError::msg("AVC decoder requires reset"));
        }
        self.failed = true;
        self.input
            .try_send((std::mem::take(&mut self.reset_pending), bytes))
            .map_err(|_| DecoderError::msg("AVC worker unavailable"))?;
        let frame = self
            .output
            .recv_timeout(WAIT)
            .map_err(|_| DecoderError::msg("AVC worker stalled"))?
            .map_err(|e| DecoderError::new("MF AVC420", e))?;
        self.failed = false;
        DECODED.set(decoded_frames().saturating_add(1));
        Ok(frame)
    }
    fn reset(&mut self) {
        if !self.failed {
            self.reset_pending = true;
            return;
        }
        self.failed = true;
        if let Some(next) = Self::start() {
            *self = next
        }
    }
}

fn annex(data: &[u8]) -> DecoderResult<Vec<u8>> {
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
    while let Some(start) = starts.next() {
        count += 1;
        let h = *out.get(start + 3).ok_or_else(bad)?;
        if count > 4096 || h & 128 != 0 || !matches!(h & 31, 1 | 5..=12) {
            return Err(bad());
        }
        if h & 31 == 7 {
            let end = starts.peek().copied().unwrap_or(out.len());
            let nal = out.get(start + 4..end).ok_or_else(bad)?;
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
        return Ok(fixed);
    }
    Ok(out)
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
    unsafe fn frame(&mut self, data: &[u8]) -> Result<DecodedFrame> {
        let sample = MFCreateSample()?;
        let b = MFCreateMemoryBuffer(data.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        b.Unlock()?;
        b.SetCurrentLength(data.len() as u32)?;
        sample.AddBuffer(&b)?;
        sample.SetSampleTime(self.time)?;
        sample.SetSampleDuration(333333)?;
        self.time += 333333;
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
            let buffer = s.ok_or(E_FAIL)?.GetBufferByIndex(0)?;
            let _surface = buffer.cast::<IMFDXGIBuffer>()?;
            let planar = buffer.cast::<IMF2DBuffer>()?;
            let (w, h) = dimensions(
                self.m
                    .GetOutputCurrentType(0)?
                    .GetUINT64(&MF_MT_FRAME_SIZE)?,
            )?;
            let len = w * h * 3 / 2;
            if planar.GetContiguousLength()? as usize != len {
                return Err(E_FAIL.into());
            }
            let mut nv = vec![0; len];
            planar.ContiguousCopyTo(&mut nv)?;
            return rgba(&nv, w, h);
        }
        Err(E_FAIL.into())
    }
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

#[test]
#[ignore = "requires D3D11 AVC hardware"]
fn synthetic() {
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
    let bytes = std::fs::read(std::env::var_os("WRT_TEST_AVC").expect("set WRT_TEST_AVC")).unwrap();
    let mut starts: Vec<_> = bytes
        .windows(5)
        .enumerate()
        .filter_map(|(i, w)| (w == [0, 0, 0, 1, 9]).then_some(i))
        .collect();
    assert_eq!(starts.len(), 300);
    starts.push(bytes.len());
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
