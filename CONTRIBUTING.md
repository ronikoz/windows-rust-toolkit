# Contributing to Windows Rust Toolkit

The native tools are Event Viewer, Firewall Viewer and [Service Viewer](docs/SERVICE-SNAPSHOT.md). See [the firewall build and test instructions](firewall/README.md) for its separate Cargo manifest. Keep collection local, bounded and read-only. Preserve Windows access denials and never request elevation automatically. Avoid new dependencies for work the current Windows bindings can perform.

## Reproduce your change

For Event Viewer, use a Windows x64 development machine, stable Rust with the MSVC toolchain and PowerShell 7.5 or newer. Run from the repository root.

```powershell
cargo fmt --all --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
cargo build --release --locked
.\scripts\test-g2.ps1 -Exe .\target\release\event-viewer-poc.exe
.\scripts\test-live.ps1 -Exe .\target\release\event-viewer-poc.exe
.\scripts\test-exports.ps1 -Exe .\target\release\event-viewer-poc.exe
.\scripts\test-gui.ps1 -Exe .\target\release\event-viewer.exe
```

Integration tests need the local Windows logs and an interactive desktop for GUI automation. The GUI suite assumes Application contains VSS event 8224, Security access is denied, PowerShellCore/Operational receives activity and Python has comtypes. Report unmet assumptions separately. Do not weaken machine policy or change audit settings for tests.

## Submit a focused change

Include the problem, behavior before and after, test commands and limits. For collector changes, compare stable record IDs and timestamps with Get-WinEvent. For UI changes, check keyboard use, a narrow window, system colors and an empty query. Include synthetic test cases and sanitized images only.

Never attach real EVTX files, customer exports, tokens or host-specific logs. Use [the security policy](SECURITY.md) for confidential reports.
