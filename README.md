# Windows Rust Toolkit

**[Development roadmap](docs/ROADMAP.md)** · [Test Preview 6 and see screenshots](docs/PREVIEW-6.md)

**Windows x64 Preview 6** · [Five viewers](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Windows-Viewers-Preview-6-x64-unsigned.zip) · [Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Remote-Manager-Preview-6-Windows-x64-unsigned.zip) · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/SHA256SUMS.txt)

The updated buttons use mint for primary actions, icons for common tasks and rounded keyboard focus indicators. These Windows x64 builds are unsigned. Extract each ZIP into its own folder and keep the viewer executables together. Run `remote-workspace.exe --demo` for disconnected examples.

Investigate a Windows problem from a busy process to its network connections, services, firewall rules and events. The five native Rust viewers read local state and run as a standard user. Use them individually or together. [Ron Kozach](https://github.com/ronikoz) built the toolkit for IT teams.

**Remote Manager is a separate interactive client.** It supports RDP and SSH on Windows and SSH on Apple Silicon. Keyboard and mouse input can change a remote system. Use an authorized test environment.

[Downloads](#download-for-windows-x64) · [Viewer walkthrough](docs/WALKTHROUGH.md) · [Remote Manager](#remote-manager) · [Mac](#macos-and-vpn-plans) · **[Contribute](#contribute)** · [Security](SECURITY.md)

**First visit?** [Follow a sample investigation](docs/WALKTHROUGH.md) with the viewer bundle, [try a keyboard check](CONTRIBUTING.md#test-without-building) or [run one Rust test](CONTRIBUTING.md#run-your-first-rust-test) with synthetic data.

## Download for Windows x64

**[Download all five viewers · RC4](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Windows-Rust-Toolkit-v0.1.0-rc.4-windows-x64-unsigned.zip)** · **[Remote Manager · Alpha 16](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-v0.1.0-alpha.16-windows-x64-unsigned.zip)** · [Remote Manager checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/SHA256SUMS.txt) · [Viewer checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/SHA256SUMS.txt) · [Viewer release notes](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/toolkit-v0.1.0-rc.4)

**Using a Mac?** [Download Remote Manager for Apple Silicon · Alpha 5](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip). SSH only, macOS 11+ target. **Unnotarized preview.** [First launch and Gatekeeper help](docs/REMOTE-MANAGER-MACOS.md).

The viewer bundle includes Resource Viewer Alpha 2. Choose an individual ZIP below if you only need one tool.

| What are you investigating? | Individual Windows ZIP | Run after extraction |
|---|---|---|
| A slow PC or busy process | [Resource Viewer Alpha 2](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Resource-Viewer-v0.1.0-alpha.2-windows-x64-unsigned.zip) | `resource-viewer.exe` |
| An unexpected listener | [Network Viewer RC5](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Network-Viewer-v0.1.0-rc.5-windows-x64-unsigned.zip) | `network-viewer.exe` |
| A stopped service | [Service Viewer RC5](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Service-Viewer-v0.1.0-rc.5-windows-x64-unsigned.zip) | `service-viewer.exe` |
| A rule or blocked port | [Firewall Viewer RC6](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Firewall-Viewer-v0.1.0-rc.6-windows-x64-unsigned.zip) | `firewall-viewer.exe` |
| An error or repeating failure | [Event Viewer RC9](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/Event-Viewer-v0.1.0-rc.9-windows-x64-unsigned.zip) | `event-viewer.exe` |
| A remote desktop or SSH session | [Remote Manager Alpha 16](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-v0.1.0-alpha.16-windows-x64-unsigned.zip) | `remote-workspace.exe` |

### Verify and open a download

1. Download your ZIP and [Remote Manager checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/SHA256SUMS.txt) or [viewer checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-rc.4/SHA256SUMS.txt). In PowerShell, run `Get-FileHash .\*.zip -Algorithm SHA256` in the download folder. Match the filename and full hash. Stop on a mismatch.
2. Use **Extract All** into a new trusted folder. Keep the viewer bundle together. Start the executable above as a standard user. The Windows builds are unsigned. Keep Windows security protections enabled.
3. When upgrading Remote Manager, close it and back up the existing profile folder first. Alpha 16 reads earlier catalogues. Older clients cannot read the new explicit folders field.

## Follow a finding across viewers

Start with a busy process, note its PID, then check its network endpoints, service, firewall rules and events. Verify process identity and time because Windows can reuse PIDs. [Follow a worked example](docs/WALKTHROUGH.md).

### Preview 6 walkthrough

These captures use sample data. Click a screenshot to inspect the controls at full size.

| Network Viewer | Service Viewer |
|---|---|
| Search for the PID and check the local port. | Filter by PID to identify the service. |
| ![Network endpoints](docs/guide/preview6/network.png) | ![Service details](docs/guide/preview6/service.png) |

| Firewall Viewer | Event Viewer |
|---|---|
| Inspect the matching rules and their direction. | Choose a log and select **Run query** to inspect matching events. |
| ![Firewall rules](docs/guide/preview6/firewall.png) | ![Application log](docs/guide/preview6/event.png) |

### Navigate without a mouse

In any viewer press **Ctrl+K**. Type **reload** to refresh, **expand details** to enlarge the inspector or **shortcuts** to find the keyboard guide. Use **↑** and **↓** to choose a command. **Enter** runs it. **Esc** closes the palette.

![Network Viewer command menu with keyboard controls](docs/guide/commands.png)

Windows uses GDI scaling for the five viewers. Remote Manager adapts its editor to shorter windows. [See what we tested at compact sizes](docs/IMPLEMENTATION-STATUS.md).

### Resource Viewer

Press **F5** for a fresh sample. Compare the CPU, RAM and I/O leaders or search by PID. A dash means a measurement was unavailable. Process I/O includes more than disk access. [How sampling works](resource/README.md).

![Resource Viewer with process leaders, sample table and inspector](docs/guide/preview6/resource.png)

### Network Viewer

Find a listener with `L:443` or look up a process with `PID:1234`. [Network guide](docs/WALKTHROUGH.md#network-viewer).

### Service Viewer

Check service state, startup and dependencies. [Service guide](docs/WALKTHROUGH.md#service-viewer).

### Firewall Viewer

Review the active profile and both inbound and outbound rules before drawing conclusions. [Firewall guide](docs/WALKTHROUGH.md#firewall-viewer).

### Event Viewer

Filter a channel, find repeated errors and review event details before exporting. [Event guide](docs/WALKTHROUGH.md#event-viewer).

## Remote Manager

[Windows Alpha 16 results and test guide](docs/REMOTE-ALPHA16.md) · [Alpha 15 baseline](docs/REMOTE-ALPHA15.md)

**Check a slow RDP session.** Open **Advanced** while connected. Compare **FPS drawn** with the cap and watch the queue delay. If **AVC** rises while **Direct** stays at zero, video is decoding through the compatibility renderer. That is expected with AVC444. If the picture freezes, pause input until a fresh desktop appears. [Read the diagnostics](remote/README.md#reading-performance-diagnostics).

**[Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-v0.1.0-alpha.16-windows-x64-unsigned.zip)** · **[Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip)** · [Build and test](remote/README.md) · [Third-party notices](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-Third-Party-Notices.zip)

<details>
<summary>See the Advanced performance view during a live RDP test</summary>

![Remote Manager Advanced view showing 17 FPS drawn, a 60 FPS cap, 1340 decoded AVC pictures, zero direct textures and no decoder failures](docs/guide/remote-performance.png)

The colored bars are a synthetic test desktop. The counters above and below it belong to Remote Manager. This snapshot shows AVC decoding with Direct2D presentation. The FPS number is a momentary draw rate.

</details>

### Windows Preview 6

![Remote Manager split demo](docs/guide/preview6/split.png)

[Preview 6 guide and measured results](docs/PREVIEW-6.md) · Press **Ctrl+B** to reclaim space in any of the six Windows tools. In Remote Manager, **Ctrl+K** brings the library back and focuses search. The public Alpha 16 download predates these changes.

- Choose **Folder** to create a group. Select a folder or a connection and choose **Subfolder** to start with its parent path. Add the final name and press **Ctrl+S**. **Esc** cancels.
- Choose **Connect** and enter the username. For SSH, verify and enter the host fingerprint first. Type a password for one connection, or choose **Save password** and confirm to store or replace it immediately, even before authentication succeeds.
- Next time, enter the same username and SSH fingerprint if applicable, leave the password blank and press **Enter**. Check the account, credential source and destination before confirming. A typed password overrides the saved one for this connection.
- **Forget** removes the matching Windows Credential Manager entry. Profiles with the same protocol, host, port, username, production setting and SSH fingerprint share it. Forget before changing these fields or deleting the last matching profile. Entries persist independently of profiles and backups.
- Use this option only on a Windows account you control. Other software running as you may access generic Windows credentials. macOS still prompts for a password.

### Group connections on Windows

1. Choose **New folder** or press **Ctrl+Shift+N**. Enter `Sites/London` to create a nested group. Press **Create folder**. Empty folders persist after restart.
2. Select the folder and choose **New profile**. Enter a name, protocol and destination, then save with **Ctrl+S**. Press **F4** in the editor to pick a folder. A check mark identifies the current folder. **Esc** closes the picker without moving the connection.
3. Drag a disconnected profile onto another folder and review the move, or change **Folder** in **Edit profile**. Only the local catalogue changes. No session starts automatically.

![Creating the Sites/London folder](docs/guide/preview6/folder.png)

![RDP and SSH connections grouped under London before sign-in](docs/guide/preview6/overview.png)

### Find the right connection

Press **Ctrl+F** and type **ssh london**. Each word can match a different field. Check the active filter if the result is missing. **Esc** in search clears the text. **Enter** moves to the tree without connecting.

![Editing a Windows profile with the F4 folder picker](docs/guide/remote-editor.png)

### From a profile to a session

- Choose **Import .rdp file** or press **Ctrl+I** for direct desktop addresses. Review the imported host and port. Credentials, device settings and unsupported configurations are excluded. [Import limits](remote/README.md).
- Select **Connect**. For SSH, obtain the server’s SHA256 host key fingerprint independently. For RDP, enter the full DNS name and use NLA. If **Review RDP certificate** appears, compare the full SHA-256 fingerprint with your administrator over a separate trusted channel. Choose **No** if unsure. [Certificate review and troubleshooting](remote/README.md#rdp-certificate-review-on-windows).
- Choose **Split view**. Only the left session accepts remote input. Check **Live · Input** before typing. **Ctrl+Alt+Home** releases remote input. Use **F6** or **Swap** to change sides.
- Disconnect each tab. Disconnecting a Windows desktop can leave the remote account signed in.

### Windows RDP display settings

On the sign-in screen, click the size, color and FPS buttons to cycle options. Settings reset on each new login.

- **Start with Auto** for a changing network. Compatible servers can resize the desktop while you stay signed in. Open **Advanced** to see desktop size, the local FPS cap, inbound traffic and round-trip time.
- **Keep windows in place** by selecting a fixed size and leaving FPS on Auto.
- **Slow link** — try 720p, 16-bit color and 15 FPS. Color changes require reconnecting.
- **High-DPI monitor** — try 1440p at 150% or 4K at 200%. The server decides what it accepts.

The 60 FPS setting is a client cap. The actual frame rate depends on the server, workload and client. [Display settings](remote/README.md#adaptive-display-on-windows-alpha-16) · [Measurements and limitations](docs/REMOTE-ALPHA16.md) · [Try graphics over UDP](remote/README.md#try-the-windows-experiments)

### What has been tested?

| Check | Evidence for Windows Alpha 16 |
|---|---|
| SSH | Two authenticated loopback sessions with independent echo servers. Pane switching, input isolation, disconnect and wrong-key rejection passed. The servers did not run a shell. |
| RDP | Loopback tests covered one-time approval through the first CredSSP request, refusal and wrong-host blocking. Negotiation, rejection of a downgrade and invalid TLS peer, input encoding, desktop size limits and pointer mapping passed automated checks. |
| Live RDP | Windows Server 2022 delivered AVC444. A diagnostic build recovered from injected decoder failures at submissions 40 and 180. The original RDP connection stayed open. Live direct AVC420 texture recovery still needs a suitable server. |
| Visible frame rate | Alpha 16 averaged 11.69 and 16.85 visible changes/s at 720p. MSTSC averaged 11.13 and 12.82. Neither sustained 60 FPS in the one-vCPU VM. [Method and results](docs/REMOTE-ALPHA16.md) |
| Mixed sessions | Both SSH sessions survived a rejected RDP connection. Successful Windows desktop login alongside a live SSH shell still needs an independent PC. |
| Remaining checks | Real shell applications, independent-PC sign-in and reconnects, keyboard layouts, peripherals, display scaling and accessibility. |

The alpha limits workers to four, including sessions still closing. SSH uses an 80×24 terminal with limited styling and no scrollback. RDP clipboard, audio, drive and USB redirection are unavailable. Profile metadata, favorites and a previous catalogue are stored locally in plaintext under `%LOCALAPPDATA%\WindowsRustToolkit\RemoteManager`. Passwords are excluded from saved profiles. Keep secrets out of names, screenshots and issue reports.

## macOS and VPN plans

**[Download Remote Manager for Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip)** · [Setup and native test results](docs/REMOTE-MANAGER-MACOS.md)

**Mac Alpha 5** targets Apple Silicon on macOS 11 or later. [GitHub Actions](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50593936189) opened the extracted app and tested its bundled SSH helper on macOS 15 and 26. Older versions are deployment targets only.

**“Remote Manager” Not Opened?** This preview has an ad hoc signature and no Apple notarization. This warning can appear even on a new Mac. [Verify the ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/SHA256SUMS.txt), then follow the [first-launch guide](docs/REMOTE-MANAGER-MACOS.md) or [build locally](docs/REMOTE-MANAGER-MACOS.md#build-locally). Keep Gatekeeper enabled.

1. Click **+ Folder** and name the group. Choose it from the folder menu.
2. Enter the host, port and username. Choose **Save** to remember that endpoint. Both panes share the local library. Passwords and host key fingerprints are not saved.
3. Select an endpoint, enter the password and verify the complete fingerprint independently. Choose **Connect**. Repeat for the other pane.
4. Use **⌘1** and **⌘2** to switch sides. Check **Live · Input** before typing.

The two panes share saved accounts. Adding an account in one pane keeps the other pane on the same endpoint when the list reorders. At smaller sizes the folder and account selectors each have their own row.

![Compact Apple Silicon connection form](docs/guide/remote-compact.png)

![Two independent loopback SSH sessions on macOS](docs/guide/remote-mac.png)

The Mac app currently supports flat SSH groups. RDP and automatic VPN configuration are not available on Mac. No build changes VPN routes.

## Viewer previews

[Development builds](docs/PREVIEWS.md) are temporary artifacts for contributors. Use the releases above for normal evaluation.

## Contribute

**Help test Remote Manager on different hardware.** Can you reproduce [the 60 FPS benchmark](docs/REMOTE-ALPHA16.md) on an authorized Windows server delivering AVC? Share the GPU, OS build, selected renderer, source cadence and anonymized counts. A result below 60 FPS is just as useful. Keep credentials, machine names and real desktop captures private.

**No Rust experience required.** Pick one workflow and describe what you observed. The [contributor guide](CONTRIBUTING.md) includes setup, commands and expected results.

| Start here | A useful first contribution |
|---|---|
| [Test a release](CONTRIBUTING.md#test-without-building) | Try the command palette with keyboard only, Narrator or high contrast. [Report a bug](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md) with the exact keys and where focus landed. |
| [Improve a guide](docs/WALKTHROUGH.md) | Find a step that assumes prior knowledge. Suggest the button label, expected result and what to check if the list is empty. |
| [Propose a workflow](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=idea.md) | Describe one troubleshooting question and a safe way to check the answer with Windows tools. |
| [Change code](CONTRIBUTING.md#choose-the-right-project) | Find the app’s manifest, add a regression test and [open a focused pull request](CONTRIBUTING.md#open-a-pull-request). |

**Public reports need synthetic data.** See [a safe bug report example](CONTRIBUTING.md#report-a-bug-safely). For suspected vulnerabilities, [report privately](https://github.com/ronikoz/windows-rust-toolkit/security/advisories/new).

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
