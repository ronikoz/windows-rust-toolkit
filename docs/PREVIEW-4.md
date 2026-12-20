# Windows Preview 4

[Five viewers](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.4/Windows-Viewers-Preview-4-x64-unsigned.zip) · [Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.4/Remote-Manager-Preview-4-Windows-x64-unsigned.zip) · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.4/SHA256SUMS.txt)

Extract to a new folder. Keep the viewers together. For Remote Manager, start with the disconnected demo. Normal launches use your existing catalogue. Back it up before editing profiles. Saved passwords live separately in Windows Credential Manager. See [connection management](../remote/README.md#windows-preview-4).

## Try the renderer

Open PowerShell in the extracted folder. Substitute a viewer such as `event-viewer.exe` without the demo flag to try that tool.

```powershell
$env:WRT_GPU_UI = '1'
.\remote-workspace.exe --demo
$env:WRT_GPU_UI = $null
```

The setting applies to new processes launched from that shell. Close and reopen normally to restore native drawing. Ctrl+B toggles navigation. Ctrl+K in Remote Manager returns to search. F6 changes the active split pane.

Rust calls Direct2D and DirectWrite on hardware window targets for selected controls. Remote Manager covers idle connection cards and tabs. The viewers cover navigation and eligible headers. Draw counters cannot establish coverage of every header. Native lists, high contrast and incompatible contexts retain Windows drawing. RDP decoding and SSH transport are unchanged.

## Results

Windows x64, RTX 3060 Ti. Each cell shows median / p95 milliseconds, lower is better. Six warmups and 60 synchronous samples per action per mode on an isolated desktop. Viewer inputs are synthetic. Remote Manager uses a demo split. Each GPU run advanced the presentation counter on all 60 redraws. Hidden controls may skip toggle draws. Timings exclude display scanout and cannot establish live RDP FPS.

| App | Native redraw | GPU redraw | Native toggle | GPU toggle |
|---|---:|---:|---:|---:|
| Remote Manager | 19.49 / 34.19 | 22.70 / 35.27 | 25.95 / 43.01 | 28.21 / 62.01 |
| Event Viewer | 19.98 / 35.36 | 21.97 / 36.16 | 31.57 / 60.49 | 63.78 / 84.39 |
| Network Viewer | 8.70 / 11.22 | 27.01 / 31.51 | 18.76 / 26.55 | 20.94 / 37.63 |
| Service Viewer | 8.90 / 23.36 | 11.68 / 19.96 | 20.58 / 43.02 | 19.89 / 28.12 |
| Resource Viewer | 11.45 / 25.66 | 12.31 / 15.35 | 31.73 / 67.13 | 35.21 / 90.30 |
| Firewall Viewer | 13.97 / 20.92 | 18.79 / 39.97 | 26.23 / 42.96 | 33.76 / 68.21 |

Median redraw regressed in all six tools. Service Viewer toggle improved slightly in this run. Keep GPU mode experimental. [Next measurements](ROADMAP.md) · [Previous preview](USABILITY-PREVIEW.md)

The [Windows build](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50695427749) passed at e0d68c0. Local release checks passed formatting, strict Clippy, 140 routine tests, 25 additional Remote Manager tests and one timezone test. Both renderer settings passed viewer startup and navigation on the CI bundle. Remote Manager passed single-display layout, UI Automation password masking, dual loopback SSH input isolation and certificate acceptance and rejection tests. Fixed GPU cleanup before process exit. The harness checks exit status and waits for Event Viewer channel discovery before querying. Event timings were repeated separately after that readiness fix.

Still open are physical RDP comparison, mixed-monitor DPI, screen readers and independent GPU replication. Windows only. No Mac package changes.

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

![Remote Manager example](guide/preview4/single.png)

### Event Viewer

![Event Viewer example](guide/preview4/event.png)

### Network Viewer

![Network Viewer example](guide/preview4/network.png)

### Service Viewer

![Service Viewer example](guide/preview4/service.png)

### Resource Viewer

![Resource Viewer example](guide/preview4/resource.png)

### Firewall Viewer

![Firewall Viewer example](guide/preview4/firewall.png)
