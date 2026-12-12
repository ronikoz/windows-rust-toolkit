# Windows Rust Toolkit

Read-only Windows administration tools written in Rust. The first tool, **Event Viewer**, helps you investigate local Windows logs and saved EVTX files from a native desktop app or a command line.

**Status** · Local beta for Windows 11 x64. The GUI and CLI build from the same source tree. Resource Monitor is planned. No binaries are bundled in this repository.

## What you can do

- Filter by channel, provider, event ID, numeric level, UTC range or literal text.
- Inspect the original XML when Windows cannot format a provider message.
- Follow new local events, pause the display and see when rows are dropped.
- Save selected or scoped results as CSV or JSON Lines.

The tools use the Windows Event Log API with your existing permissions. They run without a new service, driver, database, account or cloud connection. A protected channel can return access denied. Neither tool clears or configures logs.

## Build on Windows

Install [Rust via rustup](https://rustup.rs/) and Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. The repository pins the Rust toolchain in [rust-toolchain.toml](rust-toolchain.toml). The first build needs network access to download dependencies.

From the repository root in PowerShell, run

```powershell
cargo build --release --locked
.\target\release\event-viewer.exe
```

The GUI runs independently of the CLI. Select **Application**, then **Run query**. The initial time window starts 24 hours before launch. Select a row for its message and XML. **Next 500** continues the query. Finish or cancel before sorting or exporting the loaded rows.

For a live session, choose a channel, clear filters and select **Live tail**. Live sessions show future events only. For an archive, choose **Open EVTX**, review the filters and run the query.

## Try the CLI

```powershell
$ev = '.\target\release\event-viewer-poc.exe'

# Check access and read recent errors with messages
& $ev --status System
& $ev System 20 --level 2 --minutes 1440 --message

# Follow Application for up to 60 seconds
# Type p, r or q and press Enter to pause, resume or quit
& $ev --live Application 60 --controls

# Compare with the built-in Windows reader
& $ev Application 10
Get-WinEvent -LogName Application -MaxEvents 10 |
    Select-Object RecordId, Id, ProviderName, TimeCreated

# Save up to 25 metadata rows to a new local file
& $ev Application 25 --export (Join-Path $env:TEMP 'events.jsonl') --confirm-export
```

The CLI writes event rows to stdout and progress and completion status to stderr. Check both the exit code and the final status. A page limit, deadline or cancelled scan can leave results incomplete. New arrivals can change the newest ten events between reads.

## Privacy and limits

Event messages and XML can contain user names, paths and secrets. Use trusted local files, choose an unsynced export folder and review results before sharing. Exports refuse to replace existing files. CSV applies formula protection. Use JSONL for exact strings.

The collector uses bounded memory and cooperative cancellation. Live delivery can have gaps. This beta has been tested on one Windows desktop. Clean-VM, accessibility and long-duration testing remain open. See the [validation report](docs/G4.md) before relying on it operationally.

## Development

```powershell
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[Collector checks](docs/IMPLEMENTATION-STATUS.md) · [Live and export guide](docs/G3.md) · [GUI architecture, integration tests and limitations](docs/G4.md)

Integration tests use PowerShell 7.5+ and local Windows logs. Some require specific channels, permissions or fixtures. GUI automation needs an idle desktop and test-only Python dependencies. Read the test assumptions before running them.

For bug reports, include the Windows build, reproduction steps, expected result and sanitized error. Keep raw event logs, customer details and credentials private.

## License

Original project code is available under your choice of the [MIT License](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE). Dependencies retain their respective licenses.
