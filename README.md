# Windows Rust Toolkit

**[Download Remote Manager for Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip)** · [SHA-256 checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/SHA256SUMS.txt) · [Release notes](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-v0.1.0-alpha.2)

Unsigned Alpha 2 for authorized lab use. Extract the ZIP and launch `remote-workspace.exe` as a standard user. Remote Manager is separate from the read-only RC2 bundle.

**Investigate a Windows problem without changing the machine.** Four portable Rust viewers by [Ron Kozach](https://github.com/ronikoz) help IT teams trace a symptom from a port to its process, service, firewall rules and event history. Start as a standard user. Each viewer runs independently.

[Download for Windows](#download-for-windows-x64) · [Walkthrough](#follow-a-finding-across-viewers) · [Network](#network-viewer) · [Services](#service-viewer) · [Firewall](#firewall-viewer) · [Events](#event-viewer) · **[Contribute](#contribute)**

| Availability | What you can use |
|---|---|
| [Windows x64 prereleases](#download-for-windows-x64) | Toolkit RC2 bundles Network, Service, Firewall and Event Viewer. Individual downloads are below. |
| [Viewer previews](#viewer-previews) | Resource Viewer and the new Overview and Advanced layouts are in local testing. |
| [Remote Manager](#remote-manager) | [Download Remote Manager for Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip) for embedded SSH and RDP. Interactive lab alpha. |
| [macOS](#macos-and-vpn-plans) | [Get the Apple Silicon SSH preview](docs/REMOTE-MANAGER-MACOS.md). Two native AppKit panes. |

## Download for Windows x64

**[Download all four viewers together](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.2/Windows-Rust-Toolkit-v0.1.0-rc.2-windows-x64-unsigned.zip)** · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.2/SHA256SUMS.txt)

For interactive sessions, **[Download Remote Manager for Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip)** and follow the [setup guide](#remote-manager).

Choose the bundle to follow a finding between tools. For one task, pick a standalone download below.

| What do you need to find out? | Portable ZIP | Checksum | Open after extraction |
|---|---|---|---|
| Which process is listening on this port? | [Network Viewer RC3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/network-v0.1.0-rc.3/Network-Viewer-v0.1.0-rc.3-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/network-v0.1.0-rc.3/SHA256SUMS.txt) | <code>network-viewer.exe</code> |
| Is the service running? What does it depend on? | [Service Viewer RC3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.3/Service-Viewer-v0.1.0-rc.3-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.3/SHA256SUMS.txt) | <code>service-viewer.exe</code> |
| Which rules mention this application or port? | [Firewall Viewer RC4](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.4/Firewall-Viewer-v0.1.0-rc.4-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.4/SHA256SUMS.txt) | <code>firewall-viewer.exe</code> |
| When did this error occur? Did it repeat? | [Event Viewer RC7](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.7/Event-Viewer-v0.1.0-rc.7-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.7/SHA256SUMS.txt) | <code>event-viewer.exe</code> |

> **Unsigned prereleases for evaluation.** If Windows or your organization blocks a download or launch, leave protection enabled and request an IT review. No installer, driver, service, database or cloud account is required.

### Verify and open a download

1. Download the ZIP and SHA-256 file from the **same release**. Each release has its own SHA256SUMS.txt. Keep the pair in a separate folder.
2. In that folder, open PowerShell and run the command below. Compare the complete hash with the matching filename in SHA256SUMS.txt. Stop if they differ. A checksum verifies integrity but cannot authenticate the publisher.
3. Right-click the ZIP, choose **Extract All** into a new folder only trusted users can modify, then open the executable listed above. Files named **snapshot** or **poc** are optional command-line tools.

~~~powershell
Get-FileHash .\*-windows-x64-unsigned.zip -Algorithm SHA256
~~~

The walkthroughs below use fictional data. Each shows a separate point in an investigation.

---

## Follow a finding across viewers

1. Select a row. The details pane shows the evidence behind it. Drag the divider to make more room. Status text stays visible alongside color cues.
2. Press **Ctrl+K** or use the left rail. Type part of an action, use the arrow keys and press **Enter**. **Esc** closes the menu. Search for **inspector** to adjust or reset its size without a mouse.

![Network Viewer command menu with actions and shortcuts](docs/guide/palette.png)

3. Try **Network Viewer → Firewall Viewer** on a listener. For local port 8443, check that the prompt shows the expected executable in your extracted folder and `L:8443`. Approve only if you trust both. The new window checks local policy. Review profiles and direction before drawing conclusions.

![Network listeners with extra space for selected endpoint details](docs/guide/inspector.png)

**A match is a lead.** Service and Network can search by PID. In Event Viewer, choose the channel and time range, then run the prefilled query. `PID:4132` matches the process that wrote an event. It may differ from the affected application. Windows reuses PIDs, so compare names and timestamps too.

The tools pass a search term on the command line, visible to local process inspection. With no useful hint the destination can open unfiltered. For missing companions, extract the complete toolkit in a fresh folder. [Read how handoffs work](docs/WORKSPACE.md).

## Network Viewer

**Read the timing before comparing results.** Each refresh reads TCP and UDP for IPv4 and IPv6 in succession. The details and ticket draft show the total time for those four reads in microseconds. A port can close and reopen under the same process ID. Press **F5** to recheck and compare creation times in Windows before reporting a missing endpoint. [How we test snapshots](docs/ENDPOINTS.md)

**A user cannot reach Atlas Sync on TCP port 8443. Is anything listening?**

1. Open Network Viewer **on the PC running the service**. Press **Ctrl+F** and enter **TCP Listen L:8443**. Use the port from your ticket.
2. Read **Local endpoint**, **PID** and **Process** together. In this example AtlasSync.exe owns PID 4132. The first row shows a listener on all local IPv4 addresses. The second shows a separate established connection. The picture shows the full list before filtering.

![Fictional Atlas Sync TCP listener and established connection on 8443, plus Atlas Queue IPv6 and UDP endpoints.](docs/guide/network.png)

3. Press **F5** to take a new snapshot. If the listener is missing, clear the search and check the [service](#service-viewer). If present, inspect [inbound firewall rules](#firewall-viewer). A listener alone cannot prove a remote PC can connect.
4. Select **Ticket draft**, press **Ctrl+C** and review addresses, process names and timestamps before sharing.

| Search | Meaning |
|---|---|
| <code>L:8443</code> | Exact local port |
| <code>TCP R:443</code> | TCP connections with remote port 443 |
| <code>PID:4132</code> | Rows attributed to that numeric process ID in this snapshot |
| <code>UDP IPv6</code> | IPv6 UDP bindings. Windows does not supply a peer for these rows |

A dash means no peer is shown. **Unavailable** means the app could not establish a process name. PIDs can be reused. [Read the technical limits and CLI examples](docs/NETWORK-VIEWER.md).

---

## Service Viewer

**The sync job stopped. Is its service running?** Open Service Viewer, press **Ctrl+F** and type the service name from the incident. Try **EventLog** for a local example. Press **F5** for a fresh snapshot.

![Fictional Atlas Sync service stopped with automatic startup. Its dependency Atlas Queue is running.](docs/guide/services.png)

In this fictional example, Atlas Sync is **Stopped** and its dependency Atlas Queue is **Running**. Automatic startup alone does not tell you why it stopped. Check the incident time in **Event Viewer → System** and look for **Service Control Manager** events. Select **Ticket draft**, press **Ctrl+C** and add the verified times and record IDs before sharing.

Windows can hide entire services or individual fields. A dash under PID means no reliable process ID was available. Several services can share a PID. [CLI and field reference](docs/SERVICE-SNAPSHOT.md).

---

## Firewall Viewer

**Is there a rule for this service?**

A teammate reports that the Atlas sync service stopped working. It receives connections on TCP port 8443. Start on the PC running that service. **All screenshots below use fictional records.** Use your own service name and port when following along.

### 1. Find the active profile

Open Firewall Viewer. Look for **Active** in the three cards at the top. Here, **Private** is active. **On** means the firewall is enabled for that profile. **In** and **Out** show the defaults. A default alone cannot tell you what happened to the sync request.

![Three firewall profile cards above the rule list. Private is active and the default inbound action is Block.](docs/guide/profiles.png)

### 2. Narrow the list and check both rows

Choose **Inbound** because this PC receives the connection. Press **Ctrl+F**, type `L:8443` in **Explicit port**. Look at **Enabled**, **Profiles** and **Local port** together.

![Two inbound Atlas rules mention 8443. The Private allow rule is enabled and the Public block rule is disabled.](docs/guide/port.png)

The block rule is disabled and belongs to Public. The enabled allow rule mentions Private. Select it and scroll **Rule details** to check program, service and address restrictions. You have identified a candidate rule. You still need traffic evidence to explain the failure.

**No results?** Clear the port first. Try **L:8443** to match local ports only or **R:8443** for remote ports. A bare number matches explicit TCP or UDP ports and ranges on either end. It skips wildcards and named ports. Use **Clear** to reset the view, then **F5** to refresh. Some dynamic rules are absent from this Windows API.

### 3. Hand off the finding

Choose **Ticket draft**, press **Ctrl+C**, then paste into your ticket editor. Verify the host, describe the impact and add what you observed. Review the rule name before sharing. Nothing is submitted automatically.

![Selected Firewall Viewer draft with placeholders for the affected host, impact and observed behavior.](docs/guide/ticket.png)

---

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

---

## Viewer previews

The development branch uses a shared navy and slate palette, stronger active-view markers, clearer headings and quieter table backgrounds. The published Windows downloads and their screenshots still show the earlier design.

**Development screenshots.** Resource Viewer and the new layouts remain local previews outside the RC2 bundle.

In **Resource Viewer**, select a process and press **F5** a few times. Read the CPU and memory trend from left to right. Each point represents a refresh. Check the PID and creation time before comparing samples because Windows can reuse a PID. Process I/O can include network traffic, so use the machine-wide disk counters for a separate check.

![Resource Viewer showing a selected process and its sample history](docs/guide/views/resource-overview.png)

**Overview** answers the immediate question. **Advanced** exposes identifiers, timestamps and underlying measurements. **Ctrl+M** switches views without changing permissions or redacting the data. [Compare both views across all five viewers](docs/VIEW-MODES.md).

## Remote Manager

**[Download Remote Manager for Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip)** · [SHA-256 checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/SHA256SUMS.txt) · [Release notes](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-v0.1.0-alpha.2)

Unsigned Alpha 2 for authorized lab use. Extract the ZIP and launch `remote-workspace.exe` as a standard user. Remote Manager is separate from the read-only RC2 bundle.

Before opening the executable, compare the ZIP hash with the Windows entry in the checksum file. From PowerShell in the download folder, run

```powershell
Get-FileHash .\Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip -Algorithm SHA256
```

[Source, build and test instructions](remote/README.md)

The Windows alpha brings RDP desktops and SSH terminals into one tabbed workspace. It uses IronRDP and russh directly. **Remote sessions are interactive.** Commands and clicks can change the remote machine. Use an authorized test system.

![Two authenticated loopback SSH sessions in split view. Only the left server received the test character Z.](docs/guide/remote-ssh.png)

### From a profile to a session

1. **Create or import.** Choose **New profile** or **Import .rdp**. Review the folder, target, protocol, port and production marker. Import reads a direct desktop address and port from a local UTF-8 or UTF-16LE file up to 256 KiB. It discards credentials and device settings and rejects unsupported gateway, RemoteApp and signed configurations. Saving a profile does not connect.
2. **Organize.** Star a favorite with **Ctrl+D**, drag a disconnected profile to a folder or rearrange the tabs. A tab initially shows a preview. Demo mode uses temporary profiles and cannot connect.
3. **Verify the destination.** Select **Connect**, check the environment and enter credentials in the sign-in form. SSH uses password authentication and requires an independently verified SHA256 host-key fingerprint. RDP requires a trusted certificate matching the server name and Network Level Authentication (NLA).
4. **Work side by side.** Choose **Split view**. Click the right pane to swap sides, then click the left session to send input. Check the target and **Live · Input** marker before typing. **Ctrl+Alt+Home** returns control to the workspace.
5. **Disconnect.** Use **Disconnect** or close the tab. A disconnected Windows desktop can remain signed in. Sign out inside the remote desktop when the task requires it.

### What has been tested?

| Check | Evidence from the local Windows alpha |
|---|---|
| SSH | Two authenticated loopback sessions with independent echo servers. Pane switching, input isolation, disconnect and wrong-key rejection passed. The servers did not run a shell. |
| RDP | Negotiation, rejection of a downgrade and invalid TLS peer, input encoding, desktop size limits and pointer mapping passed automated checks. |
| Mixed sessions | Both SSH sessions survived a rejected RDP connection. Successful Windows desktop login alongside a live SSH shell still needs an independent PC. |
| Remaining checks | Real shell applications, Windows sign-in and reactivation, reconnects, keyboard layouts, peripherals, display scaling and accessibility. |

The alpha limits workers to four, including sessions still closing. SSH uses an 80×24 terminal with limited styling and no scrollback. RDP clipboard, audio, drive and USB redirection are unavailable. Profile metadata, favorites and a previous catalogue are stored locally in plaintext under `%LOCALAPPDATA%\WindowsRustToolkit\RemoteManager`. Passwords are excluded from saved profiles. Keep secrets out of names, screenshots and issue reports.

## macOS and VPN plans

**[Get Remote Manager for Apple Silicon](docs/REMOTE-MANAGER-MACOS.md)** · [Native CI builds](https://github.com/ronikoz/windows-rust-toolkit/actions?query=workflow%3A%22Native+Remote+Manager%22)

Open two SSH sessions side by side. Enter and verify the destination separately in each pane. Click the terminal you intend to control and check its focus border. The screenshot shows two authenticated loopback servers echoing different input. They cannot run shell commands.

![Mac SSH preview showing two separate echoes](docs/guide/remote-mac.png)

The development app is ad hoc signed and unnotarized. GitHub requires sign-in for temporary build artifacts. The earlier [offline developer kit](remote/macos/README.md) tests the engine only. RDP and profile storage are still Windows-only UI features.


A future VPN profile could check the expected adapter, DNS and route before connecting. A VPN can affect other apps and sessions. Automatic tunnel changes and per-session route isolation remain design work.


## Contribute

**You can help without writing Rust.** Try a walkthrough on a second Windows PC. If a step is confusing, tell us where you stopped and what you expected to see.

| I want to… | Where to start | What helps most |
|---|---|---|
| Test a release | [Report a bug](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md) | Tool version, Windows build, display scale, exact steps and expected vs. observed behavior |
| Improve a walkthrough | [Open a documentation or feature request](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) | Identify the confusing sentence and suggest clearer wording |
| Suggest an IT workflow | [Discuss an idea](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) | Describe one troubleshooting question, the evidence needed and a safe way to verify it |
| Contribute code | [Read the contributor guide](CONTRIBUTING.md) | Pick one tool, add a small regression test, then open a focused pull request |

**For a useful report**, include the exact release tag, the viewer, your Windows version, the steps you tried and the smallest example that reproduces the problem. For preview ideas, label the request as a proposal so maintainers can separate it from release bugs.

Good first tests include keyboard-only navigation, high contrast, 150% scaling and IPv6 filtering. Use fictional examples. **Never post a customer log, full endpoint list or unredacted screenshot.** [Report a vulnerability privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

---

## What stays on your PC?

The four downloadable viewers read local Windows data. They leave service settings, firewall policy and logs unchanged. They never upload records or submit tickets. Windows may restrict access to logs, policy details, services and process names. Network Viewer performs no DNS lookups or probes. If a field is unavailable, check the account’s access before interpreting a missing result.

Exports and copied ticket drafts can contain sensitive information. Review them before sharing. For a bug report, use synthetic examples and include the app version, Windows build and steps to reproduce. [Report a security issue privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

## Technical reference

The four downloadable viewers are native Rust executables for Windows x64. Event Viewer uses the Windows Event Log API. Firewall Viewer reads local policy through `INetFwPolicy2`. Service Viewer queries the local Service Control Manager. Network Viewer reads numeric endpoint tables through Windows IP Helper. All four use bounded in-memory data and native Win32 controls. The tools share a Win32 theme and controls, with separate collectors and release packages.

| Need | Guide |
|---|---|
| Endpoint fields, PID attribution and validation | [Network Viewer reference](docs/NETWORK-VIEWER.md) |
| Service snapshot, startup and dependencies | [Service Viewer reference](docs/SERVICE-SNAPSHOT.md) |
| Event filters, limits, XML and CLI examples | [Event Viewer reference](docs/EVENT-VIEWER.md) |
| Firewall scope, source build and validation | [Firewall Viewer reference](firewall/README.md) |
| Automated checks and packaging | [Build and release](docs/RELEASE.md) |
| Test results and remaining gaps | [Implementation status](docs/IMPLEMENTATION-STATUS.md) · [Roadmap](docs/ROADMAP.md) |
| Report a bug or security issue | [Contributing](CONTRIBUTING.md) · [Security policy](SECURITY.md) |

Original project code is available under your choice of the [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE) license. Dependencies retain their respective licenses.
