"""Analyze one warmed capture at a time. No desktop or network access.

    python -B motion_bench.py samples results.txt
    python -B motion_bench.py draws session.csv
    python -B motion_bench.py visible capture.csv

samples reads matched WRT SAMPLE summaries. draws accepts the ten-column
WRT_RDP_METRICS export with or without a header. Neither measures visible FPS.
For visible, log timestamp_us,frame_id for every viewport capture, including
duplicates. Use a monotonic clock and a nonwrapping ID incremented per source
paint. Trim warmup first. Missed IDs may reflect capture or delivery loss.
"""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path
import re

HEADER = "elapsed_ms,queued,drawn,mean_us,peak_us,cap,gfx,udp,udp_gfx_bytes,avc_frames"
SAMPLE = re.compile(
    r"WRT SAMPLE ([\w.-]+) (-?\d+,-?\d+ [1-9]\d*x[1-9]\d*) "
    r"ms=(\d+) samples=(\d+) valid=(\d+) changes=(\d+)(?:\s|$)"
)


def samples(lines):
    trials = []
    viewport = None
    for n, line in enumerate(lines, 1):
        if not line.startswith("WRT SAMPLE "):
            continue
        match = SAMPLE.match(line)
        if not match:
            raise ValueError(f"line {n}: incomplete sample or warmup")
        tag, box, *counts = match.groups()
        ms, total, valid, changes = map(int, counts)
        if not ms or valid != total or total < 2 or changes >= total:
            raise ValueError(f"line {n}: invalid or obstructed capture")
        if viewport is not None and box != viewport:
            raise ValueError(f"line {n}: mismatched viewport")
        viewport = box
        trials.append(dict(tag=tag, ms=ms, samples=total, changes=changes,
                           sample_hz=round(total * 1000 / ms, 2),
                           changes_per_s=round(changes * 1000 / ms, 2)))
    if not trials:
        raise ValueError("no WRT SAMPLE rows")
    return dict(viewport=viewport, trials=trials)


def draws(lines):
    elapsed = queued = drawn = latency = peak = 0
    for n, row in enumerate(csv.reader(lines), 1):
        if n == 1 and row == HEADER.split(","):
            continue
        if (len(row) != 10 or any(v not in ("true", "false") for v in row[6:8])
                or not all(v.isdecimal() for v in row[:6] + row[8:])):
            raise ValueError(f"invalid metrics row {n}")
        ms, q, d, mean, high = map(int, row[:5])
        if not ms or not d or d > q or mean > high:
            raise ValueError(f"inconsistent metrics row {n}")
        elapsed += ms
        queued += q
        drawn += d
        latency += mean * d
        peak = max(peak, high)
    if not elapsed:
        raise ValueError("no motion data")
    return dict(reported_ms=elapsed, queued=queued, drawn=drawn,
                draws_per_s=round(drawn * 1000 / elapsed, 2),
                mean_queue_us=round(latency / drawn, 2), peak_queue_us=peak)


def visible(lines):
    rows = csv.reader(lines)
    if next(rows, None) != ["timestamp_us", "frame_id"]:
        raise ValueError("expected timestamp_us,frame_id")
    count = changes = missed = max_gap = longest_hold = 0
    bins = Counter()
    # Exclude both clipped intervals at the edges of the capture.
    intervals = []
    for n, row in enumerate(rows, 2):
        if len(row) != 2 or not all(v.isdecimal() for v in row):
            raise ValueError(f"invalid capture row {n}")
        t, frame = map(int, row)
        if not count:
            start = last_change = t
        else:
            if t <= previous or frame < last_id:
                raise ValueError(f"nonmonotonic capture row {n}")
            if t - previous >= 1_000_000:
                raise ValueError(f"capture gap of at least one second at row {n}")
            max_gap = max(max_gap, t - previous)
            longest_hold = max(longest_hold, t - last_change)
            if frame != last_id:
                # A change exactly at one second closes the first interval.
                bins[(t - start - 1) // 1_000_000] += 1
                if changes:
                    intervals.append(t - last_change)
                changes += 1
                missed += frame - last_id - 1
                last_change = t
        previous, last_id = t, frame
        count += 1
    if not count or previous - start < 1_000_000:
        raise ValueError("need a full second of captures")
    duration = (previous - start) / 1_000_000
    seconds = [bins[i] for i in range((previous - start) // 1_000_000)]
    intervals.sort()
    p95 = intervals[(95 * len(intervals) - 1) // 100] if intervals else None
    return dict(seconds=duration, p95_change_interval_us=p95,
                full_seconds_at_least_60=sum(value >= 60 for value in seconds),
                capture_hz=round((count - 1) / duration, 2),
                observed_changes_per_s=round(changes / duration, 2),
                min_full_second=min(seconds), full_second_counts=seconds,
                unobserved_ids=missed, max_capture_gap_us=max_gap,
                longest_observed_hold_us=longest_hold)


if __name__ == "__main__":
    modes = {"samples": samples, "draws": draws, "visible": visible}
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("mode", choices=modes)
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    try:
        with args.path.open(encoding="utf-8-sig", newline="") as source:
            print(json.dumps(modes[args.mode](source), indent=2))
    except (ValueError, OSError, csv.Error) as error:
        parser.error(str(error))
