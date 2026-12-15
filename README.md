# Windows Rust Toolkit

**Read-only Windows tools for IT staff.** Made by [Ron Kozach](https://github.com/ronikoz).

Start with the question in the ticket. If someone says “the firewall blocked our app,” find the rule they mean. If they say “the app keeps failing,” find two occurrences and compare them. Both tools run locally as a standard user. Neither changes firewall policy, clears logs or sends a ticket.

| Your first question | Download for Windows x64 | After extracting, open |
|---|---|---|
| Which rules mention this app or port? | [Firewall Viewer RC1 · ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.1/Firewall-Viewer-v0.1.0-rc.1-windows-x64-unsigned.zip) | `firewall-viewer.exe` |
| When did the error occur, and did it repeat? | [Event Viewer RC4 · ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.4/Event-Viewer-v0.1.0-rc.4-windows-x64-unsigned.zip) | `event-viewer.exe` |

## Start safely

1. Download the ZIP for the tool you need. Under **Assets** on the [Firewall release](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/firewall-v0.1.0-rc.1) or [Event release](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/v0.1.0-rc.4), download **SHA256SUMS.txt** for that same version. Skip the auto-generated source archives.
2. In the download folder, open PowerShell. For Firewall Viewer, run the command below. For Event Viewer, substitute the Event ZIP filename. Compare the full hash with the line for that ZIP. Stop if they differ.
3. Right-click the ZIP, select **Extract All**, and open the executable listed above. No installation, Rust toolchain or administrator prompt is needed. The Event ZIP also includes a separate command-line reader.

```powershell
Get-FileHash .\Firewall-Viewer-v0.1.0-rc.1-windows-x64-unsigned.zip -Algorithm SHA256
```

> **These builds are unsigned prereleases for evaluation.** A checksum helps detect a damaged or changed download. It does not authenticate a publisher. If your organization or Windows blocks the program, keep those protections enabled and ask your IT team.

## Walkthrough 1 · Is there a rule for this service?

A teammate reports that the Atlas sync service stopped working. It receives connections on TCP port 8443. Start on the PC running that service. **All screenshots below use fictional records.** Use your own service name and port when following along.

### 1. Find the active profile

Open Firewall Viewer. Look for **Active** in the three cards at the top. Here, **Private** is active. **On** means the firewall is enabled for that profile. **In** and **Out** show the defaults. A default alone cannot tell you what happened to the sync request.

![Three firewall profile cards above the rule list. Private is active and the default inbound action is Block.](docs/guide/profiles.png)

### 2. Narrow the list and check both rows

Choose **Inbound** because this PC receives the connection. Press **Ctrl+F**, enter `Atlas`, then type `8443` in **Explicit port**. Look at **Enabled**, **Profiles** and **Local port** together.

![Two inbound Atlas rules mention 8443. The Private allow rule is enabled and the Public block rule is disabled.](docs/guide/port.png)

The block rule is disabled and belongs to Public. The enabled allow rule mentions Private. Select it and scroll **Rule details** to check program, service and address restrictions. You have identified a candidate rule. You still need traffic evidence to explain the failure.

**No results?** Clear the port first. The filter matches numbers and ranges on either end of TCP or UDP rules. It skips wildcards and named ports. Use **Clear** to reset the view, then **F5** to refresh. Some dynamic rules are absent from this Windows API.

### 3. Hand off the finding

Choose **Ticket draft**, press **Ctrl+C**, then paste into your ticket editor. Verify the host, describe the impact and add what you observed. Review the rule name before sharing. Nothing is submitted automatically.

![Selected Firewall Viewer draft with placeholders for the affected host, impact and observed behavior.](docs/guide/ticket.png)

## Walkthrough 2 · Did the same error happen twice?

Open Event Viewer and choose **Recent errors** for the Application log. If the problem is a Windows service or driver, start with **System** instead. Select a row and read the message below the table.

![Application errors with Atlas Sync event 4201 selected. The message and original XML appear below.](docs/guide/errors.png)

Press **F8** or choose **Next similar**. In this example the selection moves from record **8042** to **8041**. They share a channel, provider and event ID, but have different times and record IDs. Include both times in the ticket. A repeat gives you a timeline, not a diagnosis.

![Next similar selects record 8041. Ticket draft prepares the second occurrence for copying.](docs/guide/repeat.png)

- **Page complete** pauses after 500 matches. Choose **Next 500** for another page. The severity buttons and F8 navigate only the displayed rows.
- **Search complete** means Windows returned no more results for that query. **Partial** means collection stopped early. Try a narrower time range.
- **Go live** shows new events. Wait for **Future events only** before reproducing the issue. Use history for earlier activity. **Pause** freezes the display while collection continues.
- **Export loaded** saves the visible collection, including a paused snapshot. Use CSV for a spreadsheet or JSONL for exact strings. Live exports contain metadata only. Review messages and XML before sharing historical exports.

## Technical reference

Both programs are native Rust executables for Windows x64. Event Viewer uses the Windows Event Log API. Firewall Viewer reads local policy through `INetFwPolicy2`. Both use bounded in-memory data and native Win32 controls. There is no installed agent, driver, database or cloud account. Exports are files you choose to write.

| Need | Guide |
|---|---|
| Event filters, limits, XML and CLI examples | [Event Viewer reference](docs/EVENT-VIEWER.md) |
| Firewall scope, source build and validation | [Firewall Viewer reference](firewall/README.md) |
| Automated checks and packaging | [Build and release](docs/RELEASE.md) |
| Test results and remaining gaps | [Implementation status](docs/IMPLEMENTATION-STATUS.md) · [Roadmap](docs/ROADMAP.md) |
| Report a bug or security issue | [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) |

Original project code is available under your choice of the [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) license. Dependencies retain their respective licenses.
