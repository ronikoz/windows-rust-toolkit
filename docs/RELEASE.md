# Windows build and release

## Combined evaluation archive

From a clean commit, build the individual candidates first. Run `python scripts/package-toolkit.py toolkit.zip --event event.zip --service services.zip --network network.zip --firewall firewall.zip --resource resource.zip` with the actual ZIP paths. Check the revision and hashes, test the extracted folder with scripts/test-workspace.py, and publish a separate SHA256SUMS.txt with each archive. Roll back by closing the apps and extracting the previous verified release into a new directory.

Each tool has its own ZIP, tag series and checksum file. Use the [download table](../README.md#download-for-windows-x64) to identify the current tag for each product. Existing releases are immutable by convention. Do not reuse tags or attach a newer binary to an older release.

## Continuous checks

[Windows verification](../.github/workflows/windows.yml) runs on main and codex branch pushes, pull requests, manual dispatch and Mondays at 05:17 UTC. A Windows runner checks out full history with read-only contents access and without persistent checkout credentials. The workflow cannot publish releases. Review the workflow and build scripts before running untrusted changes. This workflow does not configure branch protection.

[ci-windows.ps1](../scripts/ci-windows.ps1) retrieves pinned scanner archives, verifies their SHA-256 hashes, fetches locked dependencies and runs [check-security.ps1](../scripts/check-security.ps1). Checks include Gitleaks, RustSec, crate archive hashes, formatting, Clippy, native tests and builds. Warnings fail the native audit. All seven tracked lockfiles are included. Compiler deprecations in transitive dependencies are distinct from RustSec findings. [Preview artifacts](PREVIEWS.md) expire after 14 days. They do not update release assets. A weekly failure needs triage even when no source changed.

To add another product, include its locked manifest in both scripts and the inventory generator. Add its own test, portable build and notice checks. Keep host-dependent checks separate from CI.

## Release checklist

1. Review a clean checkout of the intended commit, including untracked files. Confirm the exact GitHub Actions revision and review dependency warnings. Check for local machine data in screenshots, notes and package contents. The README images were captured from isolated copies of the native UI using synthetic records.
2. On a standard-user Windows desktop, run [the native tests](../CONTRIBUTING.md) and [the firewall comparisons](../firewall/README.md). Do not change policy to force a fixture to pass.
3. Build outside the repository. The commands below expect PowerShell 7.5+, Python 3.11+, the pinned Rust MSVC toolchain and Visual Studio C++ Build Tools with a Windows SDK. Start in the repository root with a populated Cargo cache. Run the verification script before packaging.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
.\scripts\ci-windows.ps1
$work = [IO.Directory]::CreateTempSubdirectory('toolkit-release-').FullName
foreach ($n in 1,2) {
    $env:CARGO_TARGET_DIR = Join-Path $work "target-$n"
    python firewall/package-preview.py "$work\fw-$n.zip" --release
    Expand-Archive "$work\fw-$n.zip" "$work\fw-$n"
}
if ((Get-FileHash "$work\fw-1\firewall-viewer.exe").Hash -ne
    (Get-FileHash "$work\fw-2\firewall-viewer.exe").Hash) { throw 'Build mismatch' }
```

4. Verify the archive revision, embedded checksums, dependency inventory, licenses and notices. Retest the extracted GUI. For a new Event Viewer release, use `python scripts/package-candidate.py "$work\event"` instead. The Event Viewer packager builds twice internally.
5. After authorization, tag the tested revision, publish a prerelease with the versioned ZIP, executable, checksums, guide and limitations. Re-download every asset and compare it with the original. Check that the README links point to those exact files. A hash is not a code signature. Company approval is separate.
6. If verification fails, prevent further distribution, preserve the evidence privately and revert the download link to the last verified version. Issue a new tag for a correction. For the first release, remove the affected download link until a replacement is verified.

## Service Viewer release

Use the same isolated target directories and checks as Firewall Viewer. Run the following from the repository root with a new external output path.

~~~powershell
python firewall/package-preview.py "$work\service.zip" --release --services
Expand-Archive "$work\service.zip" "$work\service"
.\scripts\test-services.ps1 "$work\service\service-snapshot.exe"
.\scripts\test-service-ui.ps1 "$work\service\service-viewer.exe"
~~~

Compare both executable hashes across independent builds. Keep local diagnostic logs out of release assets. The extended Event Viewer regression accepts -PauseSeconds 120 on scripts/test-live.ps1 and -LiveSeconds 60 on scripts/test-gui.ps1.

## Network Viewer release

Build twice in separate CARGO_TARGET_DIR folders using the Firewall procedure and this command for each new output path.

~~~powershell
python firewall/package-preview.py "$work\network.zip" --release --network
Expand-Archive "$work\network.zip" "$work\network"
.\scripts\test-network.ps1 "$work\network\network-snapshot.exe"
.\scripts\test-network-ui.ps1 "$work\network\network-viewer.exe"
~~~

Compare archive hashes. Verify the manifest revision, dependency notices and extracted executable hashes. The release tag prefix is network-v. Publish the ZIP with a separate SHA256SUMS.txt and verify both anonymous downloads.
