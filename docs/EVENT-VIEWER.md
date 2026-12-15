# Event Viewer reference

Select a Windows log in the sidebar to read the last 24 hours. **All channels** opens the channel picker. **Quick start** clears the current results and filters. Choose **Recent errors**, **Recent warnings** or **Last hour** to run a fresh query on the selected source.

Press **Ctrl+F** to search and **Enter** in the search box to run the query. Use **Filters** for event ID, numeric level, provider and exact UTC bounds. Select a row to inspect its message and XML. **Hide XML** affects only the display. **System colors** switches to the Windows palette for this session.

## What you can do

- Filter by channel, provider, event ID, numeric level, UTC range or literal text.
- Inspect the original XML when Windows cannot format a provider message.
- Follow new local events, pause the display and see when rows are dropped.
- Save selected or scoped results as CSV or JSON Lines.

**Read-only applies to Windows administration.** Explicit exports write files. Treat those files, terminal output and screenshots as sensitive.

## Build on Windows

Install [Rust via rustup](https://rustup.rs/) and Visual Studio Build Tools with Desktop development with C++ and a Windows SDK. The repository pins the Rust toolchain in [rust-toolchain.toml](../rust-toolchain.toml). The first build needs network access to download dependencies.

From the repository root in PowerShell, run

```powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static -C link-arg=/Brepro'
cargo build --release --locked
.\target\release\event-viewer.exe
```

The GUI runs independently of the CLI. Select **Application** to start a query. The initial time window starts 24 hours before launch. Select a row for its message and XML. **Next 500** continues the query. Finish or cancel before sorting.

For a live session, choose a channel, clear filters and select **Go live**. Live sessions show future events only. For an archive, choose **Open EVTX**, review the filters and run the query.

## Find recurring problems

Click **Critical**, **Errors** or **Warnings** above the table to jump through that severity in the current sort order. Choose **Next similar** or press **F8** to cycle through other records with the same channel, provider and event ID. A repeat alone does not establish a shared cause.

Counts cover the displayed rows, including a frozen view during pause. Jumping between rows preserves the query and the scope of **Export loaded**. Load another page to include more history.

[View the investigation controls](event-navigation.png) · [Test on another PC](TEST-ON-WINDOWS.txt)

## Live events, export and ticket drafts

**Search complete** means Windows returned no more records for the history query. **Page complete** pauses every 500 matches. Choose Next to continue. **Partial** means the viewer stopped early. Narrow the UTC interval if you reach 50,000 candidates, 30 seconds of active scanning or the 64 MiB history budget. A missing formatted message does not mean its event is missing. Text searches can miss matches available only in an unavailable message.

**Go live** starts a new view. Wait for **Future events only** before reproducing an issue. Use history to cover earlier activity, including the time spent connecting. Pause freezes the display while collection continues. The live buffer keeps up to 10,000 summaries or an estimated 32 MiB. Aged-out rows leave this buffer only. A record ID jump stops the stream. Check the affected interval in history before restarting.

**Export loaded** snapshots the displayed collection at click time, including while paging, live or paused. In a paused session it saves the frozen rows. Choose CSV for a spreadsheet or JSONL for exact values. Live exports contain metadata only. For messages or XML, query history. After a query finishes, **Export selected** saves one row. Use a trusted unsynced location and a new filename.

Select an event and choose **Ticket draft**, then press Ctrl+C to copy the selected text. Paste it into your ticket system, verify the host and fill in impact, findings and next steps. Review the log and provider names before sharing. The draft excludes messages and XML. No submission or network integration is included.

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

The CLI writes event rows to stdout and progress to stderr. For historical queries, exit 0 means the requested page or query completed, 2 means partial stdout after cancellation, a deadline or a scan limit, and 1 means failure including a discarded export. A page limit can leave more events available. Request raw XML explicitly with `--xml`. Missing messages return `message_error` without adding XML. New arrivals can change the newest ten events between reads.

## Privacy and limits

Event messages and XML can contain user names, paths and secrets. Use trusted local files, choose an unsynced export folder and review results before sharing. Exports refuse to replace existing files. CSV applies formula protection. Use JSONL for exact strings.

The collector uses bounded memory and cooperative cancellation. Live delivery can have gaps. This beta has been tested on one Windows desktop. Clean-VM, accessibility and long-duration testing remain open. See the [validation report](G4.md) before relying on it operationally.
