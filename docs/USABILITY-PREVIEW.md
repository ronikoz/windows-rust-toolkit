# Windows interface preview 3

Extract the folder and run remote-workspace.exe for Remote Manager. The other five executables open individual viewers. Keep them together for cross-tool shortcuts. This unsigned preview uses the same local catalogue as Alpha 16. Back up the catalogue first or run `remote-workspace.exe --demo` for temporary examples.

## Try the changes

- **Remote Manager** — Choose a desktop, terminal or .rdp import on the welcome screen. Use + Folder or + Subfolder to group connections. Ctrl+K finds a profile and reveals the library. Ctrl+B hides or restores it. Use F6 to swap split panes. If the session captures input, release it with Ctrl+Alt+Home before using local shortcuts.
- **Event Viewer** — Start from Quick Start. Run a query before inspecting results. Use Ctrl+B for logs and Ctrl+L for advanced filters.
- **Firewall Viewer** — Use the profile cards to see which firewall profiles are active. Use Ctrl+B for rule views and Ctrl+P to filter by port. A matching rule cannot establish reachability.
- **Network, Service and Resource** — Filter the table, select a row and use PID only when available. Clear restores the full list. Ctrl+B hides or restores the navigation rail. F5 refreshes a snapshot.

## Credentials and rollback

Enter the username and, for SSH, the independently verified fingerprint. Save password stores the password immediately in Windows Credential Manager after confirmation. Leave the password blank next time or type a one-time override. Other software running under your account may access these generic credentials. Entries are shared across matching protocol, host, port, account, production setting and SSH fingerprint. Choose Forget before changing these fields or deleting the last matching profile. To roll back, close the preview and reopen the previous executable. No profile migration is required.

## What changed

Remote Manager now shows the destination, environment, verification method and active pane on disconnected dashboard cards. The illustration describes the intended connection. Check the status before sending input. Windows continues to own scrolling, focus and keyboard interaction. The theme draws dark scrollbars and table headers, and adds hover feedback. Transitions respect the Windows animation setting. Viewers bound font scaling to the available control height.

## Checks and limits

All six release builds passed formatting and Clippy with warnings denied. 134 regular Rust tests passed, plus 25 explicit Remote Manager checks including graphics, credentials and the benchmark, and the Event Viewer time-zone test. The SSH echo fixture ran through the embedded GUI test. Startup and navigation were exercised on the release executables. The first Event Viewer smoke run timed out waiting for results. Waiting for an enabled Quick Start action before clicking and handling the empty-results action passed. Multi-monitor DPI transitions, screen readers, macOS and live RDP saved-password authentication were not verified in this preview.

## Sidebar measurements

On the same Windows desktop we ran Preview 2, Preview 3, Preview 3, Preview 2 with two offline demo panes. Each run measured 60 library toggles after four warmups and included forced redraw and DwmFlush.

| Build | Median ms | 95th percentile ms |
|---|---:|---:|
| Preview 2 first | 79.02 | 106.75 |
| Preview 3 first | 53.16 | 66.50 |
| Preview 3 second | 53.33 | 67.10 |
| Preview 2 second | 53.64 | 94.58 |

The lower tail latency is encouraging. The baseline varied enough that more runs are needed before estimating a general gain. This measures local UI response, not remote desktop FPS.

Five viewer fixture builds used an isolated desktop, 20 toggles after four warmups and forced redraw without a compositor flush. Each toggle checked that the table moved or returned to its original position.

| Viewer | Median ms | 95th percentile ms |
|---|---:|---:|
| Event | 23.8 | 38.5 |
| Firewall | 29.3 | 41.2 |
| Network | 19.8 | 33.2 |
| Service | 21.5 | 35.9 |
| Resource | 45.5 | 64.7 |

## Direct2D prototype

A test-only renderer drew a common synthetic table and dashboard with labels from each tool. Measurements include drawing and DC readback at 1120 × 720, with cached text, alternating renderer order, eight warmups and 60 measurements per target per tool. Layout, live data and presentation were excluded. The first and last RGB images matched for each pair.

| Labels | Software median / p95 ms | Hardware median / p95 ms |
|---|---:|---:|
| Event | 0.587 / 0.913 | 1.317 / 1.854 |
| Firewall | 0.592 / 0.876 | 1.288 / 1.584 |
| Service | 0.637 / 1.034 | 1.359 / 1.697 |
| Network | 0.819 / 1.378 | 1.492 / 1.949 |
| Resource | 0.583 / 0.868 | 1.246 / 1.559 |
| Remote Manager | 0.659 / 1.032 | 1.385 / 1.812 |

Hardware took longer on every scene. Keep the current UI renderer and existing live RDP acceleration. A future benchmark should keep surfaces resident on the GPU and measure presentation directly.

From a prepared development checkout on Windows run the following command.

~~~powershell
cargo test --manifest-path remote/embedded/Cargo.toml --release --locked ui_bench::six_tool_redraw -- --ignored --exact --nocapture --test-threads=1
~~~

Screenshot examples use temporary Remote Manager profiles and fixture builds of the other five tools. The ZIP contains only normal executables.
