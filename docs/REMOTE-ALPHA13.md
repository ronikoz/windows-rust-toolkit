# Remote Manager for Windows · Alpha 13

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.13/Remote-Manager-v0.1.0-alpha.13-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 12 baseline](REMOTE-ALPHA12.md)

## Using automatic fallback

Classic remains the default. To try the experiment, select a single RDP desktop, choose **Acceleration · Direct GPU**, **32 bit**, **Auto size** and **Transport · Auto**, then connect. Open **Advanced** to see which renderer is drawing the pane. Leave the session open when the label changes.

- When a drawing command such as a solid fill needs CPU composition, the client copies the latest desktop from the GPU and applies the change in order. Partial updates preserve the gaps between changed rectangles. The next eligible full AVC420 desktop can restore Direct GPU.
- If GPU color conversion fails after decoding, the client converts that same picture in system memory. It keeps the decoder's reference frames for subsequent pictures.
- If only presentation fails, the pane tries Direct2D or GDI with a readable copy and can retry direct presentation after two seconds. A blank **Display unavailable** pane means the current texture could not be displayed. Pause input until the desktop returns.

The renderer can change without another login or a transport switch. Compatibility rendering can cost extra memory transfers. A server sending only partial updates may stay in compatibility mode. Invalid graphics data, unsupported commands, decoder loss, an unavailable snapshot required for composition or transport failure can still end the session. Use **Auto GPU** for CPU composition or **Classic** for the conservative path. To roll back, close the app and extract the Alpha 12 ZIP into a separate folder. Keep a backup of the profile folder.

## Local validation

Windows 11 with a GeForce RTX 3060 Ti. The release suite passed 61 ordinary tests, 17 separately selected hardware tests and three preparation checks. The patched EGFX suite passed 95 tests. Cargo audit checked 358 locked dependencies with warnings denied.

| Check | Observed result |
|---|---|
| Encrypted UDP loopback | One channel carried 274,237 graphics payload bytes across nine hardware-decoded pictures. The desktop resized from 128 × 128 to 160 × 144. The test checked all 23,040 pixels after a mixed update and confirmed the ninth frame returned to Direct GPU. |
| Predictive video | Forced GPU conversion failure on picture two. Six pictures required six decodes including partial updates and recovery. |
| 1080p direct submissions | 300 full pictures took 1.25 ms median and 1.33 ms p95, with one over 16.67 ms. 300 partial updates took 1.57 ms median and 1.77 ms p95, with none over budget. |

These timings measure local submission work. They exclude network delay and visible refresh. Failure injection exercised recovery without physically removing a GPU. Live server fallback, visible 60 FPS and a matched physical MSTSC comparison remain unverified.

The [EGFX adapter](../remote/experiments/connector-check/) prepares a separate patched dependency. The [session renderer](../remote/src/gui/egfx.rs) handles decoded pictures and the [pane](../remote/src/gui/paint.rs) handles presentation.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
python -B remote/experiments/connector-check/test_prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha13-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
