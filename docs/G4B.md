# G4b implementation plan • 2026-12-14

> Historical record. For archived comparison builds and current dependency checks see [the follow-up](ENDPOINTS.md).

## Follow-up checks • 2026-12-15

**Both local checks passed on three consecutive launches of the final build.** Idle working sets were 59.797, 59.863 and 59.812 MiB. The release binary measured 6.05 MiB. The highest reading leaves about 140 KiB of margin. These samples do not guarantee a ceiling under real queries, active assistive technology or different display configurations. All three runs exposed five focusable buttons, one focusable grid, six named headers and one selected row. Down, Tab and Enter passed each time.

The original preview reproduced at 60.8 MiB. Size optimization with thin LTO still crossed the threshold. Full LTO alone produced 60.051, 59.867 and 59.859 MiB. The subsequent build shares repeated labels and demo messages and avoids copying full message strings each time the details pane renders. The isolated preview release profile uses size optimization, one codegen unit, full LTO and abort on panic. Tradeoffs include slower linking and process termination on panic. Native profiles remain unchanged.

Run `scripts/compare-gpui.ps1 -Bin $bin -CheckPreview` after the builds below. The check measures working set in bytes four seconds after window detection, before connecting UI Automation. It fails above 60 MiB even if the displayed value rounds to 60. The synthetic workload remains at 500 events. No working-set trimming is used.

The preview now has five focusable buttons, a keyboard-focusable grid, named column headers and an active descendant for selection. The Windows probe checks the application subtree separately from the Windows title bar. It verifies column roles, moves selection with Down, checks UIA focus on the new row, tabs to Demo and activates it with Enter. AccessKit exposes column headers as data items with the columnheader ARIA role. This verifies focused-row reporting and the accessible name. Native SelectionItem support, manual Narrator testing and high contrast remain separate checks.

## Local results

**Keep Win32.** Upstream GPUI and gpui_platform 0.3.0 rendered the [demo](gpui-demo.png) without a custom fork. The original build exceeded the working-set target and lacked accessible table navigation. These initial results predate the follow-up above. Require equivalent workload, Narrator, DPI and contrast checks before reconsidering migration.

| Release program | Window handle ms | Working set MiB | CPU ms over 2 s | EXE MiB |
|---|---:|---:|---:|---:|
| Win32, channel picker with empty list | 10 | 17.8 | 0 | 0.58 |
| GPUI, 500 synthetic rows | 6 | 60.7 | 15.62 | 11.92 |

One paired run on this Windows host. The script waits two seconds after handle detection before sampling CPU for two seconds. Another preview launch took 964 ms to detect and used 60.8 MiB. A handle can precede rendering. These are different startup workloads, without usable-window p95, equivalent query timings or GPU memory measurements. No speed ranking follows. Original native executable SHA-256 remained 405A1F814F9C7170DDE888A884C8114434582EA2A807A7627518B6AAC8192F8A.

UI Automation exposed a focusable app with five buttons and rows reporting no individual keyboard focus. The native window exposed focusable inputs and a list with header. Selection announcements, physical shortcuts and screen reader behavior remain unverified. State tests covered navigation, palette, filtering and switching back to demo during collection. The oracle compared ordered record ID, event ID, level, timestamp and provider for 500 Application and 500 System events, anchored at each newest returned record. It requires both channels to contain at least 500 readable records. It does not compare formatted messages or rendered pixels.

## Reproduce

Use Windows x64 MSVC Rust 1.100.1 and PowerShell 7.7.0 from the repository root. Use an idle desktop and test-only Python comtypes 1.5.0 for inspection. Pick an unused build directory. Run the ignored native timezone test only on Israel Standard Time.

```powershell
$env:CARGO_TARGET_DIR = Join-Path $env:TEMP "evt-$([guid]::NewGuid())"
$bin = Join-Path $env:CARGO_TARGET_DIR release
$manifest = 'experiments/gpui/Cargo.toml'
cargo build --release --locked
cargo build --release --locked --manifest-path $manifest
cargo test --release --locked -- --include-ignored
cargo test --release --locked --manifest-path $manifest -- --include-ignored
.\scripts\test-g2.ps1 "$bin\event-viewer-poc.exe"
.\scripts\test-live.ps1 "$bin\event-viewer-poc.exe"
.\scripts\test-exports.ps1 "$bin\event-viewer-poc.exe"
.\scripts\test-gui.ps1 -Exe "$bin\event-viewer.exe"
.\scripts\compare-gpui.ps1 -Bin $bin -Inspect
& "$bin\event-viewer-gpui.exe"
```

Use 1 for demo, 2 for Application, 3 for System, F for warnings and errors including critical, T for palette, arrows to select and Esc to request cancellation. Message previews appear at widths of 960 logical pixels or more. A single worker streams through a 16-row queue. Limits are 500 events, an estimated 16 MiB row budget and a cooperative 30-second timeout. An in-flight Windows call can delay cancellation. A new source waits for the old read to stop. No archive, live or export support in this preview.

## Implementation sequence

1. Freeze the native executable hash. Use an independent Cargo package and lockfile for the experiment. Compile against upstream GPUI. Exclude renderer forks and runtime downloads.
2. Build a dark, compact investigation view with a horizontal source selector, severity filter, virtual rows, details and session-only palette switching. Use text as well as color. Provide keyboard navigation and visible selection.
3. Compile the existing local reader and event parser directly. Keep handles on their worker. Bound rows, queue and elapsed work. Cancel on close and discard obsolete results on source changes. Start with synthetic data so screenshots are safe. Local queries require explicit action.
4. Verify source reads against Get-WinEvent. Test filtering, theme switching, selection and cancellation. Compare Win32 and GPUI release windows on the same host. Record workload differences, window appearance, working set, CPU samples, file size and exposed accessibility roles. Recheck native regressions.
5. Prepare local README material, evidence and a decision. No merge, commit, push, deployment or framework migration during this evaluation.

Use G4 targets of 60 MiB idle working set, 1.5 s warm usable p95 and 2 s for the first 500 rows on the defined fixture. Short host observations cannot establish p95. Require meaningful table, header, row and selected-item semantics. If accessibility or rendering fails, keep Win32. Stop the experiment by closing the prototype. No application settings or OS changes are needed.
