# Remote Manager Alpha 6 — Windows display tests

## What changed

Windows sign-in offers automatic or fixed size, color preference and presentation rate. The client polls the connected TCP socket for readability before receiving during an active session. A single queued desktop frame bounds backlog. The worker retries the newest image if the UI is busy. Frame deadlines follow the intended cadence through small scheduling delays and reset after a long idle period.

The initial preview disconnected twice during resize recovery. The second run returned Windows socket error 997 during a receive. The Windows server also logged connection loss. That evidence does not establish the underlying OS cause. After changing the read loop, a 68-second run resized down and back up and exited normally. A separate high-rate run stalled the runner VM. Its incomplete results are excluded.

## Measurement method

Two single-vCPU Windows Server 2022 guests used a VirtualBox internal network. No Internet speed test or customer endpoint was involved. An instrumented build of the session worker connected to the test listener with a pinned lab certificate, TLS and NLA. A form updated 16 colored strips across the upper third of the desktop on a 15 ms timer. A timer request does not guarantee delivery.

The harness drove the adaptive policy with synthetic latency samples in an initial run, then selected target tiers at scheduled times to make live server resize requests reproducible. The first run reached 1080p, 900p, 720p and 900p before disconnecting. Resolution changes, server frames and TCP byte counters were real. This tests the resize path separately from the controller. It does not reproduce WAN congestion.

Stable windows exclude sign-in and resize bursts. Mean inbound rates come from one-second socket samples. Frame counts measure complete images received by the test consumer, before GUI painting. Neither delivered display refreshes nor input-to-photon latency were measured.

## Results on the moving test pattern

The server normally limits remote frame delivery. For the following tests only, the disposable host had the Microsoft 60 FPS limit configured and confirmed after reboot. The application never changes server policy. The client requested a 60 FPS cap. The VM runner had one virtual CPU. This is a small set of sequential runs with different scheduling and warm-up effects.

| Bulk compression request | First 1080p | 720p | Return to 1080p |
|---|---:|---:|---:|
| Off | 2,105 kb/s | 1,058 kb/s | 2,050 kb/s |
| RDP 6.1 | 264 kb/s | 88 kb/s | 268 kb/s |
| RDP 6.1 repeat with pixel sampling | 263 kb/s | 90 kb/s | 276 kb/s |

The uncompressed run sampled seconds 10–38, 46–60 and 68–82. Both compression runs sampled seconds 8–19, 27–42 and 50–65. Rates describe this highly repetitive pattern only. Other content and real networks can differ substantially.

The last 68-second test completed 1080p → 720p → 1080p. Of 2,249 delivered images, a sampled pixel changed on 2,231 observations including the initial sample. Peak delivery was 44 in one second. Stable frame samples averaged 38.7, 32.7 and 38.4 images per second in those three phases. **Sustained 60 FPS was not achieved.** No general performance advantage over Microsoft Remote Desktop has been measured.

With compression, 720p traffic fell below the old 384 kb/s recovery threshold. Alpha 6 now uses 16 kb/s as an activity check and considers RTT and queue pressure when changing tiers.

Two additional 36-second sessions used the normal policy. On the local link, Auto advanced from 30 to 60 FPS cap and delivered 1,136 images. With a manual 720p, 16-bit preference and 15 FPS cap the worker delivered 485 images including startup. The second run confirmed a 1280-wide desktop and moving pixels. The actual negotiated color depth was not independently inspected.

## Transport decision

Keep TCP, TLS and NLA for this release. Standard RDP negotiates additional reliable or lossy UDP tunnels over the main connection. A UDP-only switch would lose that negotiation path. The current blocking client does not advertise multitransport.

The next experiment should compare TCP with negotiated reliable UDP and automatic TCP fallback. IronRDP provides async UDP components. Integration needs secure tunnel binding, channel routing, timeouts and tests with UDP blocked, packet loss and reordering. Measure the traffic carried by each channel before claiming a graphics benefit. Compare both clients with identical server policy, screen size, content, network impairment and CPU limits. Record bandwidth, displayed frame times, input latency and disconnects. No claim of outperforming MSTSC is supported yet.

See [Microsoft multitransport negotiation](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-rdpemt/02d833db-5c7c-4c15-a18e-179df6d8a34d), [IronRDP UDP transport](https://docs.rs/ironrdp-rdpeudp-tokio/latest/ironrdp_rdpeudp_tokio/) and [Microsoft host frame rate limits](https://learn.microsoft.com/en-us/troubleshoot/windows-server/remote/frame-rate-limited-to-30-fps).
