# Windows Rust Toolkit development roadmap

[Preview 6](PREVIEW-6.md) ships revised buttons and keyboard focus indicators across all six Windows tools. [Regular downloads](../README.md#download-for-windows-x64) remain available. Mac Remote Manager follows its own SSH release track.

## Preview 5 — shipped changes

Reduced per-control GPU submissions and added bounded text layout caching. Remote Manager uses native painting during changes to pane geometry. The [results](PREVIEW-5.md) show why GPU rendering remains optional.

## Next — reduce redraw work

1. Profile Remote Manager split view and Event Viewer sidebar toggles. Measure invalidation, text layout, target reuse and presentation separately. Compare one composited surface with current per-control targets.
2. Repeat the [benchmark](PREVIEW-5.md) on integrated and discrete GPUs. Measure input-to-present latency, idle CPU, memory and device recovery. Keep acceleration optional until repeated median and p95 timings match or improve on native drawing without visual regressions.
3. Check keyboard focus, high contrast, Narrator and mixed monitor scaling at 100–200%. Require readable rows and controls with either renderer.

## Remote Manager beta

- Verify reconnect, input ownership, certificate review, keyboard layouts and peripherals in a disposable lab. Compare sustained frame delivery with MSTSC against the same physical target. Publish resolution, transport, workload and frame drops.
- Test credential replacement, deletion and recovery with disposable accounts. Make saved entries discoverable before deleting the last matching profile.
- On Mac, validate packaged SSH split view, VoiceOver and key handling across supported versions. Track Developer ID signing and notarization separately.

## Viewer release candidates

Repeat Event Viewer parity against Get-WinEvent including interruptions and exports. Compare network endpoints, services, process sampling and firewall filters with Windows snapshots. Test cross-tool navigation under PID reuse and access denial. Retain read-only operation and bounded history.

## Release and contribution gates

Require locked builds, tests, accessibility evidence, dependency review, notices, verified ZIP hashes and rollback instructions. [Contribute](../CONTRIBUTING.md) by reproducing a benchmark, reporting a keyboard failure or adding a synthetic regression test. Include OS, adapter, scale and steps. Remove hostnames, credentials and real event data. Use [private disclosure](../SECURITY.md) for security issues.

## Later exploration

Evaluate Proximity Lock separately. Start with Bluetooth monitoring and simulated walk-away events. Require calibration, smoothing, delayed locking, suspension and local history before opt-in locking. No passwords, automatic unlocking or telemetry.

## Earlier milestones

The entries below record earlier development decisions and test results. See the links above for current availability.

Event Viewer is the first standalone tool. **Firewall Viewer is second**, ahead of Resource Monitor. Win32 remains the supported local beta throughout the comparison. Each milestone requires recorded evidence before changing defaults.

| Stage | Deliverable | Decision |
|---|---|---|
| G1–G4 | Read-only engine, CLI, historical queries, live and exports, native beta | Preserve the [G4 baseline](G4.md) and open release checks |
| G4b | [GPUI evaluation and results](G4B.md), operator console, switchable themes, asynchronous data and a reproducible comparison | Keyboard and UI Automation follow-up implemented. Retain native pending broader accessibility and performance evidence |
| G4c | [Native engineering checks and signing handoff](G4C.md) | Unsigned evaluation only. Company review pending |
| GPUI follow-up | Cover archive, live, export and cancellation parity if GPUI remains viable. Run Narrator, high contrast, DPI, RDP, GPU fallback and clean VM tests | Require all existing gates plus user task evidence before switching |
| G4d | Improve public-facing README, synthetic screenshots, benchmark method and results, build and privacy guidance, dependency review and packaging | Prepare locally. Publication requires separate approval |
| F1 | [Firewall Viewer](../firewall/README.md) native local profile and rule inventory, filters, ticket drafts | Local preview. Verify the scope against NetSecurity before claiming coverage |
| F2 | Test managed PCs, different languages and network categories. Reconcile dynamic rules and policy sources with standard-user permissions | Preserve unknowns and surface missing sources. Add side-by-side local and remote port filters |
| F3 | Review privacy and add user-selected snapshot export and comparison. Validate keyboard navigation, display scaling and large policies | Recheck both native applications. Authorize packaging and publishing separately |
| G5–G6 | Study HyperTask's sampling and process identity approach alongside System Informer. Validate Resource Monitor on controlled workloads | Independent binary, privileges and releases. Reuse visual conventions, extract code only after actual duplication |
| G7 | Independent review, license notices, signing decision and rollback rehearsal | Authorize releases separately |

Before internal use, close the [company review actions](SECURITY-REVIEW.md#approval-actions) against a specific native build. Track preview and benchmark dependencies separately.

## Rules for subsequent tools

Ship separate Rust executables and keep each collector independent. Start with an operational question and a read-only Windows API. Validate against a second Windows interface, measure cold startup and interaction latency separately, and disclose scope limits in the UI. Use bounded in-memory snapshots, no implicit elevation and no external service. Preserve the author credit and keep exports and ticket submission under operator control.

Measure CPU work before adding GPU processing. Compare end-to-end latency, memory, idle cost and fallback behavior under RDP and on integrated graphics. Keep a GPU path only when it improves the measured workload and preserves accessibility. RustyFiles informs interaction design. No cross-product performance claim follows from that reference.

Use the same terminology, hierarchy, severity labels, keyboard conventions and configurable palettes across tools. Avoid a central shell, plugin layer or service. Track RustyFiles' GPUI fork as a maintenance cost. Only investigate a renderer fork after reproducing a blocker upstream. No competitor assets, code or performance claims are adopted.

## Public launch

After the next tools are usable, complete the [public release checklist](PUBLIC-RELEASE-CHECKLIST.md). Follow the [launch plan and draft posts](LAUNCH-PLAN.md) for the website, directory, community feedback and Product Hunt. Visibility changes and posts require separate approval.

## Event RC5, Firewall RC2 and Service RC1

These are unsigned evaluation candidates. See [the service snapshot notes](SERVICE-SNAPSHOT.md) for validation.

- Event Viewer now includes the number of visible rows sharing the selected log, provider and ID in Ticket draft. A count describes the loaded view only.
- Firewall Viewer accepts L:443 for a local port and R:443 for a remote port. A bare number still checks both ends.
- Service Viewer now has a native list, search and ticket drafts. Next validate visibility on another PC and compare changing service snapshots. Keep service controls out of scope.
- [Network Viewer RC1](NETWORK-VIEWER.md) adds numeric local endpoint snapshots. Next compare scoped IPv6 TCP, high churn and keyboard navigation on other PCs. Keep probes and DNS lookups out of scope.
- Keep Resource Monitor on the roadmap. Compare process identity and sampling with [Process Explorer](https://learn.microsoft.com/en-us/sysinternals/downloads/process-explorer). Defer [Autoruns](https://learn.microsoft.com/en-us/sysinternals/downloads/autoruns) style startup inventory until we can describe coverage across users and startup locations.
