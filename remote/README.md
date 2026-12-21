# Remote Manager

[Windows Alpha 16 results and test guide](../docs/REMOTE-ALPHA16.md) · [Alpha 15 baseline](../docs/REMOTE-ALPHA15.md)

**Check a slow RDP session.** Open **Advanced** while connected. Compare **FPS drawn** with the cap and watch the queue delay. If **AVC** rises while **Direct** stays at zero, video is decoding through the compatibility renderer. That is expected with AVC444. If the picture freezes, pause input until a fresh desktop appears. [Read the diagnostics](README.md#reading-performance-diagnostics).

**Windows Alpha 16 · Mac Alpha 5 · Made by Ron Kozach** · [Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/Remote-Manager-v0.1.0-alpha.16-windows-x64-unsigned.zip) · [Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip) · [Mac SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/SHA256SUMS.txt) · [Windows SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.16/SHA256SUMS.txt)

Use only in an authorized lab. Extract the unsigned Windows archive and run `remote-workspace.exe` as a standard user. On Mac follow the [AppKit guide](../docs/REMOTE-MANAGER-MACOS.md). Desktop login on a separate Windows Server and physical peripheral testing remain open.

Back up your Windows catalogue before saving folders. Older clients may reject the additional folders field.

### Windows Preview 6

[Five viewers](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Windows-Viewers-Preview-6-x64-unsigned.zip) · [Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/Remote-Manager-Preview-6-Windows-x64-unsigned.zip) · [SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/toolkit-v0.1.0-preview.6/SHA256SUMS.txt)

[Preview guide and GPU settings](../docs/PREVIEW-6.md) · [Roadmap](../docs/ROADMAP.md)

- Choose **Folder** to create a group. Select a folder or a connection and choose **Subfolder** to start with its parent path. Add the final name and press **Ctrl+S**. **Esc** cancels.
- Choose **Connect** and enter the username. For SSH, verify and enter the host fingerprint first. Type a password for one connection, or choose **Save password** and confirm to store or replace it immediately, even before authentication succeeds.
- Next time, enter the same username and SSH fingerprint if applicable, leave the password blank and press **Enter**. Check the account, credential source and destination before confirming. A typed password overrides the saved one for this connection.
- **Forget** removes the matching Windows Credential Manager entry. Profiles with the same protocol, host, port, username, production setting and SSH fingerprint share it. Forget before changing these fields or deleting the last matching profile. Entries persist independently of profiles and backups.
- Use this option only on a Windows account you control. Other software running as you may access generic Windows credentials. macOS still prompts for a password.

### Group connections on Windows

1. Choose **New folder** or press **Ctrl+Shift+N**. Enter `Sites/London` to create a nested group. Press **Create folder**. Empty folders persist after restart.
2. Select the folder and choose **New profile**. Enter a name, protocol and destination, then save with **Ctrl+S**. Press **F4** in the editor to pick a folder. A check mark identifies the current folder. **Esc** closes the picker without moving the connection.
3. Drag a disconnected profile onto another folder and review the move, or change **Folder** in **Edit profile**. Only the local catalogue changes. No session starts automatically.

![Creating the Sites/London folder](../docs/guide/preview6/folder.png)

![RDP and SSH connections grouped under London before sign-in](../docs/guide/preview6/overview.png)

## Find a connection

Windows search matches every word across the folder, name, protocol, endpoint and production marker. Try **ssh london 22**. The current filter still applies. Press **Ctrl+F** to select the query, **Esc** in search to clear it or **Enter** to focus the tree. This does not connect.

On Mac the saved menu sorts accounts naturally. Adding an entry from the other pane keeps the selected endpoint, even if its position changes.

## Import a Windows desktop

Choose **Import .rdp** or drop a local .rdp file onto the EXE in File Explorer. Review the host, port, name, folder and production flag. **Save profile** writes the profile. **Cancel** discards it. Import never opens a connection.

Only a direct desktop endpoint is imported. The name comes from the filename. The importer ignores credentials, usernames, display preferences and device mappings. It rejects ambiguous addresses, unsupported gateways, RemoteApp and signed configurations. Choose a regular local file on a fixed disk, up to 256 KiB, in UTF-8 or UTF-16LE. Files in synced folders may need a local copy.

## Connect inside a tab

1. Select a profile or choose **New profile** and enter its name, folder and address. Pick RDP or SSH. A blank port uses 3389 or 22.
2. Choose **Connect**. Check the address and environment. Enter credentials only in the sign-in form. The app never saves the password to your profile.
3. For RDP, use a server name that matches its trusted certificate and an account accepted by the server. IronRDP requires NLA. For a self-signed certificate see [certificate review](#rdp-certificate-review-on-windows). Gateways are unsupported.
4. For SSH, obtain the server’s SHA256 host key fingerprint independently from its administrator. Paste the complete `SHA256:…` value. This version uses password authentication and a fixed 80×24 terminal. It does not use your SSH agent or forwarding.
5. Confirm the destination. Wait for **Live**, then click in the left pane to send input. **Ctrl+Alt+Home** releases input to the local workspace. Use **Disconnect** or close the tab to end the connection. Disconnecting does not log off a Windows desktop.

### Arrange sessions

- Choose **Split view** to compare two tabs. Click the right pane to bring it to the left before typing. Connect each profile separately. Only the active left pane receives input.
- Drag a profile to a pane or tab. Drag tabs to reorder them. Moving a disconnected profile to a folder asks for confirmation.
- **Ctrl+D** toggles a favorite. **Ctrl+Tab** cycles tabs and **Ctrl+W** closes the active tab when input is local.
- The limit is four workers including connections still closing. Leave other tabs open as previews. Closing the application stops all workers.
- `remote-workspace.exe --demo` uses temporary sample profiles and disables connections.

### Limits and local data

The terminal renders text and cursor position without full color or scrollback. RDP scales the desktop into the pane and supports basic scan codes and mouse input. Dynamic resizing, audio, clipboard, drives and USB redirection are unavailable. Test non-US keyboards and shortcuts in a disposable environment. Verify the exact target before connecting.

Profiles, favorites and one previous catalogue are plaintext metadata under `%LOCALAPPDATA%\WindowsRustToolkit\RemoteManager`. Keep secrets out of names and folders. Passwords pass through native edit controls and protocol libraries in memory. Full memory erasure is unverified. No VPN is configured or started.

## macOS adaptation

[Mac client milestones and read-only preflight](../docs/REMOTE-MANAGER-MACOS.md). [Developer kit and native checks](macos/README.md). The Windows executable runs on Windows only.

## Build and test the embedded client

Use the Windows MSVC toolchain and Python from the repository root. The embedded workspace uses a separate lockfile and the lab's integrity-checked dependency preparation. Keep generated dependencies out of source control.

```powershell
python -B remote/experiments/connector-check/prepare.py
$manifest = "remote/embedded/Cargo.toml"
cargo build --release --locked --manifest-path $manifest
cargo test --release --locked --manifest-path $manifest
cargo clippy --release --locked --manifest-path $manifest --all-targets -- -D warnings
$targetDir = (cargo metadata --manifest-path $manifest --no-deps --format-version 1 | ConvertFrom-Json).target_directory
$exe = Join-Path $targetDir 'release/remote-workspace.exe'
python -B remote/lab/test-gui.py $exe
$test = cargo test --release --locked --manifest-path $manifest --no-run --message-format=json | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.profile.test -and $_.executable } | Select-Object -First 1
python -B remote/lab/test-embedded.py $exe $test.executable
```

The last test launches the test-only echo fixture twice on ephemeral loopback ports and a local RDP negotiation fixture. The servers cannot execute commands. The harness confirms only its own synthetic destinations. Keep the test executable out of release packages.

## RDP certificate review on Windows

1. Enter the server's full DNS name. The first confirmation starts the connection. Windows checks the certificate automatically.
2. If **Review RDP certificate** appears, check the requested server, subject, DNS names, issuer and validity. Compare both lines of the SHA-256 fingerprint with the server administrator's copy over a separate trusted channel.
3. Choose **Yes** only for an exact, independently confirmed match. **No** is the default. Approval expires after 30 seconds. Reconnect if you need more time. Approval applies only to this handshake and never installs or remembers a certificate.
4. If blocked, read **Last session**. Correct name mismatches, renew expired certificates or ask IT to fix the chain. Microsoft Remote Desktop may allow exceptions that this client blocks.

Only an unknown issuer on a self-issued leaf can qualify for approval. Windows must validate the connection again using that leaf as a temporary trust anchor. NLA remains required.

Windows CI runs remote/lab/test-rdp-certificate.py with OpenSSL on PATH. The synthetic loopback peer verifies refusal, the first CredSSP request after approval and a blocked hostname mismatch. It does not complete a Windows logon.

## Try the Windows experiments

1. Open an RDP profile. In the sign-in dialog, click **Acceleration** or focus the button and press **Space**. Each press advances one setting.
2. Choose **Auto GPU** for general graphics testing. Leave **Transport** on **Auto**. For motion testing choose **1080p**, **32 bit** and **60 FPS**.
3. Connect only to an authorized server. Verify any certificate warning independently. Switch to **Advanced** to check the active renderer and transport.
4. To test adaptive resolution, choose **Direct GPU** and **Auto size** before connecting. The client requests resolution changes based on traffic and latency when the server supports Display Control. Dragging the window scales the local view. If the server uses unsupported graphics operations, reconnect with **Auto GPU**. For transport problems try **TCP**, then **Classic**.

| Acceleration | Behavior |
|---|---|
| Classic | Default without environment overrides. Uses classic RDP bitmaps. |
| Auto GPU | Requests 32-bit graphics. Uses hardware AVC420 and GPU color conversion when supported. Retains CPU composition for mixed updates. |
| Direct GPU | Experimental single-desktop mode. Supports planar YUV output for newer graphics negotiation. The direct texture path needs eligible AVC420 content. After the first full picture, partial updates preserve untouched pixels. Supported desktop resets and surface replacements keep the session open. Incompatible sessions can stay on the compatibility path. Supported drawing commands and recoverable color conversion failures switch to compatibility rendering. A complete eligible picture can restore Direct GPU. A temporary device or decoder failure can recover in place. Invalid data, persistent hardware failure or missing reference pictures can still interrupt display. |

Transport **Auto** offers reliable UDP with the graphics channel. **TCP** disables the offer. **UDP** also allows negotiation with a resize-only channel. Initial login still uses TCP. The server decides whether to move channels. Selecting 16-bit or 24-bit color returns acceleration to Classic.

Existing PowerShell defaults still work. Set `WRT_RDP_GFX=1` and `WRT_RDP_GPU_COLOR=1` for Auto GPU with color conversion. `WRT_RDP_UDP` accepts `auto`, `0` for TCP or `1` to request UDP. Direct GPU requires an explicit selection in the dialog.

## Reading performance diagnostics

Switch from **Easy** to **Advanced** in the connected window. Each pane has its own counters. Widen the pane for the full labels. No logging is required.

| What to watch | How to interpret it |
|---|---|
| FPS drawn / cap | Fresh client draws per second and the current ceiling. A static desktop can fall to zero. These counts cannot measure the physical display. |
| Queued / last queue | Updates delivered per second and the most recent wait from enqueue to drawing. A growing delay can indicate local rendering pressure. |
| AVC / Direct | Successful video pictures and completed direct textures. AVC444 uses the compatibility compositor, so Direct can stay at zero while AVC rises. |
| Restarts / Failures | Decoder replacements and unsuccessful submissions. After a restart, check that the picture moves again and failures stop rising. |
| TCP kb/s and RTT | Only the TCP connection. A graphics channel using UDP can stay busy while TCP looks idle. |

**Trying AVC on a lab server?** Select **Direct GPU** with **32 bit** and **Transport · Auto**. Classic stays the default. Your server controls codec selection. The [Alpha 16 lab report](../docs/REMOTE-ALPHA16.md) explains the server settings, test limits and recovery behavior.

| Advanced label | What it confirms |
|---|---|
| Direct GPU | The session provided a GPU texture to the pane. |
| Direct2D fallback or GDI fallback | The pane is drawing a copy of the texture. It can retry direct presentation after two seconds. |
| Direct2D or GDI | The pane is drawing a desktop assembled in system memory. |
| Display unavailable | The pane cannot read the current texture. Wait for a fresh frame before typing. If it persists, reconnect using Classic. |
| EGFX | The server reset the graphics pipeline. Software codecs remain available when the GPU decoder cannot start. |
| + UDP | A dynamic channel uses UDP. This can be a control channel. |
| GFX/UDP | The session processed graphics-channel payload bytes over reliable UDP. |
| AVC | The native decoder returned at least one AVC picture. |

The labels summarize the session. Seeing both AVC and GFX/UDP does not prove that a particular picture used both paths. Network rate and round-trip time still cover only TCP.

For optional local diagnostics, set **WRT_RDP_METRICS** to **1** in the same PowerShell window before starting the app. Look in **%TEMP%** for **wrt-motion-PID-INDEX.csv**. [Column definitions and limitations](../docs/REMOTE-ALPHA9.md#local-motion-counters).


## If the display stops updating

1. Pause keyboard and mouse input. The remote session may still accept commands while the pane is blank.
2. Leave the tab open. The client tries to rebuild the video decoder and replace lost graphics resources. If the desktop was lost, it requests a redraw when the server supports it.
3. Wait for a complete picture before resuming work. If the server never supplies one, check for unsaved remote work before reconnecting with **Classic**.

Recovery is automatic. After losing its reference pictures, a compatible RDP graphics 10.3–10.7 session can renegotiate graphics up to twice per pipeline. This can interrupt drawing briefly. It uses a short in-memory history of compressed video, limited to 120 pictures or 8 MiB per decoder. No recording is written to disk. See the [hardware tests and limits](../docs/REMOTE-ALPHA16.md).

## Adaptive display on Windows (Alpha 16)

Display and transport settings apply to this connection only.


| Control | Automatic | Manual |
|---|---|---|
| Desktop | Starts at 1080p. Requests 720p, 900p or 1080p as conditions change on servers supporting RDP Display Control. | 720p, 900p, 1080p, 1440p at 150%, 4K at 200% |
| Color | Requests 32-bit, or 16-bit with manually selected 720p in Classic. | 16, 24 or 32 bits at connection time. The server negotiates the actual depth. |
| FPS | Starts at 30 and adapts between 15, 24, 30 and 60. | Choose a local presentation cap of 15, 24, 30 or 60. |

For remote administration on a slow link try 720p, 16 bit and 15 FPS. For stable window placement choose a fixed resolution and leave FPS automatic. For a high-density monitor try 1440p first. The server may limit scaling. Higher resolutions increase local frame memory and copying.

Advanced view shows the desktop dimensions, FPS cap and last sampled inbound TCP rate and round-trip time on frame updates. The cap describes local presentation. Changing it alone does not throttle the server. A smaller negotiated desktop can reduce transmitted data. The Windows client requests RDP 6.1 bulk compression over TCP with TLS and NLA. The server may still send uncompressed data. Highly repetitive graphics benefit more than already compressed content.

The client samples the session socket about once per second without external probes. Three consecutive samples with at least three missed frame submissions per sample or active traffic with elevated RTT (180 ms or double the recent minimum with at least 50 ms added delay) lower the target one step. Eight consecutive samples at or above 16 kb/s and at most 80 ms RTT raise it. These initial thresholds need field tuning. Traffic measures demand, so low traffic alone never triggers a downgrade. If statistics are unavailable the current target stays in place. Resize requests are spaced at least 15 seconds apart. An unacknowledged resize disables further requests for that session.

Validate on an isolated server with a moving workload. Compare fixed and automatic modes under added latency, then remove the delay. Check the Advanced readout, pointer alignment after resizing, sign-in stability and input isolation in split view. Color changes require reconnecting. The macOS preview remains SSH-only.
