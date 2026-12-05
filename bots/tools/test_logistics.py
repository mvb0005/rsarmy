#!/usr/bin/env python3
"""Tests for logistics.py (the hand-over SLO) and steward.ledger_events.  python3 bots/tools/test_logistics.py"""
import importlib.util, os, unittest

def load(n):
    spec = importlib.util.spec_from_file_location(n, os.path.join(os.path.dirname(__file__), n + ".py"))
    m = importlib.util.module_from_spec(spec); spec.loader.exec_module(m); return m
L, S = load("logistics"), load("steward")
NOW = 1_800_000_000

def ev(tag, e, t, why="", **x): return {"t": t, "ev": e, "tag": tag, "from": "A", "to": "B", "obj": 536, "n": 1, "why": why, **x}

class T(unittest.TestCase):
    def test_done_within_slo(self):
        r = L.classify([ev("t1", "start", NOW - 800), ev("t1", "done", NOW - 700, "gave 1")], [{"ev": "issued", "at": NOW - 900, "t": NOW - 900}], NOW)
        self.assertEqual((r["class"], r["latency"], r["within"]), ("ok", 200, True))

    def test_nothing_to_give_is_not_a_success(self):
        r = L.classify([ev("t", "start", NOW - 50), ev("t", "done", NOW - 40, "nothing to give: pack + bank hold 0 < 1"), ev("t", "dropped_done", NOW - 39)], [], NOW)
        self.assertEqual(r["class"], "empty")

    def test_dropped_done_is_success_and_refused_is_excluded(self):
        self.assertEqual(L.classify([ev("t", "start", NOW - 50), ev("t", "dropped_done", NOW - 40)], [], NOW)["class"], "ok")
        res = {"a": L.classify([ev("a", "refused", NOW - 5)], [], NOW), "b": L.classify([ev("b", "start", NOW - 300), ev("b", "done", NOW - 200, "x")], [], NOW)}
        for k in res: res[k]["entry"] = k
        s = L.summarize(res)
        self.assertEqual((s["counted"], s["ok"], s["success_rate"]), (1, 1, 1.0))

    def test_stuck_abandoned_expired(self):
        led = [{"ev": "issued", "at": NOW - 3600, "t": NOW - 3600}]
        self.assertEqual(L.classify([], led, NOW)["class"], "stuck")
        self.assertEqual(L.classify([], [{"ev": "issued", "at": NOW - 60, "t": NOW - 60}], NOW)["class"], "pending")
        self.assertEqual(L.classify([ev("t", "abandoned", NOW - 10)], led, NOW)["class"], "abandoned")
        self.assertEqual(L.classify([], led + [{"ev": "expired", "t": NOW - 5}], NOW)["class"], "expired")

    def test_talisman_tag_carries_its_issue_time(self):
        r = L.classify([ev("stw-tal-ranger-%d-0" % (NOW - 600), "done", NOW - 100, "gave 1")], [], NOW)
        self.assertEqual(r["latency"], 500)

    def test_legacy_parse(self):
        lines = ["2026-12-02T10:00:00.1Z [rcarmy] Ada: HANDOVER Ada → Bob 557 x405 at edgeville: giver starts",
                 "2026-12-02T10:00:09.1Z [rcarmy] Ada: HANDOVER Ada → Bob 557 x405: done, nothing to give: pack + bank hold 0 < 405"]
        e = L.legacy_attempts(L.parse_legacy(lines, "p"))
        self.assertEqual([x["ev"] for x in e], ["start", "done"])
        self.assertEqual(L.classify([x for x in e], [], 10**10)["class"], "empty")

    def test_ledger_events_only_new_issues_and_the_runs_outcomes(self):
        it = lambda tag, at: {"from": "G", "to": "Tuff", "items": [{"item": "big_bones", "n": 5}], "tag": tag, "at": at, "pod": "swarm"}
        rec = {"house": "iron-oath", "now": 100, "issued": [it("old", 40), it("new", 100)], "settled": [{**it("s", 10), "rise": 5}], "expired": [it("x", 1)], "dropped": []}
        got = [(x["ev"], x["tag"]) for x in S.ledger_events(rec)]
        self.assertEqual(sorted(got), [("expired", "x"), ("issued", "new"), ("settled", "s")])

if __name__ == "__main__": unittest.main()
