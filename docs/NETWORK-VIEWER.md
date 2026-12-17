# Network Viewer implementation plan

1. Collect four local Windows IP Helper owner PID tables. Preserve numeric addresses and scope, port direction, state and PID. Avoid DNS, probes and process control. Check process creation time before showing an image name.
2. Compare stable rows with Get-NetTCPConnection and Get-NetUDPEndpoint on either side of collection. Treat rapid changes separately. Test ports, missing peers and process attribution before opening a window.
3. Add the native list, exact endpoint filters, ticket draft, keyboard controls and manual refresh. Keep collection on a worker.
4. Test the extracted binaries, audit dependencies, verify independent builds, publish a checksummed Windows x64 prerelease and check the public guide.

## RC1 operator guide

Use [the illustrated walkthrough](../README.md#network-viewer) first. The GUI takes a snapshot at launch and on F5. Free text uses case-insensitive substring matching. Space-separated terms must all match the same row. Prefixes L:, R: and PID: accept exact nonnegative decimal values. Invalid numeric terms match nothing. Clear removes the filter.

| Observation | What it means | Next check |
|---|---|---|
| Listen on 127.0.0.1 or [::1] | Loopback binding | Check the intended address with the application owner |
| Listen on 0.0.0.0 or [::] | Wildcard binding for the listed address family | Check inbound rules and the active profile |
| Established | Windows reported a TCP session at collection time | Compare the peer and PID with the incident details |
| TimeWait | A TCP session is closing out | No process name is inferred |
| UDP Bound | Local UDP endpoint | Verify the application separately. No peer or delivery evidence is available |

## Command line and source build

~~~powershell
cargo build --locked --release --manifest-path network/Cargo.toml
.\network\target\release\network-viewer.exe
.\network\target\release\network-snapshot.exe | ConvertFrom-Json |
    Where-Object { $_.state -eq 'Listen' -and $_.local_port -eq 8443 } |
    Format-Table family,local_address,local_port,pid,process
~~~

The CLI emits one JSON object per row. All rows share captured_unix_ms, the UTC snapshot start in milliseconds since the Unix epoch. Missing peers and unresolved image names are null. Keep output local. No packet payloads, process command lines, executable paths or DNS names are included.

## Collection boundaries

The worker calls [GetExtendedTcpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedtcptable) and [GetExtendedUdpTable](https://learn.microsoft.com/en-us/windows/win32/api/iphlpapi/nf-iphlpapi-getextendedudptable) for IPv4 and IPv6. Four reads are sequential. A failure discards the snapshot. Limits are five attempts per table, 8 MiB per buffer and 65,536 total rows. Refresh can miss short-lived endpoints. Windows TCP Bound-only entries are outside this API comparison.

Process names use query-limited handles. A name is withheld for exited or newly created processes, PID zero, closed and TimeWait rows or failed queries. The creation-time guard reduces PID reuse errors but cannot prove historical ownership. The numeric PID alone cannot identify a service in a shared host. Never infer traffic direction or permission from one row.

Windows documents network-order scope IDs. In local UDP tests unconditional swapping lost 21 stable matches. Where the converted index is invalid and only the raw index resolves locally, the collector uses the raw index. Ambiguous cases retain the documented conversion. Test other Windows builds and nonzero TCP scopes before generalizing.

## Verification on December 17, 2026

Run scripts/test-network.ps1 and scripts/test-network-ui.ps1 with PowerShell 7.5+ after building. The CLI test checks distinct keys present in both Windows reference reads, including family-specific addresses, ports, state and PID. It excludes TCP Bound. Extra rows are checked for protocol, local endpoint and PID against numeric netstat. Duplicate multiplicity and remote details of extra rows are not independently established.

A pre-fix comparison had two rows outside both references and netstat. Their cause is unknown. After scope correction, 1,782 rows covered all 1,655 stable keys. Numeric netstat confirmed 27 extra local endpoints. Get-Process matched 32 readable image names. These are separate samples on one non-elevated PC. The tests report changes between samples rather than treating them as a permanent inventory.
