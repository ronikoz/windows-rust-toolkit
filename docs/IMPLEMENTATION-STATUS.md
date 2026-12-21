# Implementation status

[Windows Preview 6 tests and release scope](PREVIEW-6.md)

[Preview 5 performance, accessibility checks and limitations](PREVIEW-5.md)

[Windows Preview 4 validation](PREVIEW-4.md) · [Development roadmap](ROADMAP.md)

[Windows Alpha 16 results and test guide](REMOTE-ALPHA16.md) · [Alpha 15 baseline](REMOTE-ALPHA15.md)

**Check a slow RDP session.** Open **Advanced** while connected. Compare **FPS drawn** with the cap and watch the queue delay. If **AVC** rises while **Direct** stays at zero, video is decoding through the compatibility renderer. That is expected with AVC444. If the picture freezes, pause input until a fresh desktop appears. [Read the diagnostics](../remote/README.md#reading-performance-diagnostics).

## Remote Manager for Apple Silicon · Alpha 5

The previous preview inherited a macOS 15 minimum from the build host and tested a copied GUI with a wrapper. [Alpha 5 CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50593936189) tests the extracted signed bundle and the actual Rust client on macOS 15 and 26. Both executables target macOS 11. Older systems have no runtime evidence. Ad hoc signing does not provide Developer ID verification. Distribution without an unidentified-developer warning remains blocked on Apple signing and notarization. [First-launch instructions](REMOTE-MANAGER-MACOS.md).

## RC4 and Remote Manager Alpha 4 · 2026-12-20

[Release source](https://github.com/ronikoz/windows-rust-toolkit/commit/c406d7154d293a691f74028079124b5ca2c5e82e) · [Windows verification](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/undefined) · [Native Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/undefined)

- Windows viewer tests verify the GDI scaling context, named navigation buttons, palette bounds, filtering, no-match behavior and divider resizing. The harness requests 960 × 680 and 1280 × 800 windows and restores the original size. A reused local Resource Viewer executable lacked the scaling manifest. An isolated build passed. Packaging checks for the marker before bundling.
- Windows Remote Manager checks include a 620 logical pixel editor height, F4 menu cancellation, multi-word filters, folder persistence, split input ownership and two loopback SSH sessions.
- The AppKit test checks compact form and terminal bounds, accessibility labels, selection after reordering and independent SSH echo sessions. The five administration viewers target Windows only.
- Extracted Windows packages passed the viewer and Remote Manager GUI checks. Event details, severity counts and five live IDs matched Get-WinEvent. All 347 visible services matched. Network comparison found zero missing keys among 1,707 stable endpoints and confirmed 22 additional keys with netstat. Firewall filtering, ticket and refresh passed. Resource returned two populated samples. Counts reflect this host and interval.
- These are automated checks. Physical monitor transitions at 125%, 150% and 200%, screen-reader speech, real shell testing, successful RDP sign-in and peripheral testing remain open. Keep earlier verified archives and back up saved catalogues before upgrading.

## RC3 and Remote Manager Alpha 3 · 2026-12-19

Release source [e07c530](https://github.com/ronikoz/windows-rust-toolkit/commit/e07c5304711b131e8c3cd353567a2499a0db8cd0). [Windows CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50535655151) and [Apple Silicon CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50535655172) passed. Use [versioned downloads](../README.md#download-for-windows-x64) for evaluation.

- Windows folders persist when empty, accept nested paths and support moves. The drag test originally assumed that a row remained visible after changing panes. Scrolling to the source before dragging fixed the small-desktop test.
- Native AppKit checks exercised flat groups, saving and reloading endpoints, clearing credentials and independent SSH panes. Both platforms used loopback echo servers. Independent RDP login, real shells, mixed sessions, physical peripherals and Mac launch under local device policy remain unverified.
- The extracted five-viewer bundle passed palette, resize, divider and Escape checks. Event details and the live interval matched Get-WinEvent. Services matched 347 visible entries. Network had zero missing stable keys and no unresolved extra keys after netstat. The GUI test now reads the port before the line break in the redesigned details and passed on rerun. Firewall views, search, ticket and refresh passed. Resource returned two populated samples. Counts are machine-specific.
- Use a new extraction directory. Back up catalogues before upgrading. To roll back, close the apps, reopen the previous verified build and restore its matching catalogue. No viewer installs services.

## Interface preview · 2026-12-19

[Windows CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50532629671) and [Apple Silicon CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50532629673) passed on revision 730e1b5. Use the [preview guide](PREVIEWS.md) for temporary artifacts. Tagged releases are unchanged.

- Windows Remote Manager passed 27 Rust tests. Its separate GUI harness runs the ignored fixture. The downloaded executable passed first-run protocol selection, swap, profile editing, split SSH input isolation, RDP downgrade rejection and disconnect tests. No production host was used.
- The downloaded viewer bundle passed Event Viewer checks against Get-WinEvent. The first private-desktop run timed out waiting for event rows. A repeat passed. The original harness clicked the error preset before checking channel readiness and assumed recent errors existed. Neither condition was established as the cause. The harness now waits for readiness and uses all recent levels. Three successive runs passed across all four extracted viewers. The test still requires recent local events.
- AppKit sign-in and split-screen images are runner captures. Two loopback SSH servers echoed independent markers and the second remained usable when the first closed. Interactive RDP login, physical keyboard layouts, accessibility and actual shells remain open.
- Resource Viewer changes are local only. No released package includes it.

## Native UI verification · 2026-12-19

[Apple Silicon CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50530956203) built the Swift AppKit window and Rust worker. The split test passed with separate authenticated loopback servers and independent shutdown. A first run exposed a Rust stdin lock held across the session. A later run exposed an early exit while parsing Cargo's output. Both paths now run in CI. The combined engine test still warns about deprecated Tokio descriptor registration in async-dnssd. The SSH-only app excludes that dependency. Do not infer RDP readiness.

[Windows verification](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50530500648) passed on the updated viewer sources. Local Event Viewer UI checks matched Get-WinEvent, including live IDs, pause, resume and export. The Windows Remote Manager GUI passed drag, split, favorites, cancellation, isolated SSH input and RDP rejection checks. High Contrast, display scaling and physical keyboard testing remain open. Existing release ZIPs have not changed.


## Current status

[Windows x64 downloads](../README.md#download-for-windows-x64) include four viewers. [Resource Viewer and the new layouts](../README.md#viewer-previews) remain in local development. [Remote Manager](../README.md#remote-manager) is available as a [standalone Windows Alpha 2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip) with loopback SSH evidence. Windows desktop sign-in and successful mixed sessions still need independent validation. [The native macOS preview](REMOTE-MANAGER-MACOS.md) builds on Apple Silicon and tests two independent AppKit SSH panes. Next validate real shells, accessibility and keyboard layouts.

## Earlier milestones

The entries below record earlier development decisions and test results. See the links above for current availability.

## December 17, 2026 · Network Viewer RC1

## December 17, 2026 | Endpoint sampling and dependency checks

[Root causes, regression results and remaining limits](ENDPOINTS.md). This supersedes prior notes about active benchmark packages.

## December 17, 2026 | Operator workspace

Windows regression checks passed for the four viewers, including G2, exports and live collection (9 IDs checked, 0 observed drops). After layout adjustments the private desktop tests covered all four command panels, dismissal, resizing and reset. Live lookup checks included an Application record compared with Get-WinEvent. Separate sender tests covered missing companions, cancellation and confirmed arguments using a silent receiver. These checks do not establish end-to-end accessibility, multiple-PC compatibility or lossless collection under sustained load. See [workspace](WORKSPACE.md).

The fourth native tool reads local IPv4 and IPv6 TCP and UDP endpoints. [Network validation](NETWORK-VIEWER.md) records Windows comparisons and the scoped IPv6 correction. Network and Service share a native snapshot window. Both GUI regressions passed. The network checks exercise palette switching, exact port direction, UDP details, draft text, empty results and refresh. The shipped source contains no screenshot fixtures. Multi-PC, large-table performance, high contrast and Narrator checks remain open.
## December 17, 2026 · Event RC5, Firewall RC2 and Service RC1

Local non-elevated Windows x64 release builds with a static CRT. The service screenshot used synthetic records outside the shipping tree.

- Event history, export, pause/resume, cancellation, GUI and ticket recurrence tests passed. The GUI test with LiveSeconds 60 matched 357 IDs. A separate CLI pause of 120 extra seconds matched 444 IDs against Get-WinEvent with zero reported drops. These samples cannot establish losslessness on busier computers or after log resets.
- Firewall checks matched 1,043 non-dynamic rules by tested field combinations. ActiveStore had 1,049 including six dynamic entries. Display labels remained unpaired for 66 rows on each side. GUI checks included both endpoint prefixes and plain ports.
- Service GUI checks exercised palette changes, search, selection, ticket draft, empty results, clear and refresh. See [service validation](SERVICE-SNAPSHOT.md).
- Ten non-elevated Event Viewer socket samples found no owned endpoint. Local security checks passed with five development-only maintenance warnings. Repeat on other PCs, including accessibility and extended live workloads, before deployment decisions. No company approval or signature is implied.

## Firewall Viewer RC1 · 2026-12-15

First private release candidate. The source build now validates explicit port syntax and view/column bounds. Local Windows verification passed including both native Clippy runs, 27 default Rust tests and the additional timezone test when explicitly enabled. Six new Firewall Viewer tests and two new Event Viewer tests cover malformed input, numeric bounds, Unicode, sorting ties, missing fields, ticket sanitization and false event correlations. Native audits passed. Five development-only maintenance warnings remain.

PowerShell 7.7.0 and Rust 1.100.1 MSVC. scripts/ci-windows.ps1, the Event Viewer GUI suite and firewall/test-policy.ps1 exited 0. The latter again matched the 1,041-rule non-dynamic comparison with 6 dynamic entries excluded and 66 unmatched display labels per side. See the [release procedure](RELEASE.md). The guide captures use separate demo builds with fictional data. The demo sources are excluded from the executables. No change to the existing Event Viewer RC4 release.

## Firewall Viewer F1 · 2026-12-15

Local unsigned Windows x64 preview on codex/firewall-viewer. Rust 1.100.1 MSVC, PowerShell 7.7.0, static CRT and /Brepro. See [build and test commands](../firewall/README.md). No publication or deployment. Event Viewer RC4 is unchanged.

- test-policy.ps1 exited 0. Get-NetFirewallProfile and Get-NetConnectionProfile matched three profiles, their default actions, enabled state and the active category. Get-NetFirewallRule ActiveStore reported 1,047 rules including 6 dynamic. The COM snapshot contained 1,041 rows. Enabled, direction, action, profile, protocol and TCP/UDP port combinations matched the non-dynamic population with duplicate counts preserved. A direct Get-NetFirewallPortFilter ActiveStore read was denied. Following associations from readable rules succeeded without elevation. 66 display labels on each side remained unpaired. Observed examples included app resource references. Per-rule identity, paths, addresses, service constraints and override flags were not independently verified.
- The final five collection calls in that comparison took 40, 41, 40, 40 and 39 ms. On the extracted build test-ui.ps1 observed rows at 593 ms from launch and median synchronous search dispatch of 5 ms over 25 trials. This excludes final paint time. No GPU comparison was run. The local workload did not justify an additional renderer.
- Release Clippy, four firewall tests, 16 Event Viewer tests including ignored tests and both GUI regressions exited 0. Inspected narrow and wide empty searches. The extracted firewall GUI passed all six views, port checks, ticket draft and restoration, empty search, palette switching and refresh. Event Viewer GUI retained its Get-WinEvent checks. Native dependency audit with warnings denied, inventory and the firewall directory secret scan passed. Independent review, policy changes mid-read, managed PCs, other locales, accessibility and high DPI remain open.
- Portable ZIP SHA-256 BA1A112B00ECE7F496DB7AE795274645A808AA47EC21A21D0CBEFCF53C0D5401. Executable SHA-256 17CB269E5DEE561760FF3AF85A308A2B51EB4F0690716FFF3036429568EBF42B.

## RC4 investigation controls · 2026-12-15

Native Windows x64 release build, stable Rust MSVC, static CRT and /Brepro. Added incremental counts for Critical, Errors and Warnings and wraparound navigation within the displayed snapshot. Next similar uses exact channel, provider and event ID. The F8 binding invokes the same command. No new crates or collection permissions. The ZIP now includes START-HERE.txt in its hashed manifest.

Exit 0 for cargo fmt --check, release Clippy with warnings denied, cargo test --release --locked --offline -- --include-ignored (16 tests), scripts/test-g2.ps1, test-exports.ps1, test-live.ps1 and test-gui.ps1 with explicit release binary paths. The GUI test compared the 500-row page with Get-WinEvent anchored at the displayed first record, tested Next similar, ticket and XML restoration and checked live export. The CLI compared 6 live IDs. The initial test launcher targeted an older build. Results above refer to the corrected run. Save dialog automation now waits for actual controls and the confirmation title.

scripts/check-security.ps1 exited 0. No Gitleaks findings or native RustSec warnings. Five unmaintained dependency warnings remain in the development manifests. See [public release checklist](PUBLIC-RELEASE-CHECKLIST.md). The screenshot uses an empty future range. Other PCs, assistive technology and the F8 keystroke itself remain unverified. The build is unsigned for private evaluation.

## RC3 validation · 2026-12-15

Rust 1.100.1 x64 MSVC, PowerShell 7, static CRT with /Brepro. Formatting, release Clippy with warnings denied and all 14 release tests including ignored tests passed. The bounded queue test sent 100,000 synthetic summaries in order and verified the latest 10,000 retained rows, 90,000 aged out and the unchanged frozen first 10,000. A separate test with 2,048 simulated 64 KiB entries verified the 32 MiB accounting limit. These tests cover the queue and retention logic, not Windows throughput or total process memory.

scripts/test-gui.ps1 -LiveSeconds 120 -Exe <release-GUI> exited 0 on the preview build. The test ran read-only PowerShell commands during a paused PowerShellCore/Operational subscription. On resume the exported snapshot matched Get-WinEvent for all 626 records in the reference interval, including ordered record IDs, channel, event ID, provider, level and UTC ticks. New rows arrived after export. scripts/test-g2.ps1, scripts/test-exports.ps1 and scripts/test-live.ps1 with -Exe <release-CLI> exited 0. The CLI checked 115 consecutive IDs with 6 records in its inner interval and zero reported drops.

RC3 is unsigned and for controlled evaluation. This test cannot reconstruct earlier gaps, guarantee sustained high-rate Windows delivery or validate behavior across a log reset. No automatic recovery or ticket submission.

## Event coverage and ticket draft preview · 2026-12-15

Local unsigned build on codex/event-coverage, following RC2. Rust 1.100.1 x64 MSVC, static CRT, /Brepro. Windows now filters history by coarse time bounds before the GUI scan cap. The worker checks exact UTC bounds again. Subscription readiness follows successful EvtSubscribe. The GUI preserves the first record after an ID discontinuity and reports an incomplete stream. A single independent export worker writes a bounded snapshot. Closing requests cancellation. Ticket drafts use selected metadata only.

Exit 0 for cargo fmt --check, cargo clippy --locked --release --offline --all-targets -- -D warnings, cargo build --release --locked --offline and cargo test --locked --release --offline -- --include-ignored (12 passed). Ran scripts/test-g2.ps1, test-exports.ps1 and test-live.ps1 with -Exe pointing to the release CLI and test-gui.ps1 with -Exe pointing to the release GUI. All passed. Get-WinEvent matched 100 System and 100 Application records, 3 CLI live records, and the GUI live snapshot IDs in two short runs (10 before simplifying confirmation and 3 in the final build). Verified collection continued after export. A single-record EVTX matched at the inclusive start and was excluded at the exact end. Ticket fields and original detail restoration passed.

No proof of prior loss or sustained delivery under heavy traffic. Log resets, long runs, cancellation during a slow save and assistive technology remain untested. No signing, company approval or publication for this preview.

## Native UI preview · 2026-12-15

Local development build on `codex/native-viewer-ui`. The sidebar permanently displays “Made by Ron Kozach”. Quick investigations replace prior filters. Common log shortcuts start a 24-hour query. Search and time range stay visible while advanced fields collapse. Native controls retain their IDs. The display now includes severity labels alongside numeric values, quick UTC ranges and a session-only XML visibility toggle. Hiding XML does not redact exports. The dark palette defers to system colors when high contrast is detected. The Windows shell, DWM and accessibility binding set is enabled on the existing windows-sys dependency.

Rust 1.100.1 x64 MSVC, PowerShell 7.7.0, static CRT and /Brepro. `cargo build --release --locked --offline --bin event-viewer`, formatting, release Clippy with warnings denied, 11 native test executions including the Israel timezone test and `scripts/test-gui.ps1` against the preview passed with exit 0. The GUI suite checked credit, palette switching, range presets, XML hide/restore, selected record against Get-WinEvent, paging, cancellation, access denial, archive export and live controls. The suite also verified the startup range, last-hour query and Quick start reset. The final run showed first results in 61 ms and 500 rows in 547 ms on this machine. Inspected startup windows at 716 and 1200 pixels wide. The list scrolls horizontally on narrow windows. High contrast, Narrator, DPI scaling and clean guest checks for this preview remain open.

Unsigned GUI SHA-256 `65C3D15CB203C45A81BC4DF56CFA39BE454733CBAD7EC415FCC53FF2C5458EB3`. The published RC1 and its approval evidence remain separate.

2026-12-15 · [G4c native readiness results, commands and limits](G4C.md) supersede earlier reports for dependency status, export publication, CLI completion codes and XML fallback. Win32 remains the local beta. Company approval pending.

2026-12-15 · Preview follow-up on Rust 1.100.1, PowerShell 7.7.0 and comtypes 1.5.0. Locked release build and three runs of `scripts/compare-gpui.ps1 -Bin $bin -CheckPreview` passed, including the unrounded 60 MiB limit. [Observations and limits](G4B.md#follow-up-checks--2026-12-15). Preview formatting, Clippy with warnings denied and all six tests including Get-WinEvent (500 Application and 500 System) exited 0. Tests and Clippy reused the previous release cache with opt-level 2, 32 codegen units, LTO disabled and unwind. The UI and memory checks used the final optimized executable. Native executable hash unchanged.

2026-12-14 · G4b completed locally on Windows with Rust 1.100.1 and PowerShell 7.7.0. Rebuilt both packages after making the existing local/live.rs path explicit. Locked release builds, 8 native tests including the Israel time-zone test, 6 preview tests including 1,000 ordered Get-WinEvent comparisons, and G2, live, exports and GUI regression runs returned exit 0. See [commands, workload differences and limitations](G4B.md#local-results). No rollout.

# Event Viewer local query spike • 2026-12-12

Event Viewer comes first by owner decision. G1 through G3 passed locally for the command-line collector. The [G4 native GUI beta and validation report](G4.md) records the framework decision, release binary, regression results and remaining external gates. No public release.

## G3 result • 2026-12-12

See [live and export runbook](G3.md). The current debug build passed formatting, strict Clippy, all six tests including the local DST test, test-live.ps1, test-exports.ps1 and the full test-g2.ps1 regression suite. All exited 0. The manual Security subscription returned access denied and exit 1 as expected. A one-second idle Application subscription exited 0 without rows. The remaining sections describe earlier snapshots.

## Evidence

Windows build 26300, non-admin token (Administrator role false), VS 2022 Build Tools MSVC 14.44.35207 and SDK 10.0.26100.0. The initial PATH check missed the installed linker. Rust was absent from PATH. A checksum-checked rustup bootstrap installed stable 1.100.1 x64 MSVC under temporary storage without permanent PATH changes. Tests used cargo +stable with this version and an external target directory. The pinned rustup auto-install path remains untested.

The draft manifest had invalid multiline inline-table syntax for this edition. Compilation required correcting EvtNext slots, query flags and the null XML context. Cargo.lock resolves windows 0.61.3 (Foundation/EventLog), roxmltree 0.21.3 for XML with DTD disabled by default and serde_json 1.0.157 for escaped JSON Lines. All three compiled and ran. No license or advisory audit yet. GUI dependencies deferred.

## Repeat from project root

With rustup on PATH and MSVC installed, use the pinned toolchain. The last two commands also work with the supplied local debug build in PowerShell 7.

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
.\target\debug\event-viewer-poc.exe Application 10
.\scripts\compare.ps1
```

Formatting, strict lint after removing two redundant casts, one unit test (zero, missing, XML escaping and absent System), debug build and comparison exited 0. Application 0 exited 1 as expected. The script matched 50/50 Application and 50/50 System rows in order by channel, record ID, event ID, numeric level, provider and UTC ticks. It bounds Get-WinEvent by the first returned ID to tolerate arrivals. This cannot prove newest-record freshness or protect against rollover. No event payloads saved. Treat provider metadata as potentially sensitive.

## Historical G1 limits

Only Application and System, newest 1–1000 across all time, default 10. One handle per event on the query thread, one second per EvtNext, 4 MiB XML ceiling. No overall deadline. Errors stop the stream with nonzero status, so discard partial output. No XML or messages in output. No separate clean-account or VM test, protected-channel denial, EVTX fixture, cancellation, paging, live subscription, export, stress or release validation. Next validate immutable fixtures, denied access and cancellation before GUI selection.

## G2 initial checks • local CLI

The debug executable now accepts channel names or --file followed by an absolute fixed-drive EVTX path. The Windows FileSystem feature checks drive type. UNC, device paths and reparse components are rejected. Path checks cannot prevent concurrent replacement. Use trusted local directories.

```powershell
$exe = '.\target\debug\event-viewer-poc.exe'
& $exe --list
& $exe Application 25 --provider VSS --id 8224 --level 4 --minutes 1440
& $exe System 10 --pages
& $exe --file $absoluteEvtxPath 10 --xml
.\scripts\test-engine.ps1
```

Enter advances the same query. Nonblank input or EOF cancels at a page boundary. Page size is 1–1000 and the query stops at 50,000 rows. Read stderr for completion state. Time defaults to unrestricted, with optional rolling minutes. Provider names containing quotes are rejected. XML can expose sensitive data.

Verified with PowerShell 7 and the G1 toolchain. Format, strict Clippy, unit test, build, compare.ps1 and test-engine.ps1 passed. Both live samples again matched 50/50. All 1,274 channel names matched wevtutil el. Security returned access denied and a missing channel returned channel not found, both exit 1 with zero rows. UNC input exited 1. A 1440-minute query returned ten rows, without a boundary comparison.

The engine test requires eight recent Application VSS 8224 records for the same coverage. It temporarily exports those records under the user temp directory and removes the copy in finally. No original channel changes. Eight IDs matched Get-WinEvent in order with combined filters, three exclusion tests returned zero, XML was present, two three-row pages matched before cancellation and SHA-256 stayed unchanged. This local fixture is private and varies between runs.

## G2 final CLI validation • 2026-12-12

Use PowerShell 7.5+ (tested 7.7). Run from the project root. The test suite includes compare.ps1 and test-engine.ps1. The VSS fixture assumes eight matching events with distinct times. Channel names and message availability vary across machines. The suite creates private temporary EVTX files and removes them in finally blocks.

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked
# Only on hosts configured for Israel Standard Time
cargo test --locked -- --include-ignored
.\scripts\test-g2.ps1

$exe = '.\target\debug\event-viewer-poc.exe'
& $exe --status Security
& $exe Application 20 --from 2026-12-01T00:00:00Z --to 2026-12-13T00:00:00Z --local
& $exe Application 20 --message --text 'volume shadow' --cancel-stdin
& $exe System 50 --page-text 'warning'
```

### Results

All commands in the verification suite exited 0. Four Rust tests passed including the explicitly enabled DST test. Added chrono 0.4.46 with clock support for timestamp parsing and Windows local conversion. The windows Security binding feature exposes the EVT_VARIANT layout. No token changes.

| Requirement | Evidence |
|---|---|
| EV-01, EV-11 | 1,274 names matched wevtutil. Six status probes matched Get-WinEvent -ListLog -Force including readable Application/System, denied Security, missing, disabled and enabled empty. Disabled describes configuration only. A disabled channel may retain history. |
| EV-02 | Eight exported VSS records read in order, SHA-256 unchanged. Both readers rejected a 128-byte zero-filled EVTX. The malformed file also retained its hash. CLI uses an explicit path. |
| EV-03, EV-09 | Four rows matched the exact half-open fixture window including the lower boundary and excluding the upper. ID, level and provider inclusion and exclusion passed. UTC precision tested at 100 ns. Windows local offsets matched both sides of March and October 2026 Israel DST transitions. |
| EV-04 | Two sequential pages matched six reference IDs. Active scan cancelled at 251 records after progress at 250. Three-record cap and 1 ms deadline each reported distinct partial stops. Fresh Application and System processes then matched 50/50 each on six metadata fields. Each process owns a single query and stdout stream. No concurrent shared view exists. |
| EV-05 | Get-WinEvent message and timestamp comparison passed for 100 Application and 100 System records including nine null Application messages with reason and XML. XML record IDs checked on fixture. These samples overlap the metadata checks. |
| EV-06 | Case-insensitive XML scan found eight VSS events, page search three, precise window page three, absent literal zero. Formatted message search matched eight. |

### Runtime contract and limitations

- Use --list for names and --status NAME for one enabled/access probe. Permissions follow the caller. Query errors exit nonzero. Discard partial stdout on failure.
- --from is inclusive and --to exclusive. Use RFC 3339 UTC ending in Z. Native filtering uses whole-second outer bounds and Rust rechecks precise instants. --local adds a numeric offset and preserves utc. Ordinary queries still default to all dates.
- --page-text searches the first page of a fresh query. --text scans until enough matches or a limit. Both use Unicode lowercase literal substrings of raw XML including markup. Add --message to include local publisher strings. Failed formatting returns null, message_error and original XML even without --xml. Treat stdout as sensitive. No archived publisher DLL loading. Missing messages reduce coverage.
- Read the final stderr summary even on exit 0. Only exhausted indicates end of query. Page limit, scan limit, cancelled and deadline are partial. Scanned counts include coarse time candidates. Progress appears every 250 records. Use --scan-limit 1–50000 and --timeout-ms 1–30000, defaulting to their maxima. --cancel-stdin consumes any byte or EOF, so type q and Enter in a terminal. It cannot share stdin with --pages. Deadlines include page waits and are cooperative between calls. They cannot interrupt blocked Windows calls or console I/O.
- A short 5,000-record no-match scan sampled 113 handles at 500, 2,500 and 4,750 rows. Working set ranged from 8,523,776 to 8,916,992 bytes. XML size boundaries were unit-tested. This leaves the two-hour soak, real oversized records, other locales, clean VM and broader corrupt files unverified. No GUI file picker, interactive cached selection, multi-query UI race test, live feed or export was implemented.

## Remote Manager Windows Alpha 5

Released from 4bc7d36. [Windows CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50605058508) and [Mac regression checks](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50605058542) passed. Local embedded release tests passed 30 with one ignored. Verified the CI artifact digest and revision, then ran GUI/UIA, embedded split SSH and RDP certificate tests against the extracted Windows release. Public downloads matched the local assets byte for byte.

The loopback peer observed a first CredSSP request only after one-time approval. Decline and wrong hostname both rejected TLS. Full authentication to the reported server remains unverified. See [Windows certificate review](../remote/README.md#rdp-certificate-review-on-windows).

## Remote Manager Windows Alpha 8

Release code 87ba1b7. Windows embedded release tests passed 39 with one ignored. Formatting, Windows TCP counters, cadence, resize policy, UI Automation, two simultaneous loopback SSH sessions and the RDP TLS fixture passed locally. The release adds RDP 6.1 bulk compression, frame pacing, socket readiness polling, display choices and live resizing with server support.

Two isolated Windows Server 2022 guests verified NLA, live resize down and up, changing pixels, the Auto controller and a fixed 720p mode. See [lab methodology and results](REMOTE-ALPHA6.md) for the excluded stall, original read failure and limitations. Peak test consumer throughput does not establish on-screen 60 FPS. Independent Windows hardware, WAN shaping, negotiated bit depth, high-DPI readability and matched MSTSC comparison remain open.

[Windows CI](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50614322057) and [macOS regression checks](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50614322000) passed. The extracted Windows ZIP passed the GUI/UIA, SSH and certificate fixtures. All three public assets matched the local files. The lab account was disabled, temporary RDP firewall rule, certificate, motion fixture and frame-rate override removed, and both guests shut down with network links disconnected.
