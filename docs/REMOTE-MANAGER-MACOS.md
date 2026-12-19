# Remote Manager for macOS

**M1 in progress.** The [Mac offline developer kit](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-Mac-Offline-M1.zip) shares profile parsing, search, folder and tab state, the RDP decoder and Rust protocol workers with the Windows alpha. No Mac app has been released.

| Evidence | Scope |
|---|---|
| Passed | Apple Silicon `cargo check` for the offline catalogue, search, tab model and RDP file decoder. This checks Rust code without linking an Apple executable. |
| Passed on Windows | 19 tests under the Mac manifest with the protocol workers enabled. These include SSH loopback and RDP rejection tests. |
| Blocked here | The Apple-target engine build reached `aws-lc-sys` and stopped at the native C compiler requirement. |
| Pending on Mac | Establish the actual machine architecture, compile and link natively, run both engine test suites, and validate user interaction. |

Mac results cannot close Windows-specific input, DPI or virtual CPU issues.

## First deliverable

Build a native Mac window that opens two embedded SSH tabs against independent loopback echo servers. Split them, click a pane, type a distinct marker into each, then disconnect one. Prove from the receiving servers that only the intended target received each marker. The fixture must never execute a shell command. Start with the available Mac's architecture.

## Architecture decision to validate

Prefer Rust for the engines and application state, with AppKit controls through Rust bindings for the first UI spike. Compare a small SwiftUI/AppKit shell over a narrow Rust boundary only if the bindings materially impede text input, accessibility or lifecycle handling. A cross-platform custom renderer could share more UI, but would require us to implement and validate native focus, accessibility and text services ourselves. Do not replace the Windows UI during this work.

| Boundary | Reuse candidate | Mac-specific work |
|---|---|---|
| Profiles | Version 1 catalogue validation, tree and tab model | Private Application Support directory, atomic saves, conflict checks, favorites and native file picker |
| Import | Bounded UTF-8 and UTF-16LE parser | Separate Windows path checks from parsing. Validate local file handles and reject unsafe links. Review before saving. |
| Session state | Request, cancellation, bounded queues, output and worker lifecycle | Replace Win32 timers and handles with main-thread dispatch. Keep UI objects out of workers. |
| SSH | russh, pinned host keys and vt100 | Replace Windows-only test RNG, validate keyboard, composition, resize and screen reader output |
| RDP | IronRDP negotiation, frame decode and input model | Verify native certificate trust, Retina coordinates, modifier mapping, scroll, pointer capture and release on app switch |
| Secrets | One-use credentials and no profile secrets | Native secure entry. No persistent passwords in the alpha. Keychain only after a separate opt-in design. |

Avoid a new shared toolkit framework. Extract only the modules that both Remote Manager clients actually compile and test. Keep platform dependencies in platform-specific manifests. An earlier local connector experiment checked a DNS dependency for an Apple target. That evidence does not establish an Apple build of the complete connector. Audit the generated dependency patches and the outstanding descriptor-lifetime warning before adopting them.

## Task board

| Task | Depends on | Acceptance |
|---|---|---|
| M0 · Identify Mac | Access | Record the read-only checks below. Select the host architecture and a proposed minimum OS. |
| M1 · Compile engines | M0 | Build and link both clients on macOS. Run catalogue, import, host-key and cancellation tests. No Win32-only dependency in the Mac target. Re-run Windows regressions. |
| M2 · Native shell | M1 | Searchable sidebar, favorites, tabs, split view, secure sign-in and an explicit active target. Verify keyboard-only navigation and VoiceOver labels. |
| M3 · SSH milestone | M2 | Pass the two-server test above, early prompt, wrong pin before authentication, disconnect, reconnect and sleep/wake checks. Test a separate approved shell account. |
| M4 · Desktop | M2 and approved Windows target | Verify trusted NLA login, invalid-name rejection, live frame changes, Retina hit testing and no redirected devices. |
| M5 · Mixed panes | M3 and M4 | Keep SSH and RDP live together. Test held modifiers during pane changes, Command-Tab, interrupted capture, network loss and closing either tab. Require zero cross-target input. |
| M6 · Candidate | M5 | Measure startup, idle CPU, memory, frame latency and cleanup. Test the app bundle on a clean account. Decide signing and distribution separately. |

### Read-only Mac preflight

Run in Terminal on the Mac. These checks identify OS, hardware architecture and existing tools. Missing tools remain setup tasks. Do not install anything or change the selected developer directory during inventory.

```sh
sw_vers -productVersion
uname -m
sysctl -n hw.optional.arm64 2>/dev/null
xcode-select -p
command -v cargo && cargo --version
command -v rustc && rustc -Vv
command -v rustup && rustup target list --installed
```

Inspect architecture mismatches before choosing the target. Record only versions and architecture, no hardware identifiers or account names.

## Operating rules

Keep target name, protocol, production status and keyboard ownership visible in each pane. A click that changes focus must not also click a remote control. Release held input before changing targets. Reserve a local escape shortcut that works during capture. Verify the UI on a laptop display and an external monitor. Add GPU acceleration only if profiling identifies rendering as the bottleneck.

Defer sync, VPN activation, credential persistence and file transfer. If VPN selection is added, start with read-only route checks as described in the [VPN plan](../README.md#macos-and-vpn-plans).
