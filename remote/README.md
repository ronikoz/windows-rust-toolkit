# Remote Manager

**Windows Alpha 5 · Mac Alpha 5 · Made by Ron Kozach** · [Windows x64](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-windows-x64-unsigned.zip) · [Apple Silicon](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/Remote-Manager-v0.1.0-alpha.5-macos-arm64.zip) · [Mac SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-mac-v0.1.0-alpha.5/SHA256SUMS.txt) · [Windows SHA-256](https://github.com/ronikoz/windows-rust-toolkit/releases/download/remote-windows-v0.1.0-alpha.5/SHA256SUMS.txt)

Use only in an authorized lab. Extract the unsigned Windows archive and run `remote-workspace.exe` as a standard user. On Mac follow the [AppKit guide](../docs/REMOTE-MANAGER-MACOS.md). Desktop login on a separate Windows Server and physical peripheral testing remain open.

Back up your Windows catalogue before saving folders. Older clients may reject the additional folders field.

### Group connections on Windows

1. Choose **New folder** or press **Ctrl+Shift+N**. Enter `Sites/London` to create a nested group. Press **Create folder**. Empty folders persist after restart.
2. Select the folder and choose **New profile**. Enter a name, protocol and destination, then save with **Ctrl+S**. Press **F4** in the editor to pick a folder. A check mark identifies the current folder. **Esc** closes the picker without moving the connection.
3. Drag a disconnected profile onto another folder and review the move, or change **Folder** in **Edit profile**. Only the local catalogue changes. No session starts automatically.

![Creating the Sites/London folder](../docs/guide/remote-folder.png)

![RDP and SSH connections grouped under London before sign-in](../docs/guide/remote-overview.png)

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
