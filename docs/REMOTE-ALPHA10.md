# Remote Manager for Windows · Alpha 10

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.10/Remote-Manager-v0.1.0-alpha.10-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 9 baseline](REMOTE-ALPHA9.md)

## What runs in the app

Normal launch keeps classic TCP. With `WRT_RDP_GFX=1` and 32-bit color, the client offers the graphics channel. An unset or `auto` UDP preference offers reliable multitransport only with that channel. TCP carries the initial connection. The server must request reliable UDP, the tunnel must authenticate against the original identity and Soft-Sync must route the channel. One bounded opening attempt (four seconds) avoids repeated stalls. A declined or failed opening leaves TCP in use. After migration, a failed tunnel can require reconnecting. This policy selects at negotiation time. It does not switch transports based on measured bandwidth.

With `WRT_RDP_GPU_COLOR=1`, the D3D11 video processor converts a hardware AVC420 decoder surface directly into an RGBA render target. The worker retains the sample during conversion and falls back to the original conversion on the same picture if this fails. IronRDP's live compositor still needs RGBA in system memory for partial updates and surface operations. The live path therefore reads the texture back and updates the persistent Direct2D bitmap. Direct texture-to-swap-chain presentation remains a hardware test until mixed updates, surface changes and recovery can be handled without stale pixels.

## Local hardware results

Windows 11 client with an RTX 3060 Ti. Synthetic 1920×1080 AVC420 clip, 300 frames per run, hidden window, uncapped submission. Both modes use hardware decode. Runs alternated in order CPU, GPU, GPU, CPU, CPU, GPU.

| Color conversion through Direct2D submission | Frames submitted per second | p95 time per run | Above 16.67 ms |
|---|---|---|---|
| CPU | 83.0 / 82.9 / 79.8 | 13.06 / 13.20 / 14.33 ms | 12 of 900 |
| GPU with readback | 141.2 / 138.5 / 142.9 | 7.66 / 8.68 / 7.68 ms | 3 of 900 |

The independent GPU-resident test submitted 300 decoded pictures to a hidden DXGI swap chain with a median of 1.68 ms and p95 of 1.90 ms. Validation read back the first and last converted textures separately. Mean absolute RGB channel differences from the CPU reference were 2.16 and 2.33 on a 0–255 scale. The images are not pixel-identical. Hidden presentation can be occluded and timings include driver queueing. These tests measure submission cost. Visible FPS, live physical GPU performance over RDP and a matched MSTSC comparison remain pending.

56 regular tests and eight opt-in hardware and loopback tests passed. Encrypted loopback carried 50,013 graphics payload bytes and decoded two hardware frames. Format, release Clippy and locked build passed. Cargo audit reported no warnings across 358 dependencies. No new dependency or lockfile change.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha10-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
foreach ($mode in 0,1,1,0,0,1) {
    $env:WRT_RDP_GPU_COLOR = "$mode"
    cargo test --release --locked --manifest-path $m native_avc_to_direct2d -- --ignored --nocapture
}
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
