# Windows Rust Toolkit security review

> Historical record. For archived comparison builds and current dependency checks see [the follow-up](ENDPOINTS.md).

**Historical baseline.** The [G4c follow-up](G4C.md) supersedes the original dependency results, XML fallback behavior, export implementation and build validation. Retain this report for the original decision record.

**15 December 2026 · Company approval pending.** Recommend a controlled evaluation of the native GUI and CLI on a test workstation with synthetic or approved logs. Exclude the preview, benchmark binaries and test harnesses from deployment. This review records engineering evidence. Only the company's authorized reviewer can accept residual risk.

## Scope and method

Reviewed the local candidate based on `a9caf74` including the pending GPUI changes. The scope covers first-party Rust, Windows manifest and build script, Cargo manifests and locks, PowerShell and Python utilities, documentation and the synthetic illustration. Used repository-wide source searches, targeted manual inspection of data and privilege boundaries, executable signature checks, tests, secret scanning and dependency analysis. This is a scoped review, without line-by-line verification of every source file or third-party implementation. No customer data, runtime logs or private source were uploaded to an external scanner.

## Decision record

| Area | Observed behavior | Residual risk and required control |
|---|---|---|
| Local collection | `src/local.rs` and `src/local/live.rs` use local queries and subscriptions. The native manifest requests asInvoker. No application service, driver, log-clearing operation or explicit remote collector was identified. | An already elevated launcher passes its privileges to the process. Test with a genuine restricted account. Confirm runtime egress on a managed workstation including the Windows file dialog, which can browse network paths. |
| Input and native code | Numeric filters are parsed, provider quotes are restricted, and XML rendering checks even sizes up to 4 MiB. `src/event.rs` parses rendered XML. The collector opens local publisher metadata. | Win32 callbacks, pointers, OS parsers and publisher resources remain trusted boundaries. Use trusted archives only. Require independent review of native buffer handling, callback lifetimes and failure paths before accepting arbitrary archives. |
| Resource use | Historical reads have limits and cancellation. Worker queues are bounded. Live capture reports drops. | Cancellation is cooperative. A blocked OS call, high event volume or large messages can delay completion. Capture is unsuitable as an authoritative audit trail. Validate sustained load independently. |
| Exports | `src/export.rs` uses exclusive temporary creation, flush and a no-overwrite hard link. The GUI defaults its review dialog to Cancel. CLI export requires confirmation. CSV prefixes formula-like strings. | Plaintext files inherit directory permissions. A crash can leave sensitive temporary files. Directory checks precede use and do not guarantee stable path identity. Use a private, unsynced local folder with controlled ACLs and retention. Inspect abandoned files. Import CSV as text. |
| Display and shell | The GUI shows event content. CLI stdout, redirected output, transcripts and screen captures can preserve it. | Metadata itself may identify people or systems. Follow data-classification rules for every output. Redact before sharing. |
| Developer tools | The preview compiles the collector directly. Benchmarks and Python UI Automation are separate. Test scripts launch processes, use real local events, create temporary archives and exports, and can terminate test children. | Run only from a trusted checkout with a trusted PATH and private temporary directory. Inspect mode can save screenshots. Do not distribute developer tools to endpoints. |
| Build and delivery | Root `build.rs` embeds the manifest. Rust 1.100.1 and three lockfiles are pinned. All three local release EXEs returned NotSigned. | Require controlled builds, trusted build inputs, third-party notices, release provenance and an approved signing or exception decision. A hash identifies a file but cannot establish publisher trust. |

## Package results

