# Resource Viewer · native viewer and CLI

The CLI emits newline-delimited JSON for 1–300 process samples, default two. There is a one-second wait between passes.

~~~powershell
cargo build --release --locked --manifest-path resource/Cargo.toml
cargo test --release --locked --manifest-path resource/Cargo.toml
$exe = './resource/target/release/resource-snapshot.exe'
& $exe 2 | ConvertFrom-Json | ForEach-Object { $_.processes | Where-Object status -eq sampled | Sort-Object cpu_percent -Descending | Select-Object -First 5 }
~~~

If CARGO_TARGET_DIR is set, use its release directory instead.

## Use the native viewer

Build with the command above. Open resource-viewer.exe from the release folder. Each refresh collects two readings about one second apart on a worker thread. It holds a snapshot for inspection until you press F5.

1. Start with **All** to see processes ranked by CPU. Choose **CPU active** or **I/O active** to narrow the list.
2. Open **Process tree** to follow parent links. Roots include processes whose parent cannot be verified. Filtering can hide ancestors. Search **PID:1234** or **Parent:1234** with real numeric IDs. Clear restores the full view.
3. Select a process and compare its transfer rates with the machine-wide physical disk totals. The inspector shows the measurement time in UTC. A dash indicates a missing value. Use **Ticket draft** to prepare local text for review.
4. Drag the inspector divider or use Ctrl+K. If a trusted companion is present you can review a proposed search before launching it. Decline unexpected paths. PIDs can be reused and other local tools may record command lines. The four existing viewers do not launch Resource Viewer.


## Inspect a resource spike

Use two or more samples for rates. Sort by cpu_percent and check the PID and created_filetime together. A missing parent can reflect permissions, termination or a reused ID. Look up the same PID in the same sample before following a parent chain.

- read_bytes_per_sec and write_bytes_per_sec count process I/O, including transfers unrelated to storage. Multiply by io_interval_seconds for bytes over the process-specific measurement interval.
- disk_read_bytes_per_sec and disk_write_bytes_per_sec are system-wide physical disk counters. They can be null during warmup or when the performance counters are unavailable. These totals cannot be assigned to an individual process.
- A sample is a sequence of local observations. Do not infer a process caused a disk spike from timing alone.

See the [validation record](../docs/RESOURCE-VALIDATION.md) for tests and limits.

## Data interpretation

- Each line includes a sample number, logical CPU count, start FILETIME and process rows. FILETIMEs use decimal strings to preserve all 100 ns ticks. PID and creation time together identify a process for this test.
- CPU divides elapsed user plus kernel time by monotonic elapsed time and the number of active logical processors across groups. One fully occupied thread on 24 logical processors contributes about 4.17 percent. Short samples can be noisy. Working set is resident bytes and can include shared pages.
- A single limited-query handle supplies creation time, counters, working set and optional executable basename. The process list can change during enumeration. A process created after enumeration started, an inaccessible process or an exited process can appear as unavailable. Unknown fields remain null. A missing baseline, changed identity, zero elapsed time or decreasing counter produces no_delta. An observed zero is distinct from null.
- Only the preceding sample is retained for deltas. Enumeration fails closed at a full 65,536 PID buffer. There is no elevation, history file, automatic export or remote collection. JSON can reveal process names. Review before sharing.
