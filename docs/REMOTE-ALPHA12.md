# Remote Manager for Windows · Alpha 12

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.12/Remote-Manager-v0.1.0-alpha.12-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 11 baseline](REMOTE-ALPHA11.md)

## Using Direct GPU

1. In the Windows sign-in dialog choose **Direct GPU**, **Auto size**, **32 bit** and **Transport · Auto**. Classic remains the default. Use an authorized test server and verify its certificate.
2. Check **Advanced** for Direct GPU. The renderer needs one origin-mapped desktop and a complete initial AVC420 picture. If another path starts first, the session may stay on the compatibility renderer.
3. Scroll or move a window. Unchanged areas should retain their pixels. Auto size can request 720p, 900p or 1080p when the server supports Display Control. Resizing the local window scales the view independently.
4. If the server mixes codecs or requires extra surfaces, reconnect with **Auto GPU**. For rollback close the client and extract [Alpha 11](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-windows-v0.1.0-alpha.11) to a separate folder. Back up profiles first.

## What changed

The [IronRDP patch](../remote/experiments/connector-check/patch_egfx.py) forwards [validated AVC420 regions](../remote/experiments/connector-check/direct.rs.in) to a [D3D11 compositor](../remote/src/gui/compose.rs). Explicit rectangles use absolute coordinates in both textures. Without a region list, the patch copies from the decoded origin to the destination rectangle. Whole pictures can reuse the decoded texture. Partial frames use a new GPU texture and copy the previous desktop before applying changes. This costs GPU memory bandwidth but protects frames still being displayed. Skipping a queued frame does not discard its updates.

Between frames, reset and surface replacement invalidate old pending pictures. The first partial picture on a fresh surface starts from black. The UI clears stale dimensions, releases an active mouse drag during a frameless transition and recalculates the viewport. Automatic resizing uses the existing acknowledgement and timeout logic. The session still rejects malformed updates, mid-frame surface changes and unsupported operations. This release does not add multi-monitor Direct GPU or macOS RDP.

## Local Windows validation

Windows 11 client with an RTX 3060 Ti. The final release tests submitted a synthetic 1920×1080 AVC420 stream to the hidden Direct GPU presenter. Both runs used the same desktop and decoder. The partial run changed a centered 1280×720 rectangle.

| Updates | Samples | Median | p95 | Over 16.67 ms |
|---|---:|---:|---:|---:|
| Full | 300 | 1.32 ms | 1.49 ms | 1 |
| Partial | 300 | 1.80 ms | 1.95 ms | 0 |

- The same EGFX client and hidden presenter went from 1920×1080 to 128×128 and back without returning CPU-decoded frames. These are deliberately different aspect ratios.
- Encrypted reliable UDP loopback processed six hardware pictures and 169,688 graphics payload bytes on one channel, including a 128×128 to 160×144 reset, remap and partial updates. An unread texture was discarded at reset. Test-only readback checked resulting colors. Separate patterned texture tests verified offsets, gaps, clipping and unchanged pixels.
- 60 regular tests, 13 opt-in hardware and loopback tests and three preparation integrity tests passed. Release Clippy, formatting and the locked build passed. Cargo audit reported no warnings across 358 dependencies. The local EGFX patch remains project-maintained.
- The extracted ZIP passed all resolution presets with Direct GPU, transport and color selection, cancellation, compact layout on one display, password masking, split SSH input isolation and RDP certificate approval, rejection and hostname mismatch checks.
- Visible 60 FPS, a physical Windows Server login with live Display Control and a matched MSTSC comparison remain unverified. Hidden submission timings exclude display scanout and network latency.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
python -B remote/experiments/connector-check/test_prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha12-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
