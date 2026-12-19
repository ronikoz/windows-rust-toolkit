# Try a development build

[Published downloads](../README.md#download-for-windows-x64) · [Report a bug](https://github.com/ronikoz/windows-rust-toolkit/issues/new?template=bug.md)

Use a lab machine. Sign in to GitHub, follow the workflow link, choose a **successful main run**, then scroll to **Artifacts**. Avoid pull-request builds. Check the commit before extracting. Artifacts expire after 14 days. If none are available, use the published downloads or build from source.

| Platform | Workflow | Artifact | Launch |
|---|---|---|---|
| Windows x64 | [Windows verification](https://github.com/ronikoz/windows-rust-toolkit/actions/workflows/windows.yml?query=branch%3Amain) | Windows-Viewers-x64-preview | Expand the inner toolkit.zip and keep the four viewers together |
| Windows x64 | [Windows verification](https://github.com/ronikoz/windows-rust-toolkit/actions/workflows/windows.yml?query=branch%3Amain) | Remote-Manager-Windows-x64-preview | Extract and open `remote-workspace.exe` |
| Apple Silicon | [Native Remote Manager](https://github.com/ronikoz/windows-rust-toolkit/actions/workflows/mac.yml?query=branch%3Amain) | Remote-Manager-macOS | Expand the inner ZIP on a Mac and open Remote Manager.app |

Windows previews are unsigned. The Mac build is ad hoc signed and unnotarized. Keep operating system protections enabled. Resource Viewer remains a local prototype.

## Remote Manager on Windows

![First launch with three ways to add a connection](guide/remote-start.png)

1. Choose a desktop or terminal. **Ctrl+I** imports a direct RDP configuration for review. Enter a recognizable name, folder and host. Mark production machines explicitly. Save with **Ctrl+S**. No session starts at this point.
2. Use **Ctrl+K** to search, **Ctrl+D** for favorites and **Show all profiles** to clear an empty search. Check the full destination in the profile before continuing. When a long name is clipped, open **Edit profile** to review it.
3. Choose **Connect**. Verify the target and environment. SSH requires an independently verified fingerprint. RDP requires a trusted matching certificate and NLA. Do not put credentials in profile names.
4. Open another tab and choose **Split view**. Each login is separate. Only the left session accepts remote input. Release it with **Ctrl+Alt+Home** before pressing **F6** to swap sides. Confirm **Live · Input** before typing. Disconnect both sessions before leaving.

## Remote Manager on Mac

![Two independent login forms with separate host key checks](guide/remote-mac-login.png)

Enter the account, password and independently verified SSH fingerprint separately for each server. **⌘1** and **⌘2** switch panes. Confirm **Keyboard active** before typing. The [Mac guide](REMOTE-MANAGER-MACOS.md) explains the native test and limitations.

## Windows viewers

Follow the [illustrated investigation](WALKTHROUGH.md). In the redesigned Network and Service viewers, the toolbar adapts to window width. Use Enter and Escape to move between results and details. Check the event count as you filter Event Viewer. Compare firewall profiles before reviewing matching rules.

For feedback, report the commit, OS, display scale, window width and the exact action that caused the problem. Use fictional examples.
