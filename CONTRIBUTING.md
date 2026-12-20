# Contributing to Windows Rust Toolkit

Pick one problem you can reproduce. You can [test a release](#test-without-building), [report a bug](#report-a-bug-safely), [run a small Rust test](#run-your-first-rust-test) or [find the right app](#choose-the-right-project). For larger changes, [discuss the idea](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) before investing in an implementation.

## Test without building

1. [Verify and extract the Windows viewer bundle](README.md#verify-and-open-a-download). Open Network Viewer as a standard user.
2. Press **Ctrl+K**, type `unknown-command-xyz` and press **Enter**. No command should run. Press **Esc** to dismiss the palette.
3. Reopen it, type `shortcuts` and press **Enter**. Check that you can read the keyboard guide. Try the same sequence with Narrator, high contrast or a narrow window.

If a [walkthrough](docs/WALKTHROUGH.md) is confusing, a small wording fix is welcome. Include the exact control name and what the reader should see next. Use synthetic screenshots only.

**Optional automated check.** With the repository checked out and a 64-bit Python interpreter on Windows, run the following from the repository root. Select the extracted folder containing all five viewer executables. The [workspace test](scripts/test-workspace.py) opens a private desktop and needs Python assertions enabled. It reads local system data, so keep the report private.

```powershell
$bundle = Read-Host 'Extracted viewer folder'
$report = Join-Path $env:TEMP "viewer-check-$(New-Guid).log"
python .\scripts\test-workspace.py $bundle $report
```

Expect a pass line for each viewer. If a check stops, note the viewer and action. An empty results table can prevent the layout checks from starting.

## Report a bug safely

Search existing issues first. Use the [bug form](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md) for unexpected behavior. Give the app, release tag or commit, OS build, architecture, privilege level and exact steps. For display problems include scaling, input method and selected display settings.

**Fictional example** — “Network Viewer, [tag], [Windows build], x64, standard user, 150% scaling. Press Ctrl+K, enter an unmatched command and press Esc. Expected the palette to close. It stayed open on both attempts.”

- Recreate the problem with fictional data. Omit real hostnames, addresses, usernames, paths and customer identifiers. Never attach logs, EVTX files, exports, profiles, credentials, tokens or crash dumps to an issue or PR.
- For a suspected vulnerability or data exposure, stop sharing the affected output. Follow the [security policy](SECURITY.md) and [report privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new). If private reporting is unavailable, ask for a private channel without disclosing details.

## Run your first Rust test

On Windows x64, install Git, Rust via rustup and the Visual Studio C++ build tools with the Windows SDK. Use PowerShell 7.5 or newer. Fork the repository, clone your fork and open PowerShell in the folder containing this file. The [toolchain file](rust-toolchain.toml) pins Rust, rustfmt, Clippy and the Windows MSVC target. The first run may download tools and dependencies.

```powershell
rustup show active-toolchain
cargo test --locked --bin event-viewer-poc -- missing_and_zero --exact
```

Look for **one passed test**. Zero tests means the filter did not match. The [test in src/main.rs](src/main.rs) feeds synthetic XML to [the event parser](src/event.rs). It checks that a zero event level stays zero, a missing record ID stays absent and an escaped provider name decodes correctly. It needs no access to live logs.

## Choose the right project

Root Cargo commands cover Event Viewer. Each other app has its own manifest and lockfile. Run commands from the repository root.

| Project | Manifest | Where to check behavior |
|---|---|---|
| Event Viewer | [Cargo.toml](Cargo.toml) | Compare stable record IDs and timestamps with `Get-WinEvent`. |
| Network Viewer | [network/Cargo.toml](network/Cargo.toml) | Compare `Get-NetTCPConnection`, `Get-NetUDPEndpoint` and numeric `netstat` output. |
| Service Viewer | [services/Cargo.toml](services/Cargo.toml) | Compare `Win32_Service` and `Get-Service`. |
| Firewall Viewer | [firewall/Cargo.toml](firewall/Cargo.toml) | [Build and test](firewall/README.md#build-and-test) against local rules and associated filters. |
| Resource Viewer | [resource/Cargo.toml](resource/Cargo.toml) | [Run the sampler](resource/README.md) and match PID, process start time and sampling interval. |
| Windows Remote Manager | [remote/embedded/Cargo.toml](remote/embedded/Cargo.toml) | [Prepare dependencies before building](remote/README.md#build-and-test-the-embedded-client), then run isolated GUI and loopback tests. |
| Mac Remote Manager | [remote/macos/Cargo.toml](remote/macos/Cargo.toml) | Follow the [native build and SSH checks](docs/REMOTE-MANAGER-MACOS.md#build-locally). Use your branch for changes under review. |

Keep viewer collection local, bounded and read-only. Preserve access denials and unavailable fields. Never request elevation automatically. Remote Manager accepts interactive input. Test with isolated fixtures and authorized lab systems, keeping certificate and SSH host-key checks enabled.

## Event Viewer checks

Run the first four commands for a release build and its Rust checks. The remaining commands exercise the CLI and GUI against the local system. The example uses Cargo’s default target directory.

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

```powershell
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
```

For endpoint races, record aggregate differences across samples. Never hide a mismatch by deleting the failing assertion. See [Network Viewer validation](docs/NETWORK-VIEWER.md).

## Open a pull request

1. Create a short-lived branch in your fork from the latest `main`. Keep the change to one user-visible problem. Link the issue if there is one.
2. Reproduce the problem before the fix. Add a regression test or explain why a manual check is more useful. For UI changes check keyboard navigation, a narrow window, system colors and an empty result.
3. Run the relevant checks above. Changes to [src/snapshot_window.rs](src/snapshot_window.rs) affect both Network and Service Viewer, so run both GUI suites. For a documentation change, preview the Markdown and check links and commands.
4. Review `git status --short`, `git diff` and `git diff --cached`. Exclude generated dependencies, unrelated formatting, local data and build artifacts. Commit the intended files and push the branch to your fork.
5. Open a PR against upstream `main`. Fill in the [PR template](.github/pull_request_template.md) with before and after behavior, commands, results, OS and any skipped checks. Explain new permissions, dependencies and release risks. Update the relevant guide if behavior changed.

Review the [Windows](.github/workflows/windows.yml) or [Mac](.github/workflows/mac.yml) checks for your change. If a test depends on hardware, privileges or data you lack, say what remains unverified.
