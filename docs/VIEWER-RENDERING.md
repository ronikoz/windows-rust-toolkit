# Native viewer list text rendering

Local Windows microbenchmark, rustc 1.100.1 -O, exit 0. The five toolkit viewers use owner-data list callbacks. Timed only the final text transfer after formatting. Extracted wide and fill from src/native.rs after checking equality with resource/src/native.rs. Used a minimal LVITEMW stand-in with text enabled and 256 writable UTF-16 units. No window, live input or collection.

Median ns per synthetic full row, with observed baseline range. Each row reused the same preformatted ASCII cells. The last test is one oversized cell.

| Viewer | Cells | Current | Range | Direct prototype |
|---|---:|---:|---:|---:|
| Event | 6 | 618 | 602–914 | 49 |
| Resource | 8 | 567 | 549–761 | 32 |
| Service | 5 | 453 | 404–765 | 29 |
| Network | 6 | 735 | 530–1387 | 45 |
| Firewall | 14 | 1005 | 741–1374 | 65 |
| Truncation | 1 | 3163 | 2850–3644 | 117 |

## Reproduction

Split each line on pipes in table order. For truncation use 254 x characters, U+1F680 and 3840 z characters.

~~~text
2026-01-01T00:00:00Z|3  Warning|1234|DemoProvider|123456|Application
demo.exe|1234|12.34|512.00|10.00|20.00|100|Running
Demo Update Service|Running|Automatic|1234|DemoSvc
TCP IPv6|[2001:db8::1]:443|Established|[2001:db8::2]:50123|1234|demo.exe
Demo Rule|Inbound|Allow|Yes|Private|TCP|443|Any|Any|Any|demo.exe|Any|All|Any
~~~

Use Instant around 5,000 row iterations per variant, alternate order over ten rounds and discard round one. Black-box each input and the output buffer after each cell. Divide elapsed ns by 5,000 before taking medians. The prototype streams encode_utf16().take(255) into the destination, backs up one unit on a trailing high surrogate and writes NUL. Zeroed buffers matched exactly for every fixture before timing. Prototype assumes a valid destination and omits callback guards. The temporary harness was removed.

## Decision

Keep the native lists. Even Firewall projects to only 0.050 ms for 50 rows at the median for this stage. The current path allocates and encodes the entire string before clipping. If long labels are common, trial bounded writes in both adapters, retaining mask, pointer and capacity checks. Test capacities 0 and 1, exact fits and surrogate boundaries before integration.

Next isolate Event level and ID conversion, Resource decimal formatting, Service label cleaning, Network endpoint formatting and Firewall field selection. Measure actual callback counts and paint latency separately before caching or changing renderers. These hot repeated inputs exclude row lookup, formatting, Win32 dispatch, layout, painting and scrolling. Timing spread and different column counts preclude ranking application responsiveness.
