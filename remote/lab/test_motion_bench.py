"""Run with python -B remote/lab/test_motion_bench.py."""
from io import StringIO
import unittest

from motion_bench import HEADER, draws, samples, visible


class MotionTests(unittest.TestCase):
    sample = "WRT SAMPLE demo 320,209 668x375 ms=15014 samples=815 valid=815 changes=36"

    def test_scanline(self):
        report = samples(["notes", self.sample + " median_ms=16.49"])
        self.assertEqual(report["trials"][0]["sample_hz"], 54.28)
        self.assertEqual(report["trials"][0]["changes_per_s"], 2.4)

    def test_reject_incomparable_trials(self):
        for bad in ("WRT SAMPLE demo no motion", self.sample.replace("668", "667"),
                    self.sample.replace("valid=815", "valid=810"), "notes"):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                samples([self.sample, bad] if bad != "notes" else [bad])

    def test_weight_by_time_and_draw_count(self):
        rows = "1000,6,5,20,30,60,true,true,35,1\n3000,16,15,40,90,60,true,true,90,2\n"
        for prefix in ("", HEADER + "\n"):
            self.assertEqual(draws(StringIO(prefix + rows)),
                             dict(reported_ms=4000, queued=22, drawn=20, draws_per_s=5,
                                  mean_queue_us=35, peak_queue_us=90))

    def test_invalid_metrics(self):
        for row in (HEADER, "1,2", "0,1,1,1,1,60,true,true,0,0",
                    "1000,1,1,2,1,60,true,true,0,0"):
            with self.assertRaises(ValueError):
                draws([row])

    def test_frame_id_boundary_stall_skip_and_partial_tail(self):
        rows = [f"{10+i*250000},{v}" for i, v in enumerate([4,4,5,5,8,8,8,8,8,9])]
        report = visible(["timestamp_us,frame_id", *rows])
        self.assertEqual(report["capture_hz"], 4)
        self.assertEqual(report["observed_changes_per_s"], 1.33)
        self.assertEqual(report["full_second_counts"], [2, 0])
        self.assertEqual(report["unobserved_ids"], 2)
        self.assertEqual(report["longest_observed_hold_us"], 1250000)

    def test_60hz_source_sampled_at_120hz(self):
        for stall in (False, True):
            rows = ["timestamp_us,frame_id"]
            for i in range(361):
                frame = i // 2
                if stall and 60 < frame <= 120:
                    frame = 60
                rows.append(f"{round(i * 1_000_000 / 120)},{frame}")
            result = visible(rows)
            self.assertEqual(result["capture_hz"], 120)
            self.assertEqual(result["full_seconds_at_least_60"], 2 if stall else 3)
            self.assertEqual(result["full_second_counts"], [60, 0 if stall else 60, 60])
            self.assertEqual(result["unobserved_ids"], 60 if stall else 0)

    def test_interval_percentile_ignores_clipped_edges(self):
        header = "timestamp_us,frame_id"
        result = visible([header, "0,1", "100,2", "200,2", "250,3",
                          "500000,4", "1000000,4"])
        self.assertEqual(result["p95_change_interval_us"], 499750)
        self.assertEqual(result["full_seconds_at_least_60"], 0)
        self.assertIsNone(visible([header, "0,1", "800000,2", "1100000,2"])
                          ["p95_change_interval_us"])

    def test_invalid_capture(self):
        for end in ("0,2", "500000,0", "1500000,3", "500000,", "500000,2"):
            with self.subTest(end=end), self.assertRaises(ValueError):
                visible(["timestamp_us,frame_id", "0,1", end])


if __name__ == "__main__":
    unittest.main()
