# Remote Manager for Windows · Alpha 7 prerelease

Extract the unsigned x64 ZIP to a separate folder and run remote-workspace.exe. Connect to a trusted RDP endpoint and open Advanced. The renderer shows Direct2D or GDI. The frame cap is a target. The queued rate counts updates handed to the UI per second. Multiple updates can become one paint. Return to the Alpha 6 executable if rendering regresses.

## What changed

- Windows sends a full desktop to the UI at activation and resize. Subsequent updates copy only the bounding rectangle of changed pixels. Pending damage accumulates while the UI queue is full. This saves local copies. It does not compress network packets.
- Direct2D scales and presents a reusable bitmap using a hardware target where available. GDI remains available on failure. The renderer label alone cannot identify a physical adapter. RDP bitmap decoding stays on the CPU.
- Automatic quality tracks the minimum round-trip time over 30 samples. During activity a doubling with at least 50 ms added delay contributes to congestion detection. Three poor samples lower quality and eight healthy samples allow recovery. Manual settings remain available.

## Live comparison

Two isolated single-vCPU Windows Server 2022 guests, VirtualBox 3D disabled. Sequential sessions requested 1920×1080 at 32 bits. A 15 ms timer changed 16 coloured strips across the upper third of the desktop. Each cell lists two approximately 15-second samples.

| Client | Adapter inbound kb/s | Process CPU ms/s | Private MiB |
| --- | ---: | ---: | ---: |
| Microsoft mstsc | 630 / 641 | 81 / 59 | 200 / 200 |
| Alpha 6 | 257 / 251 | 26 / 40 | 35 / 35 |
| Alpha 7 preview | 169 / 165 | 8 / 8 | 40 / 40 |

The preview used more memory than Alpha 6. Lower inbound rates could reflect fewer updates or different encoding. The Microsoft viewport was roughly 1024×705 and the embedded pane roughly 669×375. Session startup, policy and fidelity were uncontrolled. Adapter counters include other traffic. Process CPU excludes compositor and GPU cost. One preview sample showed 24 queued updates/s at a 60 cap. These measurements establish neither sustained 60 FPS nor a GPU speedup or general advantage over mstsc.

## Physical Windows host

In a hidden Direct2D window, 300 measured submissions per case followed ten warmups. Updating the top third of a 1920×1080 surface took 0.895 ms median and 1.60 ms at p95. Full updates took 2.56 ms median and 3.67 ms at p95. No sample exceeded 16.67 ms. Timing included filling the input buffer through submission. It excludes network delivery, RDP decoding and display scanout. This is a CPU-side submission benchmark.

## Reproduce from the source root on Windows

Use the project Rust toolchain and prepare the local dependency patches before building.

~~~powershell
python -B remote/experiments/connector-check/prepare.py
$m = 'remote/embedded/Cargo.toml'
cargo test --locked --release --manifest-path $m
cargo test --locked --release --manifest-path $m hardware_ -- --ignored
cargo run --locked --release --manifest-path remote/experiments/display-lab/Cargo.toml
~~~

42 unit tests passed with three opt-in tests skipped by default. The separate Direct2D pixel test passed for partial updates, scaling, resize and forced fallback. GUI automation, two embedded SSH connections and RDP certificate decisions passed. Both lockfiles returned zero known vulnerabilities in the local Cargo audit snapshot.

## Transport and video experiments

The executable uses TCP with TLS and NLA. The separate loopback lab exchanged multitransport messages over TLS, echoed 32 blocks of 4096 bytes over an encrypted UDP tunnel and verified TCP remained usable after simulated UDP loss and certificate mismatch. The local D3D11 device reported H.264 VLD support with NV12 output. After a deliberate tunnel close, eight further display records travelled over TCP. With UDP blocked or the certificate rejected, all 40 records used TCP. Control traffic stayed on TCP in every case. The payloads were synthetic and the deliberate close does not simulate unexpected in-flight loss.

The separate remote/experiments/decode-lab Rust harness drove FFmpeg NVDEC on an RTX 3060 Ti. All 60 synthetic 720p frames matched software decoding by SHA-256 after NV12 readback. FFmpeg is not bundled or invoked by Remote Manager. The experiment does not decode RDP surfaces.

Keep the authenticated TCP connection. The current blocking connector skips multitransport setup and the existing graphics path uses TCP bitmaps. Before enabling UDP, implement channel binding and graphics routing, verify certificate continuity, then test mid-session loss and teardown against Windows. Validate AVC output against reference frames before enabling hardware decode.

Next compare identical viewports and visual fidelity on physical hardware. Measure actual presented frames, input latency, GPU utilization and network bytes across repeated LAN and impaired-link runs. Profile scrolling and repaint time in the five native viewers before replacing accessible list controls. Their collectors and macOS rendering are unchanged.
