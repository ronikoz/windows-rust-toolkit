# Firewall Viewer

Made by **Ron Kozach**. An unsigned Windows x64 release candidate for IT staff. It answers which profile is active, what defaults Windows reports and which rules mention a specific program, service or port. It cannot tell you whether a specific packet reached its destination.

[Operator guide](START-HERE.txt) · [Validation record](../docs/IMPLEMENTATION-STATUS.md)

[Download the portable RC2 ZIP](https://github.com/ronikoz/windows-rust-toolkit/releases/download/firewall-v0.1.0-rc.2/Firewall-Viewer-v0.1.0-rc.2-windows-x64-unsigned.zip) · [Follow the illustrated guide](../README.md)

![Synthetic Atlas rules filtered to TCP port 8443](../docs/guide/port.png)

## Build and test

Run from the repository root on Windows with stable Rust MSVC and PowerShell 7.5+. The two products share the Win32 window loop, virtual table, theme primitives and asInvoker manifest. Build from the repository tree. The firewall package has its own lockfile. The example reader uses serde_json for validation only.

```powershell
cargo build --manifest-path firewall/Cargo.toml --release --locked --bins --example check
cargo test --manifest-path firewall/Cargo.toml --release --locked
cargo clippy --manifest-path firewall/Cargo.toml --release --locked --all-targets -- -D warnings
.\firewall\test-policy.ps1
.\firewall\test-ui.ps1
.\firewall\target\release\firewall-viewer.exe
```

The defaults assume Cargo's normal target directory. For an external target directory pass -Exe to test-policy.ps1 for the check executable and -Exe and -Reader to test-ui.ps1 for the GUI and check executable. The example prints sensitive local rule metadata to stdout. Keep test data local.

For a portable unsigned preview, populate the Cargo cache first. Run the following with Python 3.11+ and choose a new destination.

```powershell
python firewall/package-preview.py "$HOME\Downloads\Firewall-Viewer-preview.zip"
```

The packager validates cached Windows dependency archives, embeds third-party notices, adds operator instructions and verifies the ZIP. It can package uncommitted local work. For a tagged release follow the [clean release process](../docs/RELEASE.md) and use --release to include revision metadata.

## Coverage

The worker calls INetFwPolicy2 locally and enumerates INetFwRule objects. Search uses cached Unicode lowercase strings. The explicit port filter accepts numeric entries and inclusive TCP/UDP ranges on either side. It excludes named ports and wildcard rules. Direction and action views include disabled rules. The app does not inspect live connections, send probes, identify the governing GPO or evaluate all Windows Filtering Platform conditions.

The rules collection can differ from ActiveStore. The comparison excludes Dynamic entries and compares counts of identical field tuples, preserving duplicates. The port comparison normalizes Any, RPC endpoint mapper, IPHTTPS and PlayToDiscovery synonyms. Display names are reported separately because a resource reference and its localized text can differ. The comparison cannot prove one-to-one identity.

Refresh replaces the snapshot. The reader checks 50,000 rows, approximately 64 MiB of rule and search data and 30 seconds between rule reads. A 40-second UI timeout prevents further retries until restart. It cannot interrupt an in-flight COM call. Count changes and limits mark the snapshot partial. Same-count policy edits may escape detection. No persistent index, remote API, service, driver, firewall writes or GPU compute path is required.
