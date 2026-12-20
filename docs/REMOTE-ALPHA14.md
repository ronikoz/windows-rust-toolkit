# Remote Manager for Windows · Alpha 14

[Download unsigned x64 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.14/Remote-Manager-v0.1.0-alpha.14-windows-x64-unsigned.zip) · [Settings](../remote/README.md#try-the-windows-experiments) · [Alpha 13 baseline](REMOTE-ALPHA13.md)

## Recovering the desktop without reconnecting

For one RDP desktop, select **Direct GPU**, **32 bit**, **Auto size** and **Transport · Auto**. Classic remains the default. Check **Advanced** for the current renderer. If the display freezes or clears, pause input. The connection may still be accepting commands.

### What happens during a failure

- The [presenter](../remote/src/gui/direct.rs) discards resources tied to a lost device and can rebuild on a healthy replacement. The Alpha 13 Direct2D and GDI fallback paths remain available for readable textures.
- The [AVC decoder](../remote/src/gui/avc.rs) retains up to 120 compressed pictures or 8 MiB per decoder in memory. Replay starts at an independent H.264 picture with matching parameter sets. Exceeding either limit discards the history until the next valid starting point.
- After a worker failure the client can replay reference pictures on a new worker and retry the current picture once. Replay output stays off screen. Restart attempts have a one-second cooldown. When history is unavailable, the decoder needs a new independent picture.
- The [desktop compositor](../remote/src/gui/egfx.rs) withholds partial Direct GPU pictures when the old desktop is lost. The [session](../remote/src/gui/rdp_session.rs) can request up to three redraws at least two seconds apart using negotiated server capabilities. A redraw cannot guarantee an independent video frame. A complete desktop and valid decoder references are both needed.

Persistent driver failure, missing independent pictures, unsupported commands, malformed data and transport loss can still stall or end a session. If the desktop remains unavailable, reconnect using Classic. To roll back, close Remote Manager and extract Alpha 13 to a separate folder. Back up profiles first.

## Local validation

Windows 11, NVIDIA GeForce RTX 3060 Ti, driver 610.88. Three preparation checks, 63 regular Rust tests and 20 hardware tests passed. Formatting, release Clippy with warnings denied and Cargo audit of 358 locked packages passed.

| Check | Result |
|---|---|
| Encrypted UDP loopback | 343,919 graphics payload bytes and 11 pictures on one channel. After resize and compatibility fallback, picture 10 recovered from injected device loss and picture 11 applied a blue patch over the recovered red desktop. |
| Predictive decoding | CPU and texture paths recovered reference pictures without duplicate output. Tests also covered unavailable history, immediate acceptance of a new independent picture and restart throttling. |
| Lost desktop | Two partial updates stayed off screen until the next complete 1080p picture. A separate test checked the retry count and spacing. |
| Presentation | Injected removal invalidated stale resources. A second hardware D3D11 device supplied the replacement texture. |
| Local 1080p submissions | 300 full pictures took 1.33 ms median and 1.61 ms p95, with one over 16.67 ms. 300 partial updates took 1.87 ms median and 2.04 ms p95, with none over budget. |

Failure injection exercised real GPU resources without resetting the Windows display driver. The encrypted test uses local graphics traffic. Live server redraw behavior, physical driver failure, sustained visible 60 FPS and a matched MSTSC comparison remain unverified.

## Reproduce

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
python -B remote/experiments/connector-check/test_prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha14-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
$env:WRT_RDP_GPU_COLOR = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
