#!/usr/bin/env python3
"""Unit tests for triage-gate's change detection (no pods needed): python3 bots/tools/test_triage_gate.py"""
import importlib.util, pathlib, unittest

spec = importlib.util.spec_from_file_location("gate", pathlib.Path(__file__).with_name("triage-gate.py"))
gate = importlib.util.module_from_spec(spec); spec.loader.exec_module(gate)


def c(cls, job, place, n):
    return {"class": cls, "job": job, "place": place, "detail": "d", "bots": [f"b{i}" for i in range(n)]}


class Gate(unittest.TestCase):
    def test_first_run_reports_big_clusters_only(self):
        out = gate.changes({"swarm-0": [c("reach", "Thief", "lumb", 74), c("chat", "Cook", "guild", 2)]}, {}, 3)
        self.assertEqual(len(out), 1); self.assertTrue(out[0].startswith("NEW swarm-0 reach Thief @ lumb: 74"))

    def test_steady_cluster_is_quiet(self):
        pods = {"swarm-0": [c("reach", "Thief", "lumb", 74)]}
        self.assertEqual(gate.changes(pods, {"swarm-0|reach|Thief|lumb": 70}, 3), [])

    def test_growth_needs_both_margin_and_ratio(self):
        k = "swarm-0|reach|Thief|lumb"
        self.assertEqual(gate.changes({"swarm-0": [c("reach", "Thief", "lumb", 5)]}, {k: 3}, 3), [])  # +2 only
        self.assertEqual(gate.changes({"swarm-0": [c("reach", "Thief", "lumb", 80)]}, {k: 70}, 3), [])  # +10, <1.5x
        out = gate.changes({"swarm-0": [c("reach", "Thief", "lumb", 9)]}, {k: 4}, 3)
        self.assertEqual(out, ["GROWING swarm-0 reach Thief @ lumb: 4 -> 9 bots (d)"])

    def test_quiet_window_does_not_renew(self):
        # present, absent for a window, present again: the run in between keeps the key (main() keeps 4 h of keys),
        # so changes() sees it as known and stays quiet
        k = "swarm-0|reach|Thief|lumb"
        self.assertEqual(gate.changes({"swarm-0": [c("reach", "Thief", "lumb", 10)]}, {k: 10}, 3), [])

    def test_pods_are_separate(self):
        out = gate.changes({"swarm-rc-0": [c("reach", "Thief", "lumb", 5)]}, {"swarm-0|reach|Thief|lumb": 5}, 3)
        self.assertEqual(len(out), 1)


def bot(name, status, m=90, job="Fisher", pod="swarm-0"):
    return {"name": name, "job": job, "pod": pod, "status": status, "min": m, "state": "", "site": ""}


class IdleLines(unittest.TestCase):
    def pods(self, n, status="idle-online", job="Fisher"):
        return {"swarm-0": [bot(f"b{i}", status, job=job) for i in range(n)] + [bot("ok", "producing", 0)]}

    def test_rising_count_fires(self):
        prev = {"total": 14, "bots": [f"swarm-0|b{i}" for i in range(14)]}
        out, names = gate.idle_lines(self.pods(22), prev)
        self.assertEqual(out, ["GROWING idle: 14 -> 22 bots unproductive (Fisher 22)"]); self.assertEqual(len(names), 22)

    def test_stable_count_is_quiet(self):
        prev = {"total": 14, "bots": [f"swarm-0|b{i}" for i in range(14)]}
        self.assertEqual(gate.idle_lines(self.pods(14), prev)[0], [])
        # +1 is under max(3, 10%) but the new long-idle bot is its own line
        self.assertIn("NEW idle: 1 bots", gate.idle_lines(self.pods(15), prev)[0][0])

    def test_offline_counts_and_new_long_bot_fires(self):
        pods = {"swarm-wood-0": [bot("Gwen Thatch", "offline", 185, "Woodcutter", "swarm-wood-0")]}
        out, _ = gate.idle_lines(pods, {"total": 0, "bots": []})
        self.assertEqual(len(out), 1); self.assertIn("Gwen Thatch (Woodcutter, swarm-wood-0, offline 185 min)", out[0])
        # known already: quiet
        self.assertEqual(gate.idle_lines(pods, {"total": 1, "bots": ["swarm-wood-0|Gwen Thatch"]})[0], [])

    def test_standing_paused_and_producing_are_not_counted(self):
        pods = {"swarm-0": [bot("q", "standing"), bot("p", "paused"), bot("w", "producing", 0)]}
        self.assertEqual(gate.idle_lines(pods, {"total": 0, "bots": []})[0], [])
        self.assertEqual(gate.idle_lines(pods, None)[0], [])

    def test_first_run_reports_once(self):
        self.assertEqual(gate.idle_lines(self.pods(4), None)[0], ["NEW idle: 4 bots unproductive (Fisher 4)"])


if __name__ == "__main__":
    unittest.main()
