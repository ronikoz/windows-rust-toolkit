# Remote Manager · Mac developer kit

For [Apple Silicon downloads](../../README.md#macos-and-vpn-plans) see the release guide. For the native split-screen app see the [AppKit build and test guide](../../docs/REMOTE-MANAGER-MACOS.md). The original offline kit predates the GUI. Run the checks in a disposable development directory. They create local build artifacts and fetch missing Rust dependencies, including two checksum-verified archives. No elevated permissions or changes to certificate trust are required.

## Offline kit

Extract the complete **Remote-Manager-Mac-Offline-M1.zip** into a fresh local directory. Run **Run Mac Checks.command** or open Terminal there and run `/bin/bash "Run Mac Checks.command"`. This kit includes Cargo sources and both prepared patches. It requires a native Rust installation and Apple command line tools. The bundled launcher does not require Python or install missing tools.

The short `Report.*.txt` records versions, test outcomes and any failed stage. Review that report before sharing it. Keep `Build-log.*` private. The concurrency test uses two independent loopback servers, verifies different payloads and confirms the second session still works after the first closes. It runs without AppKit.

### Reproduce the ZIP from source

Use Python 3.13 and a fresh output path outside the working tree. From the repository root run the following commands. The first two steps require network access for any missing dependencies.

```sh
python3 -B remote/experiments/connector-check/prepare.py
vendor_dir=$(mktemp -d)
cargo vendor --locked --versioned-dirs --manifest-path remote/macos/Cargo.toml "$vendor_dir/vendor"
python3 -B remote/macos/package_offline.py "$vendor_dir/vendor" Remote-Manager-Mac-Offline-M1.zip
```

## Native check from a checkout

Use an Apple toolchain, Rust 1.100.1, Python 3.13 and the Xcode command line tools. From the extracted source root run:

```sh
sh remote/macos/verify.sh
```

A successful run prints the OS and Rust architecture, exercises synthetic profile search, prints a fictional RDP endpoint and runs the protocol tests. The network fixtures listen on loopback only. They do not execute a shell or sign in to your Windows host. The ignored GUI fixture is launched only by the Windows integration harness.

## What is shared

The Mac manifest reuses catalogue validation, search, tree and tab state, and the bounded RDP decoder from the Windows client. The default CLI only processes bundled synthetic profiles or a direct RDP configuration from standard input. It never connects or saves. Avoid piping private files into build logs because the destination address is printed.

The optional `engines` feature compiles the same IronRDP and russh workers and cancellation contract. The worker code is separate from Win32 controls, credential entry and filesystem access. The AppKit client builds the SSH-only feature with secure password entry. File picker and full keyboard coverage are pending. Do not treat a cross-target check as evidence of native execution.

When reporting a test, include macOS version, CPU architecture, Rust host, the failing step and a redacted diagnostic. Remove usernames, paths, server names, fingerprints and authentication data.
