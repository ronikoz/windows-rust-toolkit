# Windows Preview 6

[Five viewers](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Windows-Viewers-Preview-6-x64-unsigned.zip) · [Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Remote-Manager-Preview-6-Windows-x64-unsigned.zip) · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/SHA256SUMS.txt)

Extract to a new folder. Keep the viewers together. For Remote Manager, start with the disconnected demo. Normal launches use your existing catalogue. Back it up before editing profiles. Saved passwords live separately in Windows Credential Manager. See [connection management](../remote/README.md#windows-preview-6).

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

Remote Manager centers icons and captions together, uses rounded focus outlines and makes New profile easier to find. Folder, Subfolder and Import share the sidebar background. The five viewers have revised toolbar spacing, rounded controls and mint primary actions. [See the new screenshots](../README.md#preview-6-walkthrough).

## Validation

Both ZIPs use source [60905c3](https://github.com/ronikoz/windows-rust-toolkit/commit/60905c3ebb4040e64e841ec846c84516d4a3fce4). The tag includes the updated guides. [Windows verification](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50698997818) and [Mac compatibility checks](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50698997828) passed. This release updates Windows only.

- Formatting, strict Clippy and 141 routine tests passed, plus 25 Remote Manager checks and one timezone test.
- All five packaged viewers passed startup and navigation with experimental drawing on and off. The packaged Event Viewer CLI passed Get-WinEvent comparisons and export tests. Three live records matched with zero reported drops during the short test.
- Remote Manager passed single-display layout checks, password field masking, split SSH input isolation, independent disconnect and local TLS acceptance and rejection cases.
- Mixed-monitor scaling, screen readers and a physical RDP comparison remain open. For rollback, close Preview 6 and reopen the prior build from a separate folder.

## UI timings

Median / p95 milliseconds on one Windows PC with an RTX 3060 Ti. Six warmups and 60 samples per mode and action. Viewer fixtures use synthetic snapshots. Remote Manager uses the release executable with the demo split. A toggle includes a redraw. The GPU mode uses native fallback and remains opt-in. Timings exclude scanout and live RDP frame delivery.

| App | Native redraw | GPU redraw | Native toggle | GPU toggle |
|---|---:|---:|---:|---:|
| Remote Manager | 21.25 / 39.49 | 15.85 / 20.80 | 25.55 / 33.65 | 27.97 / 44.70 |
| Event Viewer | 14.58 / 30.23 | 28.66 / 49.55 | 37.54 / 61.71 | 28.09 / 49.51 |
| Network Viewer | 11.64 / 18.32 | 8.38 / 10.53 | 20.30 / 68.06 | 21.18 / 39.12 |
| Service Viewer | 17.27 / 32.23 | 8.78 / 16.05 | 22.75 / 53.52 | 21.61 / 39.65 |
| Resource Viewer | 17.63 / 38.52 | 9.79 / 22.95 | 29.17 / 57.12 | 29.53 / 56.75 |
| Firewall Viewer | 15.10 / 28.66 | 15.36 / 46.55 | 24.73 / 36.38 | 29.84 / 58.86 |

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
