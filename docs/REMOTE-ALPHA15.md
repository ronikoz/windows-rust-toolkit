# Remote Manager for Windows · Alpha 15

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.15/Remote-Manager-v0.1.0-alpha.15-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 14 baseline](REMOTE-ALPHA14.md)

## Windows Server 2022 results

**Live Direct2D recovery passed. Live AVC recovery is open. Neither client sustained 60 visible updates per second.** This Windows x64 prerelease leaves Classic as the default. Close the app and back up profiles before switching versions. For rollback use Alpha 14 in a separate folder.

### What changed

The Direct GPU setting now supplies planar YUV420 to IronRDP for codecs that require two views. The decoder preserves the original NV12 samples, including chroma, across conversion fallback and worker replacement. Direct texture presentation still requires suitable AVC420 frames. The server can choose another codec.

On the same lab server the previous RGB path negotiated graphics 8.1 with AVC unavailable. The new path negotiated 10.6 with AVC available. Changing the cache mode alone did not enable AVC. We kept the smaller cache. Neither a scrolling synthetic image nor a moving test bar produced decoded AVC pictures in Remote Manager. An available codec is insufficient evidence of use.

### Recovery evidence

An instrumented build injected a render-target error on the 40th fresh Direct2D update. The existing failure path discarded the target and retried. The next successful fresh draw was recorded 4.06 seconds later. The process, TCP port and connection creation time stayed unchanged. Visible frame IDs advanced from 2,555 to 2,770 in a subsequent three-second check. No physical GPU reset was attempted.

The Direct GPU fault trigger never ran against Windows Server because zero direct frames arrived. Hardware tests separately covered predictive decoder restart, YUV plane correctness, a missing desktop baseline, presenter replacement and an 11-picture encrypted loopback sequence. Do not treat loopback as evidence of live AVC recovery.

### Visible frame benchmark

Windows 11, RTX 3060 Ti driver 610.88, approximately 75 Hz desktop, host-only network, disposable one-vCPU Server 2022 VM. Both clients connected to the same guest account and displayed a 1280 × 720 desktop at 1:1. Remote Manager used Direct GPU requested, Auto transport and 60 FPS cap. MSTSC used 32-bit color. Both used their own negotiated codecs and transport. No client or server frame-rate registry changes were made.

| Client | Seconds | Samples/s | Source ID changes/s | Visible changes/s | Slowest full second | Longest observed hold |
|---|---:|---:|---:|---:|---:|---:|
| Alpha 15 final, run 1 | 61.01 | 74.91 | 76.93 | 26.18 | 17 | 347 ms |
| Alpha 15 final, run 2 | 61.01 | 74.98 | 74.80 | 23.52 | 3 | 667 ms |
| MSTSC, run 1 | 60.99 | 74.99 | 77.95 | 22.79 | 16 | 240 ms |
| MSTSC, run 2 | 60.99 | 74.98 | 66.83 | 7.07 | 0 | 1,989 ms |

Source rate estimates use the first and last observed IDs. All four windows had zero unreadable samples. The largest capture interval was 78 ms. The screen sampler can miss frames and measures the composed desktop before physical scanout. The initial sequence was MSTSC, two pre-change runs (24.86 and 20.51), then MSTSC. The two final runs followed codec work and a restart of the guest workload. Two invalid captures were excluded because of a gap and incorrect marker location. A single virtual server, different runs and variable guest scheduling prevent a claim of superiority.

### Contribute a comparable result

1. Use an authorized test desktop. Select **Direct GPU**, **720p**, **60 FPS** and **Transport · Auto**. Check Advanced and record the server's negotiated graphics version and the actual AVC counter. Repeat with MSTSC at the same viewport.
2. Draw a moving pattern with a unique increasing frame number per source paint. Target 80 paints/s. The lab encoded 16 bits as black and white cells along the top. Sample the center of each cell at display cadence. Avoid wraparound and discard obscured captures.
3. After warmup, record at least 61 seconds per run. Include repeated IDs in a CSV headed **timestamp_us,frame_id**. Use monotonic microseconds. Run **python -B remote/lab/motion_bench.py visible capture.csv**. Check the minimum full-second count and sampling gaps. Compare at least two runs per client in alternating order.
4. Run **python -B -m unittest discover -s remote/lab -p test_motion_bench.py** to check the analyzer. Share aggregate results through the [contributor guide](../CONTRIBUTING.md). No private recordings or server identifiers.

For development only, build with **cargo rustc --locked --release --manifest-path remote/embedded/Cargo.toml -- -C debug-assertions=yes**. Set WRT_RDP_METRICS=1 and either WRT_LAB_D2D_LOSS=1 for the Direct2D probe or WRT_LAB_LOSS_AT=40 for the 40th direct AVC callback. Use a fresh process and a single test session. Inspect wrt-d2d marker times and wrt-recovery counters under the temporary directory. The normal release binary excludes fault injection. Turn off overrides before measuring performance.

### Verification

64 regular Rust tests, 22 separate hardware tests, seven analyzer tests and the contributor guide's synthetic XML test passed. Release Clippy and Cargo audit passed. Live AVC decoder recovery, controlled physical server tests and sustained visible 60 FPS remain pending.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
python -B remote/experiments/connector-check/test_prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha15-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a physical follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
