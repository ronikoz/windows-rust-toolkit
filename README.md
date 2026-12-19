# Windows Rust Toolkit

Five read-only Windows viewers and a separate interactive Remote Manager, built by [Ron Kozach](https://github.com/ronikoz) for IT teams.

[Downloads](#download-for-windows-x64) · [Viewer walkthrough](docs/WALKTHROUGH.md) · [Remote Manager](#remote-manager) · [Mac](#macos-and-vpn-plans) · **[Contribute](#contribute)** · [Security](SECURITY.md)

## Download for Windows x64

**[Download all five viewers · RC3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Windows-Rust-Toolkit-v0.1.0-rc.3-windows-x64-unsigned.zip)** · **[Remote Manager · Alpha 3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-windows-x64-unsigned.zip)** · [SHA-256 checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/SHA256SUMS.txt) · [Release notes](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/toolkit-v0.1.0-rc.3)

**Using a Mac?** [Download Remote Manager for Apple Silicon · Alpha 3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-macos-arm64.zip). This build supports SSH only. [Mac setup and limits](docs/REMOTE-MANAGER-MACOS.md).

These are permanent GitHub Release downloads. The viewer bundle includes Resource Viewer Alpha 1. Remote Manager can change remote systems through keyboard and mouse input, so it ships separately. Use the alphas on authorized test machines.

| What are you investigating? | Individual Windows ZIP | Run after extraction |
|---|---|---|
| A slow PC or busy process | [Resource Viewer Alpha 1](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Resource-Viewer-v0.1.0-alpha.1-windows-x64-unsigned.zip) | `resource-viewer.exe` |
| An unexpected listener | [Network Viewer RC4](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Network-Viewer-v0.1.0-rc.4-windows-x64-unsigned.zip) | `network-viewer.exe` |
| A stopped service | [Service Viewer RC4](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Service-Viewer-v0.1.0-rc.4-windows-x64-unsigned.zip) | `service-viewer.exe` |
| A rule or blocked port | [Firewall Viewer RC5](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Firewall-Viewer-v0.1.0-rc.5-windows-x64-unsigned.zip) | `firewall-viewer.exe` |
| An error or repeating failure | [Event Viewer RC8](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Event-Viewer-v0.1.0-rc.8-windows-x64-unsigned.zip) | `event-viewer.exe` |
| A remote desktop or SSH session | [Remote Manager Alpha 3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-windows-x64-unsigned.zip) | `remote-workspace.exe` |

### Verify and open a download

1. Download your ZIP and the [checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/SHA256SUMS.txt). In PowerShell, run `Get-FileHash .\*.zip -Algorithm SHA256` in the download folder. Match the filename and full hash. Stop on a mismatch.
2. Use **Extract All** into a new trusted folder. Keep the viewer bundle together. Start the executable above as a standard user. The Windows builds are unsigned. Keep Windows security protections enabled.
3. When upgrading Remote Manager, close it and back up the existing profile folder first. Alpha 3 reads earlier catalogues. Older clients cannot read the new explicit folders field.

## Follow a finding across viewers

Start with a busy process, note its PID, then check its network endpoints, service, firewall rules and events. Verify process identity and time because Windows can reuse PIDs. [Follow a worked example](docs/WALKTHROUGH.md).

![Event, Network, Service and Firewall viewers with synthetic data](docs/guide/viewers-rc3.png)

### Resource Viewer

Press **F5** for a fresh sample. Compare the CPU, RAM and I/O leaders or search by PID. A dash means a measurement was unavailable. Process I/O includes more than disk access. [How sampling works](resource/README.md).

![Resource Viewer with process leaders, sample table and inspector](docs/guide/resource-viewer.png)

### Network Viewer

Find a listener with `L:443` or look up a process with `PID:1234`. [Network guide](docs/WALKTHROUGH.md#network-viewer).

### Service Viewer

Check service state, startup and dependencies. [Service guide](docs/WALKTHROUGH.md#service-viewer).

### Firewall Viewer

Review the active profile and both inbound and outbound rules before drawing conclusions. [Firewall guide](docs/WALKTHROUGH.md#firewall-viewer).

### Event Viewer

Filter a channel, find repeated errors and review event details before exporting. [Event guide](docs/WALKTHROUGH.md#event-viewer).

## Remote Manager

**[Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-windows-x64-unsigned.zip)** · **[Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-macos-arm64.zip)** · [Build and test](remote/README.md) · [Third-party notices](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-Third-Party-Notices.zip)

### Group connections on Windows

1. Choose **New folder** or press **Ctrl+Shift+N**. Enter `Sites/London` to create a nested group. Press **Create folder**. Empty folders persist after restart.
2. Select the folder and choose **New profile**. Enter a name, protocol and destination, then save with **Ctrl+S**. Use **Choose** to select an existing folder in the editor.
3. Drag a disconnected profile onto another folder and review the move, or change **Folder** in **Edit profile**. Only the local catalogue changes. No session starts automatically.

![Creating the Sites/London folder](docs/guide/remote-folder.png)

![RDP and SSH connections grouped under London before sign-in](docs/guide/remote-overview.png)

### From a profile to a session

- Choose **Import .rdp file** or press **Ctrl+I** for direct desktop addresses. Review the imported host and port. Credentials, device settings and unsupported configurations are excluded. [Import limits](remote/README.md).
- Select **Connect**. For SSH, obtain the server’s SHA256 host key fingerprint independently. For RDP, use a trusted matching certificate and NLA.
- Choose **Split view**. Only the left session accepts remote input. Check **Live · Input** before typing. **Ctrl+Alt+Home** releases remote input. Use **F6** or **Swap** to change sides.
- Disconnect each tab. Disconnecting a Windows desktop can leave the remote account signed in.

### What has been tested?

| Check | Evidence for Windows Alpha 3 |
|---|---|
| SSH | Two authenticated loopback sessions with independent echo servers. Pane switching, input isolation, disconnect and wrong-key rejection passed. The servers did not run a shell. |
| RDP | Negotiation, rejection of a downgrade and invalid TLS peer, input encoding, desktop size limits and pointer mapping passed automated checks. |
| Mixed sessions | Both SSH sessions survived a rejected RDP connection. Successful Windows desktop login alongside a live SSH shell still needs an independent PC. |
| Remaining checks | Real shell applications, Windows sign-in and reactivation, reconnects, keyboard layouts, peripherals, display scaling and accessibility. |

The alpha limits workers to four, including sessions still closing. SSH uses an 80×24 terminal with limited styling and no scrollback. RDP clipboard, audio, drive and USB redirection are unavailable. Profile metadata, favorites and a previous catalogue are stored locally in plaintext under `%LOCALAPPDATA%\WindowsRustToolkit\RemoteManager`. Passwords are excluded from saved profiles. Keep secrets out of names, screenshots and issue reports.

## macOS and VPN plans

**[Download Remote Manager for Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.3/Remote-Manager-v0.1.0-alpha.3-macos-arm64.zip)** · [Setup and native test results](docs/REMOTE-MANAGER-MACOS.md)

Extract the ZIP on your Mac. The app is ad hoc signed and unnotarized. Keep Gatekeeper enabled. If your Mac blocks launch, use the local build instructions or request an IT review.

1. Click **+ Folder** and name the group. Choose it from the folder menu.
2. Enter the host, port and username. Choose **Save** to remember that endpoint. Both panes share the local library. Passwords and host key fingerprints are not saved.
3. Select an endpoint, enter the password and verify the complete fingerprint independently. Choose **Connect**. Repeat for the other pane.
4. Use **⌘1** and **⌘2** to switch sides. Check **Keyboard active** before typing.

![Mac connection library with folder and save controls](docs/guide/remote-mac-login.png)

![Two independent loopback SSH sessions on macOS](docs/guide/remote-mac.png)

The Mac app currently supports flat SSH groups. RDP and automatic VPN configuration are not available on Mac. No build changes VPN routes.

## Viewer previews

[Development builds](docs/PREVIEWS.md) are temporary artifacts for contributors. Use the releases above for normal evaluation.


## Contribute

**You can help without writing Rust.** Try a walkthrough on a second Windows PC. If a step is confusing, tell us where you stopped and what you expected to see.

| I want to… | Where to start | What helps most |
|---|---|---|
| Test a release | [Report a bug](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md) | Tool version, Windows build, display scale, exact steps and expected vs. observed behavior |
| Improve a walkthrough | [Open a documentation or feature request](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) | Identify the confusing sentence and suggest clearer wording |
| Suggest an IT workflow | [Discuss an idea](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) | Describe one troubleshooting question, the evidence needed and a safe way to verify it |
| Contribute code | [Read the contributor guide](CONTRIBUTING.md) | Pick one tool, add a small regression test, then open a focused pull request |

**For a useful report**, include the exact release tag, the tool, your operating system version, the steps you tried and the smallest example that reproduces the problem. For preview ideas, label the request as a proposal so maintainers can separate it from release bugs.

Good first tests include keyboard-only navigation, high contrast, 150% scaling and IPv6 filtering. Use fictional examples. **Never post a customer log, full endpoint list or unredacted screenshot.** [Report a vulnerability privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

---

## What stays on your PC?

The five downloadable viewers read local Windows data. They leave service settings, firewall policy and logs unchanged. They never upload records or submit tickets. Windows may restrict access to logs, policy details, services and process names. Network Viewer performs no DNS lookups or probes. If a field is unavailable, check the account’s access before interpreting a missing result.

Exports and copied ticket drafts can contain sensitive information. Review them before sharing. For a bug report, use synthetic examples and include the app version, Windows build and steps to reproduce. [Report a security issue privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

## Technical reference

The five downloadable viewers are native Rust executables for Windows x64. Event Viewer uses the Windows Event Log API. Firewall Viewer reads local policy through `INetFwPolicy2`. Service Viewer queries the local Service Control Manager. Network Viewer reads numeric endpoint tables through Windows IP Helper. Resource Viewer samples local processes. All five use bounded in-memory data and native Win32 controls. The tools share a Win32 theme and controls, with separate collectors and release packages.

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
