"""Trace integrity checks, independent of the Windows GPU."""
import unittest

from trace_dx12 import parse, summarize


def fixture():
    rows = [["gpu", "Dx12", "example"], ["desktop", "true"], ["input_hz", "60"]]
    for index in range(150):
        phase = "warmup" if index < 60 else "idle"
        rows.append(["frame", phase, "20"])
        rows.append(["trace", str(index), phase, "20", "1", "1", "1", "1", "1",
                     "1", "12", "1", "1", "4", "12000"])
        rows.append(["detail", str(index), *(["0.1"] * 8)])
    return rows + [["done"]]


class TraceTests(unittest.TestCase):
    def test_overlap(self):
        records = parse(fixture(), True)
        self.assertEqual(records[0]["cpu_work"], 4)
        warmup, idle = list(summarize(records))
        self.assertEqual(warmup["frames"], 60)
        self.assertEqual(idle["fps"], 50)
        self.assertEqual(idle["present_pct"], 60)
        self.assertEqual(idle["gpu_p50"], 4)
        self.assertEqual(idle["upload_other_p50"], .2)

    def test_overlapping_upload_stages(self):
        rows = fixture()
        rows[5][-1] = "2"
        with self.assertRaises(ValueError):
            parse(rows, True)

    def test_incomplete(self):
        rows = fixture()
        rows.pop(4)
        with self.assertRaises(ValueError):
            parse(rows, True)

    def test_bad_measurements(self):
        for index, value in [(1, "42"), (2, "zoom"), (3, "21"), (4, "-1"), (-2, "nan")]:
            with self.subTest(index=index):
                rows = fixture()
                rows[4][index] = value
                with self.assertRaises(ValueError):
                    parse(rows, True)

    def test_no_timestamps(self):
        rows = fixture()
        for row in rows:
            if row[0] == "trace":
                row[-2] = "0"
        with self.assertRaises(ValueError):
            parse(rows, True)


if __name__ == "__main__":
    unittest.main()
