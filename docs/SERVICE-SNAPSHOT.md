# Service Viewer | Windows x64 evaluation

A service error in Event Viewer tells you what Windows recorded at the time. Check the service now by entering part of its name. A running service today does not disprove an earlier outage.

~~~powershell
cargo build --locked --release --manifest-path services/Cargo.toml
.\services\target\release\service-snapshot.exe EventLog | ConvertFrom-Json | Format-Table name,display,state,pid
.\scripts\test-services.ps1
~~~

Omit the search term for all visible Win32 services. Use the default Cargo output directory above or pass -Exe to the test script. stdout is JSON Lines. Counts go to stderr. A null PID means unavailable. Multiple services may share a PID. Treat service names as internal data.

The [Windows service enumeration API](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-enumservicesstatusexw) can omit services the caller cannot query. The collector requests local enumeration only, excludes drivers and stops with an error after 16 pages of 256 KiB. It does not control services, capture executable arguments or monitor changes.

## Local Windows x64 validation, December 16, 2026

- Release builds, formatting and Clippy passed for all three applications. 31 regular tests passed plus the separately selected Israel time-zone test. The new lockfile passed cargo audit with warnings denied. Security scripts now include this crate. Hosted CI has not run for these edits.
- The first comparison with Win32_Service returned 346 entries per side and two unmatched rows. The differing fields were not captured. Four subsequent comparisons matched 346 names, states and PIDs each. Separate reads may race, but the initial cause is unknown. Mixed-case EventLog and empty-result checks passed. The test fails on any difference.
- Next capture mismatched fields locally, compare against before and after samples and repeat under a confirmed standard account on another PC. This baseline predates the GUI.
- Viewer regression tests cover event grouping across channels, unavailable metadata, endpoint-specific ranges and invalid input. Interactive UI and full live/export suites were not repeated for this change.

## December 17 · Service Viewer RC1

Launch service-viewer.exe for the GUI or use service-snapshot.exe for JSON Lines. Press Ctrl+F to search by state, name, PID or startup type. F5 refreshes the list. Ticket draft selects text for copying. State and startup settings are separate observations. Auto includes delayed automatic starts. Dependencies are direct service names or groups, never a recursive health assessment.

Each visible service gets a read-only configuration query on the worker. Permission failures yield null fields. QueryServiceConfigW supplies startup and dependencies. The app discards paths and account names. Windows can change between enumeration and configuration reads.

A non-elevated Windows run matched all 346 names, states and PIDs and 342 comparable startup modes. Three startup modes were unknown in CIM and one lacked readable configuration. EventLog dependencies matched Get-Service. An earlier comparison returned four unmatched rows. The cause is unconfirmed. The test requires a complete match against one reference snapshot and captures a second reference on mismatch. It skips unknown startup modes and reports coverage separately.

Run scripts/test-service-ui.ps1 after the release build above. Run scripts/test-services.ps1 for the CLI comparison. Pass -Exe to either for custom build locations. Test a second PC, group dependencies and restricted accounts before wider rollout.
