#!/usr/bin/env python3
"""Unit tests for desk-stats (fixture file, no pods): python3 bots/tools/test_desk_stats.py"""
import importlib.util, json, os, pathlib, tempfile, unittest

os.environ["RSARMY_LOCAL"] = "1"  # the tool dispatches into pods at import otherwise
spec = importlib.util.spec_from_file_location("ds", pathlib.Path(__file__).with_name("desk-stats.py"))
ds = importlib.util.module_from_spec(spec); spec.loader.exec_module(ds)

NOW = 1_800_000_000


def rec(ago, desk="Quartermaster", op="Ann", outcome="ok", items=10, total=8, confirm=4, queue=2, partner="p"):
    return {"t": NOW - ago, "desk": desk, "operator": op, "partner": partner, "outcome": outcome, "items": items,
            "ticks": {"answer": 1, "open": 2, "confirm": confirm, "done": 1, "total": total}, "queue": queue, "reason": ""}


def fixture():
    r = [rec(60 * i, total=6 + i % 3) for i in range(1, 11)]                       # 10 recent ok by Ann
    r += [rec(120, outcome="timeout", total=None, queue=None), rec(300, outcome="watchdog", total=None)]
    r += [rec(7200 + 60 * i, op="Bob", total=12) for i in range(5)]                  # 2 h ago, Bob
    r += [rec(90000, op="Old")]                                                       # outside 24 h
    r += [rec(30, desk="Smelter", op="Cy", total=20, confirm=3)]
    return r


class Stats(unittest.TestCase):
    def setUp(self):
        self.d = ds.compute(fixture(), NOW)

    def test_desks_and_operator(self):
        self.assertEqual(list(self.d), ["Quartermaster", "Smelter"])
        self.assertEqual(self.d["Quartermaster"]["operator"], "Ann")  # latest record, not the most frequent

    def test_one_hour_window(self):
        w = self.d["Quartermaster"]["1h"]
        self.assertEqual((w["n"], w["trades_per_h"], w["items_per_h"]), (12, 12.0, 120.0))
        self.assertEqual(w["ok_pct"], 83.3); self.assertEqual(w["failures"], {"timeout": 1, "watchdog": 1})
        self.assertEqual(w["total_median"], 7); self.assertEqual(w["total_p90"], 8)
        self.assertEqual(w["slowest_phase"], "confirm"); self.assertEqual(w["queue_median"], 2)

    def test_day_window_includes_older_but_not_expired(self):
        w = self.d["Quartermaster"]["24h"]
        self.assertEqual(w["n"], 17); self.assertEqual(w["trades_per_h"], 0.7)
        self.assertNotIn("Old", self.d["Quartermaster"]["operators"])

    def test_split_by_operator(self):
        ops = self.d["Quartermaster"]["operators"]
        self.assertEqual(set(ops), {"Ann", "Bob"})
        self.assertEqual(ops["Bob"]["1h"]["n"], 0); self.assertEqual(ops["Bob"]["24h"]["total_median"], 12)

    def test_line(self):
        self.assertEqual(ds.line(self.d["Smelter"]["1h"]), "1 trades · 100% ok · median 20t p90 20t (confirm slowest) · queue 2")
        self.assertEqual(ds.line(self.d["Quartermaster"]["operators"]["Bob"]["1h"]), "no trades")

    def test_empty_and_bad_lines(self):
        self.assertEqual(ds.compute([], NOW), {})
        self.assertEqual(ds.compute([{"t": "x"}, {"desk": "d"}, None], NOW), {})

    def test_cli_json_from_file(self):
        with tempfile.NamedTemporaryFile("w", suffix=".jsonl", delete=False) as f:
            f.write("\n".join(json.dumps(r) for r in fixture()) + "\nnot json\n")
        try:
            out = ds.load(f.name)
            self.assertEqual(len(out), len(fixture()))
            doc = {"pod": "x", "now": NOW, "windows": ds.WINDOWS, "desks": ds.compute(out, NOW)}
            self.assertIn("Quartermaster", ds.table(doc))
        finally: os.unlink(f.name)


if __name__ == "__main__":
    unittest.main()
