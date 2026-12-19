# Windows Rust Toolkit

**Inspect a Windows PC or connect to a lab machine.** Built by [Ron Kozach](https://github.com/ronikoz) for IT teams. The four portable viewers read local system data. Remote Manager is a separate interactive client.

[Downloads](#download-for-windows-x64) · [Illustrated walkthrough](docs/WALKTHROUGH.md) · [Remote Manager](#remote-manager) · [Mac preview](#macos-and-vpn-plans) · **[Contribute](#contribute)** · [Security](SECURITY.md)

## Download for Windows x64

| Choose a package | Download | Verify | First step |
|---|---|---|---|
| Inspect this PC | **[Four viewers · RC2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.2/Windows-Rust-Toolkit-v0.1.0-rc.2-windows-x64-unsigned.zip)** | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.2/SHA256SUMS.txt) | Extract together and open `network-viewer.exe` |
| Connect to another machine | **[Remote Manager · Alpha 2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-v0.1.0-alpha.2-windows-x64-unsigned.zip)** | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/SHA256SUMS.txt) | Launch `remote-workspace.exe` on an authorized lab PC |

**On a Mac?** [Get the Apple Silicon SSH test build](docs/REMOTE-MANAGER-MACOS.md). GitHub sign-in is required. The Mac ZIP in the older Alpha 2 release contains source only.

**Testing the redesigned interfaces?** [Choose a preview build](docs/PREVIEWS.md) for Windows or macOS. These temporary builds include changes made after the tagged releases above.

<details>
<summary>Download just one Windows viewer</summary>

| What do you need to find out? | Portable ZIP | Checksum | Open after extraction |
|---|---|---|---|
| Which process is listening on this port? | [Network Viewer RC3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/network-v0.1.0-rc.3/Network-Viewer-v0.1.0-rc.3-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/network-v0.1.0-rc.3/SHA256SUMS.txt) | <code>network-viewer.exe</code> |
| Is the service running? What does it depend on? | [Service Viewer RC3](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.3/Service-Viewer-v0.1.0-rc.3-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/service-v0.1.0-rc.3/SHA256SUMS.txt) | <code>service-viewer.exe</code> |
| Which rules mention this application or port? | [Firewall Viewer RC4](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.4/Firewall-Viewer-v0.1.0-rc.4-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.4/SHA256SUMS.txt) | <code>firewall-viewer.exe</code> |
| When did this error occur? Did it repeat? | [Event Viewer RC7](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.7/Event-Viewer-v0.1.0-rc.7-windows-x64-unsigned.zip) | [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/v0.1.0-rc.7/SHA256SUMS.txt) | <code>event-viewer.exe</code> |

</details>

> **Unsigned prereleases for evaluation.** If Windows or your organization blocks a download or launch, leave protection enabled and request an IT review. No installer, driver, service, database or cloud account is required.

### Verify and open a download

1. Download the ZIP and SHA-256 file from the **same release**. Each release has its own SHA256SUMS.txt. Keep the pair in a separate folder.
2. In that folder, open PowerShell and run the command below. Compare the complete hash with the matching filename in SHA256SUMS.txt. Stop if they differ. A checksum verifies integrity but cannot authenticate the publisher.
3. Right-click the ZIP, choose **Extract All** into a new folder only trusted users can modify, then open the executable listed above. Files named **snapshot** or **poc** are optional command-line tools.

~~~powershell
Get-FileHash .\*-windows-x64-unsigned.zip -Algorithm SHA256
~~~

## Follow a finding across viewers

Start with a port, identify its owner and check the related policy and events. [Follow the illustrated investigation](docs/WALKTHROUGH.md).

![Viewer investigation workspace](docs/guide/palette.png)

### Network Viewer

Find a listener by local port or process ID. [Open the guide](docs/WALKTHROUGH.md#network-viewer).

### Service Viewer

Check service state, startup and dependencies. [Open the guide](docs/WALKTHROUGH.md#service-viewer).

### Firewall Viewer

Inspect matching rules and active profiles. [Open the guide](docs/WALKTHROUGH.md#firewall-viewer).

### Event Viewer

Find repeated failures and export a time window. [Open the guide](docs/WALKTHROUGH.md#event-viewer).

## Viewer previews

<details>
<summary>Resource Viewer and unreleased layouts</summary>

The development branch uses a shared navy and slate palette, stronger active-view markers, clearer headings and quieter table backgrounds. The published Windows downloads and their screenshots still show the earlier design.

**Development screenshots.** Resource Viewer and the new layouts remain local previews outside the RC2 bundle.

In **Resource Viewer**, select a process and press **F5** a few times. Read the CPU and memory trend from left to right. Each point represents a refresh. Check the PID and creation time before comparing samples because Windows can reuse a PID. Process I/O can include network traffic, so use the machine-wide disk counters for a separate check.

![Resource Viewer showing a selected process and its sample history](docs/guide/views/resource-overview.png)

**Overview** answers the immediate question. **Advanced** exposes identifiers, timestamps and underlying measurements. **Ctrl+M** switches views without changing permissions or redacting the data. [Compare both views across all five viewers](docs/VIEW-MODES.md).

</details>

## Remote Manager

[Windows download](#download-for-windows-x64) · [Release notes](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-v0.1.0-alpha.2) · [Source, build and test instructions](remote/README.md)

The Windows alpha brings RDP desktops and SSH terminals into one tabbed workspace. It uses IronRDP and russh directly. **Remote sessions are interactive.** Commands and clicks can change the remote machine. Use an authorized test system.

**Windows preview** · Choose **New Windows desktop**, **New SSH terminal** or **Import .rdp file** on first launch. A disconnected profile shows its destination, environment and trust requirements. Press **F6** or choose **Swap** to change sides while input is local.

![Windows development build comparing two disconnected demo profiles](docs/guide/remote-overview.png)

<details>
<summary>See the published Alpha 2 interface during a loopback test</summary>

![Two authenticated loopback SSH sessions in split view. Only the left server received the test character Z.](docs/guide/remote-ssh.png)

</details>

### From a profile to a session

[See the first-run screens and keyboard shortcuts](docs/PREVIEWS.md#remote-manager-on-windows).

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

**For a useful report**, include the exact release tag, the tool, your operating system version, the steps you tried and the smallest example that reproduces the problem. For preview ideas, label the request as a proposal so maintainers can separate it from release bugs.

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
