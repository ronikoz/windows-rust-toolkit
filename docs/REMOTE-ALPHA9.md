# Remote Manager for Windows · Alpha 9

[Get the unsigned x64 build](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-windows-v0.1.0-alpha.9) · [Launch options](../remote/README.md#try-the-windows-experiments) · [Roll back to Alpha 8](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-windows-v0.1.0-alpha.8)

## Recommended settings

Start normally for TCP and bitmap graphics. Choose Auto size, 32-bit color and the 60 FPS cap for a motion test. If updates are choppy, compare a lower resolution before changing transport. Keep automatic quality enabled for everyday use. The client cannot raise the server's frame rate.

For an isolated test, launch with WRT_RDP_GFX and WRT_RDP_UDP both set to 1. With no hardware decoder the client can now offer software graphics V8. This can consume more CPU than classic bitmaps. If a routed channel fails, close the app and reconnect normally. To roll back, quit the app and extract the previous ZIP in a separate folder.

## What changed

The worker posts a window message after it successfully queues a frame. The UI drains the bounded queue and invalidates only affected panes. The timer remains available for recovery and other session events. A single pending frame limits backlog. The worker retains accumulated damage when the queue is busy.

An isolated Windows message-queue test used 240 attempted updates at 60 Hz in each of four alternating runs. Timer polling serviced 160 and 159 updates with 17.08 and 16.70 ms median wait. Posted notifications serviced 240 in both runs with 0.116 and 0.115 ms median wait. The harness uses a dedicated thread queue and no visible window. It excludes RDP, decoding and painting. Run it with `python -B remote/lab/measure-frame-wake.py`.

## Local motion counters

Set WRT_RDP_METRICS to 1 in the shell used to launch the client. It records numeric samples only for new Direct2D draws. The optional writer creates a new local CSV under %TEMP%, never overwrites a file, stops after 1,800 rows and can skip rows if its small queue fills. Existing files, reconnects using the same index or unavailable Direct2D can mean no new samples. Close the client and remove the CSV when finished. No hostnames, credentials, input, screen pixels or external telemetry are collected by this writer.

| Column | Meaning |
|---|---|
| elapsed_ms | Interval including any pauses until the next successful draw |
| queued, drawn | Updates received by the UI and successful Direct2D submissions with fresh damage |
| mean_us, peak_us | Time from queueing the newest update to Direct2D submission, including UI work. Display scanout and network latency are excluded. |
| cap | Client frame limit at the last update |
| gfx, udp | Graphics reset seen and reliable UDP dynamic channel in use |
| udp_gfx_bytes | Cumulative accepted graphics-channel fragment bytes on reliable UDP. Excludes channel headers, control-only traffic and other channels. Includes graphics setup messages. |
| avc_frames | Cumulative successful native AVC picture returns on this RDP worker |

Use differences between successive counter values during motion. Seeing both counters increase is evidence of activity in both paths, but does not associate each decoded picture with a specific transport.

## Windows Server comparison

The client and server were isolated single-vCPU guests with 3D acceleration off. The moving marker filled a 668×375 test viewport. Each warmed observation lasted about 15 seconds. The sampling window and guest scheduling varied between runs. Each change is a different observed marker position. This can miss frames, especially under CPU pressure. These counts are not FPS.

| Client and path | Observed marker changes | Samples per second | Process CPU ms per trial |
|---|---:|---:|---:|
| Microsoft MSTSC | 36 / 105 | 54.28 / 50.40 | 156 / 547 |
| Alpha 8 TCP | 137 / 174 | 47.57 / 43.39 | 78 / 63 |
| Alpha 9 TCP | 90 / 212 | 51.26 / 41.16 | 234 / 203 |
| Alpha 9 software EGFX with UDP | 146 / 104 | 41.20 / 39.43 | 969 / 953 |

The 60 Hz workload produced roughly 47–52 server paints/s in separate, unsynchronized intervals. This rules out demonstrating 60 unique source frames/s in these runs. The two Alpha 9 TCP runs varied widely. The software EGFX mode cost more CPU and did not produce more observed movement than TCP overall. Keep TCP as the default. These two trials per path cannot establish superiority over MSTSC or a live improvement over Alpha 8.

During the two hybrid motion windows the client recorded 141 and 101 Direct2D submissions, 9.90 and 7.01 per second. The graphics counter advanced by 31,534 and 22,295 bytes respectively. These are verified graphics payloads, independent of UDP port counters. Mean queue-to-submission times were 17.72 and 18.75 ms. Startup periods without a visible marker were excluded.

The hybrid session used the release executable with a verified SHA-256. The configured cap was 60. Its graphics-over-UDP counter rose from 33,054 to 378,733 bytes during the recorded session. The AVC counter stayed at zero, consistent with the VM using software graphics. The first startup sample saw no motion and was excluded. No total bandwidth comparison is available.

## Native GPU and encrypted loopback

A separate Windows host test started an ephemeral TLS server on loopback, selected reliable UDP via IronRDP Soft-Sync and sent encoded AVC420 graphics PDUs. The client attributed 50,013 bytes to the graphics channel. The Media Foundation decoder returned two pictures backed by DXGI surfaces. The test checked every pixel of both 128×128 regions after composition, including a red-to-blue transition. The server messages and channel setup were generated fixtures. This test excludes Windows sign-in, live server codec selection and physical display scanout.

For a synthetic 300-picture 1920×1080 clip, decoder output took 9.60 ms median and 11.43 ms at p95. In a separate run with readback, color conversion, copying and hidden Direct2D submission, 300 frames took 4.754 s (63.1/s). Median time was 14.39 ms and p95 was 16.92 ms. **22 of 300 exceeded 16.67 ms.** These local results establish throughput only. Live GPU decoding on a physical Windows Server session and sustained 60 FPS remain unverified.

The default suite passed 54 tests. Seven opt-in graphics and hardware tests passed serially. The separate GUI harness exercises the eighth opt-in test. Clippy with warnings denied, formatting and the locked client dependency audit passed.

## Reproduce the graphics tests

Use a fresh PowerShell session on a Windows machine with a D3D11 video device. FFmpeg with libx264 generates a local test clip. OpenSSL generates a one-day test identity in memory. Neither tool is part of the product.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --release --locked --manifest-path $m
$env:WRT_TEST_OPENSSL = (Get-Command openssl.exe).Source
$env:WRT_TEST_AVC = Join-Path $env:TEMP ('alpha9-' + [guid]::NewGuid() + '.h264')
ffmpeg -nostdin -f lavfi -i testsrc2=size=1920x1080:rate=60 -frames:v 300 -threads 4 -c:v libx264 -preset veryfast -tune zerolatency -x264-params 'aud=1:ref=1:keyint=60:bframes=0' -pix_fmt yuv420p -f h264 $env:WRT_TEST_AVC
$env:WRT_RDP_GFX = '1'
cargo test --release --locked --manifest-path $m -- --ignored --skip gui_echo --nocapture --test-threads=1
~~~

The separate embedded GUI test starts the SSH echo fixture. For a live follow-up, use a physical Windows client, source and display both capable of exceeding 60 Hz, matched desktop and viewport settings and a visible frame identifier. Record source paints, capture cadence, dropped frames and both counters. Repeat on the same network with MSTSC before drawing conclusions.
