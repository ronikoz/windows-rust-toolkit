# Endpoint comparisons and dependency checks

## Why two identical keys can disagree

Windows samples four separate endpoint tables. A UDP port can close and reopen with the same address, port and PID. The previous comparison called that key stable. It also parsed the Rust results before running netstat, then checked only the local endpoint and PID. A short connection could already be gone or an unrelated TCP peer could match.

Network Viewer now reads all four bounded buffers before decoding, looking up interfaces or resolving names. This trades temporary memory for less processing between reads. The 65,536-row aggregate limit remains. JSON includes table_read_span_us for the batch. This duration excludes decoding and process lookup. It does not measure socket lifetime.

## Reproduce on Windows

~~~powershell
cargo build --release --locked --manifest-path network/Cargo.toml
./scripts/test-endpoint-comparison.ps1
./scripts/test-network.ps1 ./network/target/release/network-snapshot.exe
~~~

The test brackets the executable with Get-NetTCPConnection and Get-NetUDPEndpoint and two numeric netstat samples. It compares distinct keys. Where Windows provides creation times, one lifetime must overlap both reference sets. Missing timestamps keep the strict key check. Changed lifetimes are counted separately. An extra key needs independent confirmation including TCP peer and state. Unresolved extras and missing stable keys fail the run. Localized netstat states or very short connections can still prevent confirmation. No claim of packet capture, atomicity or continuous monitoring is made.

Six consecutive local runs on December 17 matched 2,133 to 2,235 stable keys per run with zero missing or unresolved. The comparison detected 21 changed lifetimes across the six runs. Four-table read spans ranged from 2,495 to 3,651 microseconds. This sample provides no guarantee for other hosts.

## Retired renderer dependencies

The [last source snapshot](https://github.com/ronikoz/windows-rust-toolkit/tree/e3f2dee764276a09fe25dff0a7c273bf3db08e96) preserves both completed comparisons, lockfiles and scripts for historical review. Win32 was already selected. Retiring the unused projects removes these unmaintained transitive packages from active development without introducing replacement forks.

| Historical dependency path | RustSec maintenance warning |
|---|---|
| eframe → egui-winit → accesskit_winit → accesskit_unix → zbus → zbus_names | RUSTSEC-2026-0371 |
| accesskit_unix → accesskit_atspi_common → zvariant → zvariant_derive | RUSTSEC-2026-0370 and RUSTSEC-2026-0372 |
| GPUI → image → ravif → rav1e → paste | RUSTSEC-2024-0436 |
| GPUI → ttf-parser | RUSTSEC-2026-0192 |

The audit listed no fixed upgrades. None of these five crates belonged to a product lockfile. The local security script passed with zero audit warnings. CI runs the same checks, denies warnings on every active lockfile and rejects unreviewed changes to tracked lockfile coverage. Reassess dependencies before reviving any historical probe.

## Packaged regression checks

The isolated desktop runs exposed a test cleanup issue. After refresh, MainWindowHandle could change while the tested window remained open. Network, Service and Firewall tests now verify the original handle's process ID before posting WM_CLOSE. All three suites, keyboard help and Event Viewer passed on rerun with launch redirected to a private desktop. The original tests still require an interactive desktop when run directly.

The packaged comparison matched 2,978 stable endpoint keys and confirmed 17 additional keys with netstat. All 347 visible services matched. Firewall profile and port checks covered 1,044 COM rules. Six dynamic rules were outside that set. Event history, exports and four live IDs passed with no observed drops in that sample.
