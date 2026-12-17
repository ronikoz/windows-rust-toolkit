# Windows Rust Toolkit

**Find a stopped service, check its firewall rules and trace recurring Windows errors.** Three portable, open-source apps by [Ron Kozach](https://github.com/ronikoz).

[Service walkthrough](#service-viewer) · [Firewall walkthrough](#firewall-viewer) · [Event walkthrough](#event-viewer) · [Build and test](docs/RELEASE.md) · [Contribute](CONTRIBUTING.md)

## Download for Windows x64

Each ZIP runs independently. Extract only the tool you need and launch it as a standard user. No installer, service, driver, database or cloud account is required.

> **Unsigned prereleases for evaluation.** If Windows or your organization blocks a download or launch, keep the protection enabled. Ask your IT team to review the build.

| Your first question | Download for Windows x64 | After extracting, open |
|---|---|---|
| Is the service running? What does it depend on? | [Service Viewer RC1 · ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.1/Service-Viewer-v0.1.0-rc.1-windows-x64-unsigned.zip) | `service-viewer.exe` |
| Which rules mention this app or port? | [Firewall Viewer RC2 · ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.2/Firewall-Viewer-v0.1.0-rc.2-windows-x64-unsigned.zip) | `firewall-viewer.exe` |
| When did the error occur, and did it repeat? | [Event Viewer RC5 · ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.5/Event-Viewer-v0.1.0-rc.5-windows-x64-unsigned.zip) | `event-viewer.exe` |

### Verify and open your download

1. Download the ZIP above. For the matching **SHA256SUMS.txt**, choose [Service Viewer RC1](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.1/SHA256SUMS.txt), [Firewall Viewer RC2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.2/SHA256SUMS.txt) or [Event Viewer RC5](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.5/SHA256SUMS.txt). The checksum files have the same name but different contents.
2. Open PowerShell in the download folder. Run the line for your ZIP and compare the full hash with the entry for that filename. Stop if they differ. A matching checksum verifies file integrity but cannot authenticate the publisher.
3. Right-click the ZIP and choose **Extract All**. Open the executable listed in the table. Event Viewer also includes `event-viewer-poc.exe` for command-line use.

```powershell
# Service Viewer
Get-FileHash .\Service-Viewer-v0.1.0-rc.1-windows-x64-unsigned.zip -Algorithm SHA256

# Firewall Viewer
Get-FileHash .\Firewall-Viewer-v0.1.0-rc.2-windows-x64-unsigned.zip -Algorithm SHA256

# Event Viewer
Get-FileHash .\Event-Viewer-v0.1.0-rc.5-windows-x64-unsigned.zip -Algorithm SHA256
```

## Service Viewer

**The sync job stopped. Is its service running?** Open Service Viewer, press **Ctrl+F** and type the service name from the incident. Try **EventLog** for a local example. Press **F5** for a fresh snapshot.

![Fictional Atlas Sync service stopped with Manual startup. Its dependency Atlas Queue is running.](docs/guide/services.png)

In this fictional example, Atlas Sync is **Stopped** and its dependency Atlas Queue is **Running**. Manual services may stop when idle. Check the incident time in **Event Viewer → System** and look for **Service Control Manager** events. Select **Ticket draft**, press **Ctrl+C** and add the verified times and record IDs before sharing.

Windows can hide entire services or individual fields. A dash under PID means no reliable process ID was available. Several services can share a PID. [CLI and field reference](docs/SERVICE-SNAPSHOT.md).

## Firewall Viewer

**Is there a rule for this service?**

A teammate reports that the Atlas sync service stopped working. It receives connections on TCP port 8443. Start on the PC running that service. **All screenshots below use fictional records.** Use your own service name and port when following along.

### 1. Find the active profile

Open Firewall Viewer. Look for **Active** in the three cards at the top. Here, **Private** is active. **On** means the firewall is enabled for that profile. **In** and **Out** show the defaults. A default alone cannot tell you what happened to the sync request.

![Three firewall profile cards above the rule list. Private is active and the default inbound action is Block.](docs/guide/profiles.png)

### 2. Narrow the list and check both rows

Choose **Inbound** because this PC receives the connection. Press **Ctrl+F**, enter `Atlas`, then type `8443` in **Explicit port**. Look at **Enabled**, **Profiles** and **Local port** together.

![Two inbound Atlas rules mention 8443. The Private allow rule is enabled and the Public block rule is disabled.](docs/guide/port.png)

The block rule is disabled and belongs to Public. The enabled allow rule mentions Private. Select it and scroll **Rule details** to check program, service and address restrictions. You have identified a candidate rule. You still need traffic evidence to explain the failure.

**No results?** Clear the port first. Try **L:8443** to match local ports only or **R:8443** for remote ports. A bare number matches explicit TCP or UDP ports and ranges on either end. It skips wildcards and named ports. Use **Clear** to reset the view, then **F5** to refresh. Some dynamic rules are absent from this Windows API.

### 3. Hand off the finding

Choose **Ticket draft**, press **Ctrl+C**, then paste into your ticket editor. Verify the host, describe the impact and add what you observed. Review the rule name before sharing. Nothing is submitted automatically.

![Selected Firewall Viewer draft with placeholders for the affected host, impact and observed behavior.](docs/guide/ticket.png)

## Event Viewer

**Did the same error happen twice?**

Open Event Viewer and choose **Recent errors** for the Application log. If the problem is a Windows service or driver, start with **System** instead. Select a row and read the message below the table.

![Application errors with Atlas Sync event 4201 selected. The message and original XML appear below.](docs/guide/errors.png)

Press **F8** or choose **Next similar**. In this example the selection moves from record **8042** to **8041**. They share a channel, provider and event ID, but have different times and record IDs. The ticket draft counts matching rows in this view, including your selection. Include both times in the ticket. The timestamps establish when the errors happened. Check the messages before drawing conclusions about their cause. Choose **Ticket draft** to copy the selected record’s details.

![Next similar selects record 8041. Ticket draft prepares the second occurrence for copying.](docs/guide/repeat.png)

- **Page complete** pauses after 500 matches. Choose **Next 500** for another page. The severity buttons and F8 navigate only the displayed rows.
- **Search complete** means Windows returned no more results for that query. **Partial** means collection stopped early. Try a narrower time range.
- **Go live** shows new events. Wait for **Future events only** before reproducing the issue. Use history for earlier activity. **Pause** freezes the display while collection continues.
- **Export loaded** saves the visible collection, including a paused snapshot. Use CSV for a spreadsheet or JSONL for exact strings. Live exports contain metadata only. Review messages and XML before sharing historical exports.

## What stays on your PC?

All three apps read local Windows data. They leave service settings, firewall policy and logs unchanged. They never upload records or submit tickets. Windows may restrict access to some logs or policy details. If a field is unavailable, check the account’s access before interpreting a missing result.

Exports and copied ticket drafts can contain sensitive information. Review them before sharing. For a bug report, use synthetic examples and include the app version, Windows build and steps to reproduce. [Report a security issue privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

## Technical reference

All three programs are native Rust executables for Windows x64. Event Viewer uses the Windows Event Log API. Firewall Viewer reads local policy through `INetFwPolicy2`. Service Viewer queries the local Service Control Manager. All three use bounded in-memory data and native Win32 controls. The tools share a Win32 theme and controls, with separate collectors and release packages.

| Need | Guide |
|---|---|
| Event filters, limits, XML and CLI examples | [Event Viewer reference](docs/EVENT-VIEWER.md) |
| Firewall scope, source build and validation | [Firewall Viewer reference](firewall/README.md) |
| Automated checks and packaging | [Build and release](docs/RELEASE.md) |
| Test results and remaining gaps | [Implementation status](docs/IMPLEMENTATION-STATUS.md) · [Roadmap](docs/ROADMAP.md) |
| Report a bug or security issue | [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) |

Original project code is available under your choice of the [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) license. Dependencies retain their respective licenses.
