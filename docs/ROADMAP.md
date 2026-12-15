# Windows Rust Toolkit roadmap

Event Viewer is the first standalone tool. Win32 remains the supported local beta throughout the comparison. Each milestone requires recorded evidence before changing defaults.

| Stage | Deliverable | Decision |
|---|---|---|
| G1–G4 | Read-only engine, CLI, historical queries, live and exports, native beta | Preserve the [G4 baseline](G4.md) and open release checks |
| G4b | [GPUI evaluation and results](G4B.md), operator console, switchable themes, asynchronous data and a reproducible comparison | Keyboard and UI Automation follow-up implemented. Retain native pending broader accessibility and performance evidence |
| G4c | [Native engineering checks and signing handoff](G4C.md) | Unsigned evaluation only. Company review pending |
| GPUI follow-up | Cover archive, live, export and cancellation parity if GPUI remains viable. Run Narrator, high contrast, DPI, RDP, GPU fallback and clean VM tests | Require all existing gates plus user task evidence before switching |
| G4d | Improve public-facing README, synthetic screenshots, benchmark method and results, build and privacy guidance, dependency review and packaging | Prepare locally. Publication requires separate approval |
| G5–G6 | Study HyperTask's sampling and process identity approach alongside System Informer. Validate Resource Monitor on controlled workloads | Independent binary, privileges and releases. Reuse visual conventions, extract code only after actual duplication |
| G7 | Independent review, license notices, signing decision and rollback rehearsal | Authorize releases separately |

Before internal use, close the [company review actions](SECURITY-REVIEW.md#approval-actions) against a specific native build. Track preview and benchmark dependencies separately.

Use the same terminology, hierarchy, severity labels, keyboard conventions and configurable palettes across tools. Avoid a central shell, plugin layer or service. Track RustyFiles' GPUI fork as a maintenance cost. Only investigate a renderer fork after reproducing a blocker upstream. No competitor assets, code or performance claims are adopted.
