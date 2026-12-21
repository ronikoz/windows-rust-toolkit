# Windows Preview 5

[Five viewers](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.5/Windows-Viewers-Preview-5-x64-unsigned.zip) · [Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.5/Remote-Manager-Preview-5-Windows-x64-unsigned.zip) · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.5/SHA256SUMS.txt)

Extract to a new folder. Keep the viewers together. For Remote Manager, start with the disconnected demo. Normal launches use your existing catalogue. Back it up before editing profiles. Saved passwords live separately in Windows Credential Manager. See [connection management](../remote/README.md#windows-preview-5).

## Try the renderer

Open PowerShell in the extracted folder. Substitute a viewer such as `event-viewer.exe` without the demo flag to try that tool.

```powershell
$env:WRT_GPU_UI = '1'
.\remote-workspace.exe --demo
$env:WRT_GPU_UI = $null
```

The setting applies to new processes launched from that shell. Close and reopen normally to restore native drawing. Ctrl+B toggles navigation. Ctrl+K in Remote Manager returns to search. F6 changes the active split pane.

Rust calls Direct2D and DirectWrite on hardware window targets for selected controls. Remote Manager covers idle connection cards and tabs. The viewers cover navigation and eligible headers. Draw counters cannot establish coverage of every header. Native lists, high contrast and incompatible contexts retain Windows drawing. RDP decoding and SSH transport are unchanged.

## What changed

- Cyan RDP and mint SSH markers distinguish connection types. Amber identifies production profiles. Tabs, folder guides and counts make split sessions easier to navigate.
- Viewers use graphite surfaces, higher-contrast navigation and refined table headers. High contrast and native controls remain available.
- Only the current navigation target uses the GPU rail path. Resource Viewer uses the search position because it has no self-link. Inactive tabs stay native. A bounded DirectWrite cache reuses up to 24 text layouts per target, keyed by text, style and dimensions.
- When a Remote Manager pane changes size, native drawing handles the transition. A later paint after 120 ms of stable geometry can use Direct2D again. This avoids reallocating a graphics buffer on every intermediate size. Live session rendering is separate.

## Measurements

[Both runs as CSV](preview5-benchmarks.csv) include binary fingerprints, frame counters and timing summaries. Viewer fingerprints refer to synthetic builds. Remote Manager uses the packaged executable.

Windows x64, RTX 3060 Ti. The [Preview 4 harness](../scripts/benchmark-preview4.py) ran six warmups and 60 synchronous samples per mode and action using synthetic viewer builds and the release Remote Manager demo. Median / p95 in milliseconds, lower is better. A toggle includes a full redraw. GPU columns measure the hybrid path including native fallback. Counters confirm GPU presentation somewhere in the window, not every control. These are neither scanout times nor RDP FPS.

| App | Native redraw | GPU redraw | Native toggle | GPU toggle |
|---|---:|---:|---:|---:|
| Remote Manager | 16.41 / 44.68 | 13.74 / 33.64 | 23.15 / 39.55 | 24.12 / 39.67 |
| Event Viewer | 13.97 / 18.98 | 19.98 / 37.55 | 27.62 / 67.14 | 25.53 / 54.88 |
| Network Viewer | 8.12 / 11.05 | 8.86 / 10.39 | 19.02 / 37.87 | 18.63 / 50.37 |
| Service Viewer | 8.56 / 12.58 | 8.39 / 10.29 | 17.32 / 39.98 | 16.57 / 23.15 |
| Resource Viewer | 10.04 / 14.20 | 10.30 / 32.68 | 27.19 / 51.34 | 30.53 / 52.74 |
| Firewall Viewer | 14.07 / 30.95 | 14.00 / 45.50 | 25.73 / 63.59 | 25.96 / 33.16 |

### Repeat run

| App | Native redraw | GPU redraw | Native toggle | GPU toggle |
|---|---:|---:|---:|---:|
| Remote Manager | 16.08 / 28.99 | 14.08 / 39.20 | 25.01 / 56.77 | 24.72 / 40.99 |
| Event Viewer | 14.35 / 28.37 | 16.26 / 31.96 | 33.09 / 60.93 | 26.29 / 45.60 |
| Network Viewer | 11.05 / 18.92 | 11.72 / 24.74 | 20.16 / 48.16 | 23.93 / 41.84 |
| Service Viewer | 8.06 / 21.49 | 10.69 / 24.48 | 17.67 / 37.18 | 17.79 / 44.13 |
| Resource Viewer | 12.87 / 22.97 | 10.87 / 24.33 | 28.18 / 49.72 | 28.35 / 50.81 |
| Firewall Viewer | 13.66 / 30.46 | 33.70 / 44.10 | 24.01 / 62.40 | 41.10 / 67.84 |

Remote Manager median GPU redraw fell from 22.70 ms in Preview 4 to 13.74 and 14.08 ms. In a focused resize trial, GPU sidebar toggling dropped from 40.38 to 25.87 ms with transient native drawing. Both final runs measured under 25 ms. The second run showed higher GPU p95 redraw than native for Remote Manager. Event Viewer toggles improved in both runs but redraws still lag native. Firewall Viewer varied sharply (14.00 to 33.70 ms GPU median). A separate 120-sample Firewall Viewer retest measured 14.04 ms GPU versus 14.49 ms native median redraw. It did not reproduce the spike or identify its cause. These regressions remain open. GPU mode stays opt-in.

Compare [Preview 4](PREVIEW-4.md). Separate runs can vary with desktop load. Judge each mode against the native result in its own run. Keep standard drawing enabled for everyday use.

## Validation

[Viewer bundle build](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50697414823) at 60202c0 · [Windows workflow](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50697813014) · [Development roadmap](ROADMAP.md)

The only subsequent code change at 75567f6 affects the Remote Manager dashboard. The packaged Event Viewer CLI passed the G2 Get-WinEvent checks, export tests and live subscription script. All five packaged viewers passed isolated startup and navigation checks in both modes. Local release checks passed formatting, strict Clippy, 141 routine tests, 25 additional Remote Manager tests and one timezone test. Remote Manager passed single-display layout, UI Automation password masking, two loopback SSH logins with independent input, certificate acceptance and rejection, and a regression test for repeated pane resizing.

Physical RDP comparison, mixed-monitor DPI, screen reader testing and replication on another GPU remain open. Windows only. Keep previous builds in separate folders and close the preview before reverting.

## Reproduce

Use a Windows MSVC Rust checkout with locked dependencies, Python 3 and Git. Supply the extracted Remote Manager binary. Use a new directory outside the repository. Never ship fixture binaries. The patch replaces selected snapshot paths only. Use the harness with trusted builds.

```powershell
$out = Join-Path $env:TEMP ('wrt-' + [guid]::NewGuid())
python scripts/prepare-preview4.py $out
if ($LASTEXITCODE) { throw 'Fixture preparation failed' }
foreach ($project in '.', 'services', 'resource', 'firewall', 'network') {
    cargo build --locked --release --manifest-path "$out/$project/Cargo.toml" --target-dir "$out/target"
    if ($LASTEXITCODE) { throw 'Build failed' }
}
python scripts/benchmark-preview4.py --synthetic-dir "$out/target/release" --remote "C:\path\to\remote-workspace.exe"
```

## Screenshots

Captured with GPU mode enabled and fictitious data.

### Remote Manager

![Remote Manager example](guide/preview5/single.png)

### Event Viewer

![Event Viewer example](guide/preview5/event.png)

### Network Viewer

![Network Viewer example](guide/preview5/network.png)

### Service Viewer

![Service Viewer example](guide/preview5/service.png)

### Resource Viewer

![Resource Viewer example](guide/preview5/resource.png)

### Firewall Viewer

![Firewall Viewer example](guide/preview5/firewall.png)