Cargo Audit 0.23.0, [RustSec database](https://github.com/RustSec/advisory-db/tree/e38d1f9528843c0beafa140dfd9f646e74728dec), 1,650 advisories. Counts exclude the local root. Windows metadata uses all features for x86_64-pc-windows-msvc and includes build dependencies. The same package may occur in multiple projects.

| Project | Locked crates | Windows | Build scripts / procedural macros | Audit result |
|---|---:|---:|---:|---|
| Native | 60 | 28 | 7 / 2 | Exit 0, no vulnerability matches, chrono warning |
| GPUI | 583 | 326 | 40 / 33 | Exit 0, no vulnerability matches, chrono, paste and ttf-parser warnings |
| Benchmarks | 348 | 138 | 21 / 12 | Exit 1, two quick-xml matches and five maintenance warnings |

- **Open benchmark advisories.** [RUSTSEC-2026-0194](https://rustsec.org/advisories/RUSTSEC-2026-0194.html) and [RUSTSEC-2026-0195](https://rustsec.org/advisories/RUSTSEC-2026-0195.html) report CPU and memory exhaustion concerns in quick-xml 0.30.0. Both specify a fix from 0.41.0. The benchmark lock reaches this crate through wayland-scanner and zbus_xml via the optional eframe graph. None of the three Windows graphs includes it. Keep non-Windows probes on hold pending updated parent dependencies or retirement of the old probe. No advisory suppressions or dependency changes were made.
- **Native maintenance decision.** [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) flags chrono 0.4.46 as unmaintained. Both native and GPUI use it. Evaluate migration and repeat UTC, daylight-saving and Get-WinEvent comparisons, or document a time-limited exception with an owner.
- **Development-only warnings.** paste 1.0.15 (RUSTSEC-2024-0436) and ttf-parser 0.25.1 (RUSTSEC-2026-0192) appear in both development Windows graphs. Benchmark-only zvariant 4.2.0, zbus_names 3.0.0 and zvariant_derive 4.2.0 (RUSTSEC-2026-0370 through 0372) were absent from Windows metadata.
- All external locks use crates.io. Cached Windows archive SHA-256 values matched Cargo.lock for every Windows entry. This does not verify extracted files or build-script behavior. The Windows native license declarations offer MIT or Apache-compatible choices with an additional Unicode-3.0 obligation for unicode-ident. Inventory licenses separately from legal approval.
- The test-only Python package comtypes 1.5.0 declares MIT. Its [PyPI version metadata](https://pypi.org/pypi/comtypes/1.5.0/json) returned no vulnerability entries during review. The published wheel SHA-256 is `c648ed3b243b1eb3b7cb893a873d1b35104ca1c8922061f4b1efafeb255bacb5`. The installed copy was not attested. PowerShell, Python, Rust, the Windows SDK, MSVC and OS components need separate endpoint patch review.

## Reproduce the evidence

Gitleaks 8.30.1 reported no matches in the baseline Git history or the staged snapshot. Pattern matching cannot rule out all secrets. The synthetic screenshot is the only image added.

| Lockfile | SHA-256 of reviewed bytes |
|---|---|
| Cargo.lock | `ce54c9664a4b165c28e885b2c64986e52296347dbbdf8ba6cb1d3098cee94e5b` |
| bench/Cargo.lock | `70507f98fdcb8bae28401b2995ad98ec3a8223f11f550388d3e31b37d02f704e` |
| experiments/gpui/Cargo.lock | `47b5674c0578f895550cd187c4c19bb028f269d93eba3a814a414aa587958a02` |

Use an approved build host with Python 3.11+, PowerShell 7.5+, Git, Gitleaks 8.30.1 and Cargo Audit 0.23.0. Initial dependency fetches and advisory refresh need network access. Run each audit separately and retain its exit status. Store evidence outside the repository.

```powershell
git rev-parse HEAD
gitleaks git . --redact --no-banner
foreach ($project in '.', 'bench', 'experiments/gpui') {
    cargo metadata --locked --all-features --filter-platform x86_64-pc-windows-msvc --format-version 1 --manifest-path "$project/Cargo.toml" | Out-Null
    if ($LASTEXITCODE) { throw "Metadata failed for $project" }
    cargo audit --file "$project/Cargo.lock"
    Write-Output "$project audit exit $LASTEXITCODE"
}
python scripts/package-inventory.py > "$env:TEMP/toolkit-inventory.json"
if ($LASTEXITCODE) { throw "Inventory failed" }
```

The inventory includes exact versions, archive hashes, lock digests and Windows license and build flags. Use the [native checks](G4.md) and [preview checks](G4B.md) separately. For this review the offline release build, eight native unit tests including the Israel timezone case, G2, live, exports and native GUI tests exited 0. See [implementation history](IMPLEMENTATION-STATUS.md) for previous preview tests and limits.

## Approval actions

1. Engineering should resolve or formally disposition the dependency findings above and supply a reviewed package inventory and notices.
2. Security should independently review unsafe Windows code and verify standard-user access, network activity, output handling and cleanup on a clean managed test machine.
3. Release engineering should rebuild the selected native binaries from the approved revision, scan them with company endpoint tools, record signatures and hashes and test rollback. Closing the tool and removing the binaries leaves exports and transcripts subject to retention policy.
4. Record reviewer, date, exact commit, binary hashes, permitted data, rollout scope, exceptions and expiry in the internal approval record. No sign-off is recorded here.
