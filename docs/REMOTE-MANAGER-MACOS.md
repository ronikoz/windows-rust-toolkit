# Remote Manager for macOS

## Try the SSH preview

[Download Alpha 5 for Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip) · [Native tests](https://github.com/ronikoz/windows-rust-toolkit/actions/runs/50593936189)

The Apple Silicon build targets macOS 11 Big Sur and later. It supports SSH only. The previous Alpha 4 app required macOS 15. This change does not remove Gatekeeper warnings.

### If you see “Remote Manager” Not Opened

Apple cannot verify this preview because it has an ad hoc signature and no Apple notarization. A newer Mac can show this warning too. Choose **Done**. Keep Gatekeeper enabled.

1. Download the ZIP and [checksums](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/SHA256SUMS.txt) from the [same release](https://github.com/ronikoz/windows-rust-toolkit/releases/tag/remote-mac-v0.1.0-alpha.5). In Terminal compare the entire hash with the entry for your ZIP.

   ```sh
   cd ~/Downloads
   shasum -a 256 Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip
   ```

2. A matching hash confirms that the file matches the release. It does not establish that the app is safe. Stop if the hash differs or macOS reports damage or malware.
3. Extract the ZIP in Finder and move **Remote Manager.app** to Applications. Open the app once. If you trust this build and your device policy permits it, follow [Apple’s instructions](https://support.apple.com/en-us/102445) for **System Settings → Privacy & Security → Open Anyway**. This exception applies to this app. If the option is missing on a managed Mac, contact IT. You can also [build locally](#build-locally).

## Connect to an SSH server

Choose **+ Folder** to create a group. Enter a host, port and username and choose **Save**. Both panes use the same library at `~/Library/Application Support/Remote Manager/connections.json`. Switching endpoints clears credentials and the fingerprint. Verify each endpoint independently.

![Two independent SSH sessions in the AppKit window using synthetic loopback echo servers](guide/remote-mac.png)

![Independent account and verification fields](guide/remote-mac-login.png)

1. Use an authorized test account. Obtain the server's complete SHA256 fingerprint from a trusted administrator independently of the connection.
2. Enter the hostname, port, username, password and fingerprint on the left. Connect. Wait for **Live**, then click the terminal before typing.
3. Repeat on the right. Use **⌘1** and **⌘2** to switch sides. Confirm the highlighted pane and destination before entering commands. A new connection does not take keyboard focus.
4. Disconnect one pane and verify the other is still responsive. Disconnect both before closing the window.

The app sends keystrokes to real systems. The test servers only echo bytes. Use test systems and keep secrets out of screenshots. Passwords pass through a secure input field and process memory. They are sent to the worker through a pipe and are absent from process arguments and profiles. Full memory erasure is unverified.

## Working in a smaller window

The minimum content size is 840 × 500 points. Hover over a long account name to read its destination. Use Command-1 and Command-2 to switch panes. Verify the active side before typing. Each pane has separate accessibility labels for saving a connection and creating a group.

![Two SSH echo sessions at minimum window size](guide/remote-compact-split.png)

## Build locally

On a Mac with Xcode command line tools, native stable Rust and Python 3.13+ installed, run these from a checkout with internet access for dependencies.

```sh
git clone --branch remote-mac-v0.1.0-alpha.5 --depth 1 https://github.com/ronikoz/windows-rust-toolkit.git remote-manager-alpha5
cd remote-manager-alpha5
bash remote/macos/verify.sh
bash remote/macos/build-app.sh --test
```

Each build creates a fresh directory under `remote/macos/target-ui.*`. The app ZIP contains the AppKit executable and Rust SSH worker. Open the locally built Remote Manager.app in the output directory. Test servers run outside the bundle. Delete that build directory to remove the preview. The original [M1 offline kit](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-v0.1.0-alpha.2/Remote-Manager-Mac-Offline-M1.zip) is an earlier engine-only snapshot.

## Verification and design

The macOS 15 job extracts the ZIP and verifies the code signatures, executable permissions, byte identity and minimum target for both binaries. A macOS 26 job downloads the same artifact. Both open the extracted app with Launch Services, confirm a visible window, then run the extracted GUI and bundled SSH helper against two independent loopback servers. This does not simulate Safari quarantine, Apple notarization or managed-device policies. The test changes first responder, dispatches synthetic key events, checks distinct echoes and rejects cross-pane markers. After closing the left pane, the right must echo another marker. The workflow uploads the app and screenshot only after success.

An early test authenticated both sessions but received no keyboard input. The initial login read held the stdin lock while the input thread waited. Releasing that guard before starting the session restored input. Keep the split test in the release gate.

Swift owns native controls, focus and lifecycle. Each pane runs its own Rust process for host verification, authentication and VT parsing. This avoids shared terminal state and isolates shutdown. Process overhead is unmeasured. The current display is fixed at 80 × 24 with plain text. Full-screen editors, non-US input, physical keyboard focus, VoiceOver, Retina scaling, real shell servers and long-running resource use need hands-on checks. The Mac GUI has no RDP or file import yet. Windows validation remains separate.

## Next steps

| Boundary | Reuse candidate | Mac-specific work |
|---|---|---|
| Profiles | Version 1 catalogue validation, tree and tab model | Private Application Support directory, atomic saves, conflict checks, favorites and native file picker |
| Import | Bounded UTF-8 and UTF-16LE parser | Separate Windows path checks from parsing. Validate local file handles and reject unsafe links. Review before saving. |
| Session state | Request, cancellation, bounded queues, output and worker lifecycle | Keep terminal rendering responsive under sustained output. Keep UI objects out of workers. |
| SSH | russh, pinned host keys and vt100 | Validate keyboard, composition, resize and screen reader output |
| RDP | IronRDP negotiation, frame decode and input model | Verify native certificate trust, Retina coordinates, modifier mapping, scroll, pointer capture and release on app switch |
| Secrets | One-use credentials and no profile secrets | Native secure entry. No persistent passwords in the alpha. Keychain only after a separate opt-in design. |

Avoid a new shared toolkit framework. Extract only the modules that both Remote Manager clients actually compile and test. Keep platform dependencies in platform-specific manifests. An earlier local connector experiment checked a DNS dependency for an Apple target. That evidence does not establish an Apple build of the complete connector. Audit the generated dependency patches and the outstanding descriptor-lifetime warning before adopting them.

## Task board

| Task | Depends on | Acceptance |
|---|---|---|
| M0 · Identify Mac | Access | Record the read-only checks below. Select the host architecture and a proposed minimum OS. |
| M1 · Compile engines | M0 | Build and link both clients on macOS. Run catalogue, import, host-key and cancellation tests. No Win32-only dependency in the Mac target. Re-run Windows regressions. |
| M2 · Native shell | M1 | Searchable sidebar, favorites, tabs, split view, secure sign-in and an explicit active target. Verify keyboard-only navigation and VoiceOver labels. |
| M3 · SSH milestone | M2 | Pass the two-server test above, early prompt, wrong pin before authentication, disconnect, reconnect and sleep/wake checks. Test a separate approved shell account. |
| M4 · Desktop | M2 and approved Windows target | Verify trusted NLA login, invalid-name rejection, live frame changes, Retina hit testing and no redirected devices. |
| M5 · Mixed panes | M3 and M4 | Keep SSH and RDP live together. Test held modifiers during pane changes, Command-Tab, interrupted capture, network loss and closing either tab. Require zero cross-target input. |
| M6 · Candidate | M5 | Measure startup, idle CPU, memory, frame latency and cleanup. Test the app bundle on a clean account. Decide signing and distribution separately. |

### Read-only Mac preflight

Run in Terminal on the Mac. These checks identify OS, hardware architecture and existing tools. Missing tools remain setup tasks. Do not install anything or change the selected developer directory during inventory.

```sh
sw_vers -productVersion
uname -m
sysctl -n hw.optional.arm64 2>/dev/null
xcode-select -p
command -v cargo && cargo --version
command -v rustc && rustc -Vv
command -v rustup && rustup target list --installed
```

Inspect architecture mismatches before choosing the target. Record only versions and architecture, no hardware identifiers or account names.

## Operating rules

Keep target name, protocol, production status and keyboard ownership visible in each pane. A click that changes focus must not also click a remote control. Release held input before changing targets. Reserve a local escape shortcut that works during capture. Verify the UI on a laptop display and an external monitor. Add GPU acceleration only if profiling identifies rendering as the bottleneck.

Defer sync, VPN activation, credential persistence and file transfer. If VPN selection is added, start with read-only route checks as described in the [VPN plan](../README.md#macos-and-vpn-plans).
