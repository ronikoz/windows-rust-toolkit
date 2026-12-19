# Windows Rust Toolkit roadmap

## Current status

[Windows x64 downloads](../README.md#download-for-windows-x64) include four viewers. [Resource Viewer and the new layouts](../README.md#viewer-previews) remain in local development. [Remote Manager](../README.md#remote-manager) is available as a [standalone Windows Alpha 2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip) with loopback SSH evidence. Windows desktop sign-in and successful mixed sessions still need independent validation. [The native macOS preview](REMOTE-MANAGER-MACOS.md) builds on Apple Silicon and tests two independent AppKit SSH panes. Next validate real shells, accessibility and keyboard layouts.

## Next validation work

1. Run Remote Manager against a disposable Windows desktop and a real SSH shell. Verify keyboard ownership, reconnect and independent disconnect.
2. Test the redesigned interfaces at 125%, 150% and 200% scaling. Include high contrast, keyboard-only navigation, Narrator and VoiceOver.
3. Review dependency warnings, refresh release evidence and package each approved build with a distinct tag. Keep interactive clients separate from the read-only viewer bundle.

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
