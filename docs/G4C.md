# G4c · Native Event Viewer evaluation and signing handoff

> Historical record. For archived comparison builds and current dependency checks see [the follow-up](ENDPOINTS.md).

15 December 2026. **Unsigned, for controlled evaluation only.** Source integration does not authorize deployment. The native GUI and CLI are the only candidates. Exclude GPUI, benchmarks, developer scripts and local logs from distribution.

## Review disposition

A separate Codex agent inspected the ten original production Rust files and reviewed the changes including the new Windows output adapter. The agent marked all eight identified findings addressed on reinspection. This was an independent automated review within the project. Company security review remains outstanding.

| Finding | Change and evidence |
|---|---|
| Export path integrity | Retain directory handles without write or delete sharing. Inspect the destination without following its final link. Publish by renaming the exclusive temporary file handle with replacement disabled. Cleanup uses that handle. Windows tests covered parent rename denial, concurrent destination preservation, no overwrite and cancelled export cleanup. Use private, trusted directories. Forced termination can leave sensitive temporary files. |
| Paused live selection | Completion now discards selection when leaving a frozen snapshot. The GUI suite exercised live pause and resume. Eviction at the exact completion boundary was reviewed statically. |
| Timer startup | Abort window creation if the timer cannot be created. No failure injection performed. |
| Reentrant UI callbacks | Release state borrows before updating control text and channel lists. Static review and normal GUI regression passed. |
| Unexpected raw XML | CLI message errors no longer implicitly include raw XML. The G2 comparison checks missing-message handling. |
| Incomplete historical stdout | Exit 2 for cancellation, scan limit or deadline. Exit 0 for a completed page or exhausted query. Errors including discarded exports return 1. Update callers that previously treated cancellation as success. |
| UTF-16 truncation | Avoid splitting a surrogate pair. A small-buffer regression passed. |
| Message loop | Propagate GetMessageW errors separately from normal quit. Reviewed statically. |

## Dependencies and automated checks

Replaced chrono with time 0.3.55. Upgraded the isolated eframe probe to 0.38.0 and adapted its UI entry point. Cargo Audit 0.23.0 used [RustSec revision e38d1f9](https://github.com/RustSec/advisory-db/tree/e38d1f9528843c0beafa140dfd9f646e74728dec). The two earlier quick-xml matches cleared without suppression. Gitleaks 8.30.1 scanned Git history and staged changes. Archive checksums matched for Windows dependencies. Counts exclude the project itself.

| Scope | Locked / Windows | Vulnerability matches | Maintenance warnings |
|---|---:|---:|---|
| Native | 42 / 30 | 0 | None |
| Bench | 319 / 125 | 0 | zbus_names, zvariant, zvariant_derive |
| GPUI | 582 / 331 | 0 | paste, ttf-parser |

Development warnings remain open. Keep these graphs out of the native build. Review upstream replacements or retire the probes before promoting either. The checks fail on native warnings or any vulnerability match. They do not prove absence of defects or inspect every dependency implementation.

## Local verification

Rust 1.100.1, x86_64-pc-windows-msvc, PowerShell 7.7.0, Python 3.13 and test-only comtypes 1.5.0. The commands below assume a populated Cargo cache and approved tools on PATH. Run in PowerShell from the repository root. Use a new output path. Build only from an inspected checkout. See the [baseline](SECURITY-REVIEW.md) for metadata preparation.

```powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static -C link-arg=/Brepro'
.\scripts\check-security.ps1
cargo test --locked --offline --release -- --include-ignored
cargo test --locked --offline --release --manifest-path experiments/gpui/Cargo.toml --config 'profile.release.opt-level=2' --config 'profile.release.lto=false' --config 'profile.release.codegen-units=32' -- --include-ignored
$out = Join-Path $env:TEMP "evt-$([guid]::NewGuid())"
python scripts/package-candidate.py $out
$bin = Join-Path $out 'build-1\release'
$cli = Join-Path $bin 'event-viewer-poc.exe'
.\scripts\test-g2.ps1 $cli
.\scripts\test-live.ps1 $cli
.\scripts\test-exports.ps1 $cli
.\scripts\test-gui.ps1 -Exe "$bin\event-viewer.exe"
.\scripts\test-standard.ps1 -Bin $bin
.\scripts\test-sandbox.ps1 -Bin $bin
```

- Native formatting, Clippy, all-feature benchmark check, 11 native test executions including the Israel timezone case, six preview tests and G2, live, export and GUI suites passed locally with exit 0. The timezone test requires Israel Standard Time. The preview oracle checked 500 records each from Application and System. Preview tests used the optimized test override without native packaging flags. Historical preview memory figures are not measurements of this revision.
- Non-elevated host run, ten netstat samples, no owned TCP or UDP endpoints seen during GUI startup and live System capture. Sampling can miss transient activity and OS-mediated traffic. Repeat with company endpoint telemetry including file dialogs, archive reads and exports.
- The first clean guest failed with status 0xC0000135. The CLI imported VCRUNTIME140.dll, absent in that guest. The static runtime build passed twice on fresh network-disabled Windows Sandbox build 26100. The guest reported a non-elevated session, 1,195 channels, ten ordered System record IDs matching Get-WinEvent and a responsive GUI that closed normally. This is a smoke test. A managed corporate workstation with company controls remains untested.
- Two isolated output directories on the same host produced identical unsigned executable hashes. Cross-host reproducibility is unverified. The GUI SHA-256 was `52DE1852AAFFF9078C21F56A95399E5D69E3C5B9CA5452AFC8F303E3900D7621`. CLI SHA-256 was `33CCB4E87668FE0E3E0751D4EADE42B1E0C92CF3A8F1F8F78717B6E25D0E102C`.

## Company handoff

1. Check out the approved revision in a clean controlled builder. Match the manifest revision, both SHA-256 values, inventory, notices and compiler. Review the linked MSVC runtime licensing separately. Quarantine any mismatch.
2. Have the company security team review the code, scan both files and confirm endpoint policy, network and data handling on an approved restricted workstation. Record exceptions and owners.
3. Sign copies of the two EXEs using the approved corporate signing service or [SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool) with an authorized certificate, SHA-256 file digest and approved RFC 3161 timestamp. Keep private keys in the company signing system.
4. Run `signtool verify /pa /all /v` for each file. Verify publisher, chain, timestamp and signatures. Record new signed hashes separately, repeat smoke tests and retain the unsigned manifest for provenance. Have the authorized reviewer sign off on scope, date and rollback before rollout.
5. To roll back an approved pilot, close the tools and remove the distributed files. Retain or securely dispose of exports, transcripts and screenshots under company policy. No service or driver needs removal.
