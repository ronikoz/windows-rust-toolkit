# Remote Manager for Windows · Alpha 11

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.11/Remote-Manager-v0.1.0-alpha.11-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 10 baseline](REMOTE-ALPHA10.md)

## Using Direct GPU

Start with a fixed 1080p desktop, 32-bit color, 60 FPS and Auto transport. Click Acceleration twice from Classic. Verify the warning and connect to an authorized lab server. The Advanced renderer field should say **Direct GPU**. The transport field is independent. **GFX/UDP** confirms receipt of graphics payload over reliable UDP.

If the server sends partial updates, use **Auto GPU**. Choose **Classic** for maximum compatibility. Closing the app and starting the [Alpha 10 build](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-windows-v0.1.0-alpha.10) restores the previous renderer. Back up your profiles first.

## How it works

The Windows build applies a reproducible patch to IronRDP EGFX 0.6.0 during preparation. The source archive and generated tree are checked by hash. See [patch logic](../remote/experiments/connector-check/patch_egfx.py) and [eligibility checks](../remote/experiments/connector-check/direct.rs.in). The original MIT and Apache licenses remain in the notices.

Only an open frame with one mapped, unscaled desktop surface at the origin and complete AVC420 region coverage qualifies. The decoder worker converts the Media Foundation NV12 surface to a D3D11 RGBA texture on the same device. EndFrame makes the latest texture available to the RDP worker. The bounded UI queue carries that texture with an empty CPU pixel buffer. The pane uses a D3D11 video processor and DXGI swap chain for scaling and presentation. CPU work remains for protocol processing, UI and scheduling.

After direct rendering starts, the CPU desktop is stale. Unsupported operations stop the session to avoid displaying old pixels. Direct mode intentionally forgoes automatic desktop size changes. Neither ordinary desktop updates nor software codecs receive this readback bypass. This build does not add macOS RDP.

## Verified locally

Windows 11 client with RTX 3060 Ti. A synthetic 1920×1080 AVC420 clip ran through the EGFX processor, hardware decoder and hidden pane presenter. All 300 submissions completed without a CPU-decoded frame or queued bitmap. Median submission time was **1.58 ms**, p95 **2.11 ms**, with one submission over 16.67 ms. The test includes local packet construction and excludes the live network, visible display scanout and user input delay.

- Encrypted reliable UDP loopback delivered 50,013 graphics payload bytes per mode. Two generated pictures reached the direct texture path and two reached the compatibility compositor in separate runs. Only the test reads direct textures back to check their colors.
- A one-pixel gap in coverage and an unsupported reset were rejected after direct activation. Hardware checks included scaling, resize, retained chrome and redraw accounting.
- 57 regular tests, 11 opt-in tests and two dependency preparation tests passed. Release Clippy and the locked build passed. Cargo audit reported no warnings across 358 dependencies. Local patch behavior requires separate review.
- The extracted Windows ZIP passed the RDP acceleration and transport controls, color compatibility, cancellation, compact layout on one display, UI Automation password masking, two concurrent SSH sessions, split input isolation and RDP TLS rejection, approval and hostname mismatch tests.
- A physical Windows Server login using Direct GPU, sustained visible 60 FPS and a matched MSTSC comparison remain unverified.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha11-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
