# Remote Manager for Windows · Alpha 16

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-v0.1.0-alpha.16-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 15 baseline](REMOTE-ALPHA15.md)

## What changed

- **Live AVC444 recovery.** The Windows client now asks a compatible peer to restart graphics negotiation when the compatibility decoder loses its reference history. The RDP connection stays open.
- **Frame pacing.** Pending frames shorten socket waits to the presentation deadline. A full UI queue gets one earlier retry and the client avoids counting that retry twice as network congestion. Regression tests exercise the timing rules. The lab did not isolate a speedup from this change.
- **Advanced diagnostics.** [Read the counters](../remote/README.md#reading-performance-diagnostics) for draw rate, cap, queue delay, renderer, video pictures, direct textures, restarts and failed submissions. Local CSV logging remains optional.

## How AVC was selected

The client requested Direct GPU with Auto color, 720p, a 60 FPS cap and Auto transport. The host was Windows 11 with an RTX 3060 Ti. The disposable one-vCPU Windows Server 2022 guest used a host-only adapter. Inside the checkpointed guest we enabled [AVC444 preference](https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-terminalserver) and used [Microsoft’s 60 FPS setting](https://learn.microsoft.com/en-us/troubleshoot/windows-server/remote/frame-rate-limited-to-30-fps). After restarting the guest we verified AVC444ModePreferred=1 and DWMFRAMEINTERVAL=15. The toolkit makes neither policy change. Classic remains the default.

Alpha 15 negotiated AVC support but received no AVC pictures in its lab. With the changed guest settings we observed graphics 10.6 and actual AVC444 frames. Both settings changed together. This does not isolate which change was necessary, and a client cannot guarantee codec selection. The AVC444 path used the hardware decoder and compatibility compositor. It did not exercise direct AVC420 texture presentation.

## Decoder failure and fix

A diagnostic build injected a worker failure during a live authenticated RDP session. At submission 40 the worker restarted and replayed its short history. At 180 the saved history had exceeded the 120-picture bound. The original implementation kept the socket open but stopped drawing. Failed submissions rose above 500 while the decoded count stalled.

The corrected client acknowledges the completed frame first. It can then request a graphics reset on the same dynamic channel for supported versions 10.3 through 10.7. The client limits this to two requests per pipeline, avoids interrupting direct composition and retains the existing 8 MiB or 120-picture replay bound. A peer can still fail to deliver a usable picture. Pause input if the desktop freezes.

Repeating the fault at 180 produced one failed submission and one successful restart. The same client process, TCP port and connection creation time persisted. The visible marker advanced from 15,630 to 18,244 across 2,625 readable samples in 35 seconds. Advanced later showed 816 decoded pictures and zero direct textures. This was an injected failure on real server traffic. The display driver was never reset.

## 720p release benchmark

The release executable and Microsoft MSTSC used the same server, account and 1:1 viewport. The moving bar carried an increasing binary frame ID. The source targeted 80 paints/s. The measurements below count changes seen by a desktop sampler, including repeated samples in the denominator. P95 is the 95th percentile between successive changes excluding the two incomplete edge intervals.

| Run order | Visible changes/s | Capture Hz | P95 interval | Longest observed hold | Minimum changes in a full second |
|---|---:|---:|---:|---:|---:|
| Alpha 16, first | 11.69 | 74.88 | 187 ms | 1,655 ms | 0 |
| MSTSC, first | 11.13 | 74.99 | 213 ms | 1,200 ms | 1 |
| MSTSC, second | 12.82 | 74.93 | 160 ms | 387 ms | 7 |
| Alpha 16, second | 16.85 | 74.98 | 132 ms | 1,134 ms | 2 |

All four windows lasted about 61 seconds with zero unreadable samples. None of the full seconds reached 60 changes. The sender advanced at roughly 69–75 IDs/s over these windows. Capture gaps reached 67 ms and can hide updates. Codec use by MSTSC was not independently confirmed. Guest contention was not isolated. This small sample cannot establish superiority, physical scanout rate or the cause of every long gap. Do not compare directly to Alpha 15’s different server settings.

For rollback close the app, back up profiles and extract Alpha 15 in a separate folder. This is an unsigned Windows x64 prerelease.

### Contribute a comparable result

1. Use an authorized test desktop. Select **Direct GPU**, **720p**, **60 FPS** and **Transport · Auto**. Check Advanced and record the server's negotiated graphics version and the actual AVC counter. Repeat with MSTSC at the same viewport.
2. Draw a moving pattern with a unique increasing frame number per source paint. Target 80 paints/s. The lab encoded 16 bits as black and white cells along the top. Sample the center of each cell at display cadence. Avoid wraparound and discard obscured captures.
3. After warmup, record at least 61 seconds per run. Include repeated IDs in a CSV headed **timestamp_us,frame_id**. Use monotonic microseconds. Run **python -B remote/lab/motion_bench.py visible capture.csv**. Check the minimum full-second count and sampling gaps. Compare at least two runs per client in alternating order.
4. Run **python -B -m unittest discover -s remote/lab -p test_motion_bench.py** to check the analyzer. Share aggregate results through the [contributor guide](../CONTRIBUTING.md). No private recordings or server identifiers.

For development only, build with **cargo rustc --locked --release --manifest-path remote/embedded/Cargo.toml -- -C debug-assertions=yes**. Set WRT_RDP_METRICS=1 and either WRT_LAB_D2D_LOSS=1 for the Direct2D probe or WRT_LAB_LOSS_AT=40 for the 40th attempted AVC submission on either graphics path. Use a fresh process and a single test session. Inspect wrt-d2d marker times and wrt-recovery counters under the temporary directory. The normal release binary excludes fault injection. Turn off overrides before measuring performance.

### Verification

72 regular Windows Rust tests, 23 hardware tests, eight analyzer tests and three preparation checks passed. Coverage includes an acknowledged frame before the graphics reset, fresh capability confirmation, bounded reset attempts, decoder failure on both render paths, fragmented input, delayed frames, queue backpressure and idle counters. Formatting and release Clippy passed. Live AVC420 direct-texture recovery, a physical server comparison and sustained 60 FPS remain open.

The extracted Windows ZIP passed GUI automation, dual SSH and RDP certificate checks. Cargo audit passed with warnings denied across 358 dependencies. After testing we restored the guest checkpoint and verified power-off, internal networking and cable disconnection.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
python -B remote/experiments/connector-check/test_prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha16-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a physical follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
