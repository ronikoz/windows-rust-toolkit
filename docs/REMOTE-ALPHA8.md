# Remote Manager · Windows Alpha 8

This unsigned Windows x64 prerelease defaults to TCP and bitmap rendering. See [launch instructions](../remote/README.md#try-the-windows-experiments) to test either experiment in a lab. The Mac SSH preview is unchanged.

## Reading Advanced view

- **Queued** counts updates handed to the UI. **Drawn** counts successful Direct2D submissions with new damage. Rates update during motion. Neither measures monitor scanout.
- **EGFX** follows a server graphics reset. A D3D11 video device and Media Foundation decoder must initialize before offering AVC420. The server selects the actual codec. Lower color depths retain classic graphics. AVC444 is unavailable.
- **+ UDP** means IronRDP reports an active dynamic channel on reliable UDP. TCP remains in use for setup, authentication and control. The TCP rate and RTT cannot describe total traffic once UDP carries graphics.

## Failure handling

UDP targets the authenticated TCP peer and port. Strict certificate verification permits a session exception for the exact TCP certificate. Auxiliary authentication networking remains disabled. Setup has a four-second limit and one reliable UDP attempt. If setup fails the client declines the tunnel. If a routed channel breaks, reconnect with UDP disabled. The client avoids replaying uncertain traffic.

The decoder limits input to 8 MiB per access unit, checks dimensions and uses up to four decoder workers per process. Unsupported streams or decoder errors can interrupt graphics. Restart normally for the bitmap path. The desktop limit is 3840×2160. Windows installations missing Media Foundation are untested. To roll back, close the client and use the [Alpha 7 package](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-windows-v0.1.0-alpha.7).

## Live Windows comparison

Two isolated Windows Server 2022 guests ran with one virtual CPU each and 3D acceleration disabled. The same server provided a moving desktop. The final Windows executable matched the package binary by SHA-256. During approximately 15 seconds per client the sampler recorded the following.

| Client | Observed changes / samples | Process CPU time | Private memory |
|---|---:|---:|---:|
| Microsoft mstsc | 243 / 247 | 469 ms | 199.7 MiB |
| Remote Manager Alpha 8 | 108 / 231 | 156 ms | 27.4 MiB |

Remote Manager used less process CPU and memory while showing fewer observed changes. The sampler checked every eighth pixel along one scanline for a moving red marker against a green background. It requested a 16 ms sleep between captures but achieved only about 15–16 samples/s. The scanlines and viewport sizes differed. A Run dialog partially overlapped the final client and only 212 of 231 samples had a visible marker, versus 246 of 247 for MSTSC. The embedded motion area measured about 668×375. The harness cycled to the 60 FPS setting without independent confirmation of the negotiated cadence. These results cannot establish a performance win or sustained live 60 FPS.

An early hybrid build disconnected while passing tunnel traffic to the dynamic channel handler. Alpha 8 skips empty control-only payloads and sends replies on the validated inbound tunnel even after a declined channel creation or close. The retry and final build both displayed motion with UDP enabled. UDP traffic was observed in both directions on the isolated server. Counters increased by only 341 inbound and 287 outbound bytes over three eight-second intervals. No comparable TCP byte measurement was collected. There is no evidence that graphics moved to UDP. The virtual client could not validate physical GPU decoding. A TCP-only control connected, but an overlay invalidated its motion sample.

Next run the signed-in client on a physical GPU with matched viewports, frame identifiers and presentation timing on a 60 Hz or faster display. Verify the graphics channel route and AVC codec independently before comparing bandwidth under added latency or loss.

## Native decoding and display test

The same 300-frame synthetic 1920×1080 AVC clip ran through the native D3D11-backed Microsoft decoder, DXGI surface readback, CPU color conversion and a hidden Direct2D target. Scalar conversion reached 51.0 submissions/s. Vectorized conversion reached 74.6–81.9/s in four runs. On the release candidate p50 was 12.55 ms and p95 was 14.67 ms. Two frames exceeded 16.67 ms. This test excludes network delivery, actual RDP composition and scanout. A separate test fed encoded EGFX messages to the graphics client and verified composited pixels.

## Reproduce

Use the repository Windows build environment and a fresh PowerShell window. FFmpeg with libx264 generates the test fixture only. The executable uses native Windows APIs.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --locked --release --manifest-path $m
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha8-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The default suite passed 51 tests. Five opt-in graphics tests passed. The GUI harness separately drives the SSH fixture. Folder and tab interactions, UI Automation, two SSH sessions, input isolation, certificate acceptance and refusal, wrong-host rejection and downgrade rejection passed. Cargo audit found no advisories in the locked Windows client at test time.
