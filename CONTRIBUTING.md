# Contributing to Windows Rust Toolkit

## Help test the operator workspace

Run `python scripts/test-workspace.py <extracted-folder> <new-log-path>` on Windows with assertions enabled. It uses a private desktop. Report the viewer, Windows build, display scale, keyboard sequence, expected result and actual result. Use synthetic examples. Keyboard, Narrator and high contrast reports are especially useful.

## Choose a contribution

- **Test** one [illustrated walkthrough](docs/WALKTHROUGH.md) with keyboard navigation or high contrast. [Report a reproducible issue](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md) using fictional data.
- **Improve a guide** by naming the exact button, the expected result and what to try if nothing appears. Use only synthetic screenshots.
- **Propose a feature** by describing the operator’s question and a read-only Windows reference for the answer. [Discuss larger changes first](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md).
- **Write code** in a fork on a short-lived branch. Keep the change focused on one workflow. Add a test that demonstrates the edge case and explain any new dependency. Open a pull request against main.

## Find the relevant source

| App | Cargo manifest | Windows comparison |
|---|---|---|
| Event Viewer | Cargo.toml | Get-WinEvent |
| Firewall Viewer | firewall/Cargo.toml | Get-NetFirewallRule and associated filters |
| Service Viewer | services/Cargo.toml | Win32_Service and Get-Service |
| Network Viewer | network/Cargo.toml | Get-NetTCPConnection, Get-NetUDPEndpoint and numeric netstat |
| Resource Viewer | resource/Cargo.toml | Compare PID and process start time over the same sampling interval |
| Remote Manager on Windows | remote/embedded/Cargo.toml | [GUI and loopback tests](remote/README.md) |
| Remote Manager on Mac | remote/macos/Cargo.toml | [AppKit and split SSH checks](docs/REMOTE-MANAGER-MACOS.md) |

Service and Network share src/snapshot_window.rs. Run both GUI suites after changing that file. Keep screenshots, traces and CLI output with real endpoints out of issues and commits.

 See [the firewall build and test instructions](firewall/README.md) for its separate Cargo manifest. Keep collection local, bounded and read-only. Preserve Windows access denials and never request elevation automatically. Avoid new dependencies for work the current Windows bindings can perform.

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

## Network and service checks

Run from the repository root on Windows x64. These tests use the default Cargo output folders. Pass -Exe if you use a custom target directory.

~~~powershell
foreach ($tool in 'network','services') {
    $manifest = "$tool/Cargo.toml"
    cargo fmt --manifest-path $manifest --check
    cargo clippy --manifest-path $manifest --release --locked --all-targets -- -D warnings
    cargo test --manifest-path $manifest --release --locked
    cargo build --manifest-path $manifest --release --locked
}
.\scripts\test-network.ps1
.\scripts\test-network-ui.ps1
.\scripts\test-services.ps1
.\scripts\test-service-ui.ps1
~~~

For endpoint races, record aggregate differences across samples. Never hide a mismatch by deleting the failing assertion. See [Network Viewer validation](docs/NETWORK-VIEWER.md).

## Submit a focused change

Include the problem, behavior before and after, test commands and limits. For Event Viewer collector changes, compare stable record IDs and timestamps with Get-WinEvent. For UI changes, check keyboard use, a narrow window, system colors and an empty query. Include synthetic test cases and sanitized images only.

Never attach real EVTX files, customer exports, tokens or host-specific logs. Use [the security policy](SECURITY.md) for confidential reports.
