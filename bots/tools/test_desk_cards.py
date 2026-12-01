#!/usr/bin/env python3
"""Unit tests for desk-cards (card text, operator change, apply order; no pods, no board): python3 bots/tools/test_desk_cards.py"""
import importlib.util, json, os, pathlib, sys, unittest

os.environ["RSARMY_LOCAL"] = "1"
here = pathlib.Path(__file__).parent
sys.path.insert(0, str(here))


def load(name, file):
    s = importlib.util.spec_from_file_location(name, here / file)
    m = importlib.util.module_from_spec(s); sys.modules[name] = m; s.loader.exec_module(m); return m


ds = load("ds", "desk-stats.py")
dc = load("dc", "desk-cards.py")
NOW = 1_800_000_000


def recs():
    r = []
    for i in range(1, 13):
        r.append({"t": NOW - 60 * i, "desk": "Quartermaster", "operator": "Ann", "partner": "p", "outcome": "ok" if i > 1 else "timeout",
                  "items": 10, "ticks": {"answer": 1, "open": 2, "confirm": 4, "done": 1, "total": 7 + i % 3}, "queue": 3, "reason": ""})
    r.append({"t": NOW - 5000, "desk": "Quartermaster", "operator": "Bob", "partner": "p", "outcome": "ok", "items": 5,
              "ticks": {"answer": 1, "open": 1, "confirm": 2, "done": 1, "total": 5}, "queue": 1, "reason": ""})
    return r


def stats():
    return {"rc": ds.compute(recs(), NOW)}


class Cards(unittest.TestCase):
    def test_card_text(self):
        d = stats()["rc"]["Quartermaster"]
        t = dc.card_text("rc", "Quartermaster", d)
        self.assertIn("Operator: [b]Ann[/b]", t)
        self.assertIn("1 h: 12 trades · 91.7% ok · median 8t (confirm slowest) · queue 3", t)
        self.assertIn("24 h: 13 trades", t)
        self.assertIn("Failures: 1 h timeout 1; 24 h timeout 1", t)
        self.assertIn("Earlier operators, 24 h: Bob: 1 trades", t)

    def test_no_failures_and_idle(self):
        self.assertEqual(dc.fails({"failures": {}}), "none"); self.assertEqual(dc.fmt({"n": 0}), "no trades")

    def test_ids(self):
        self.assertEqual(dc.thread_id("rc", "Quartermaster"), "desk-rc-quartermaster")
        self.assertEqual(dc.thread_id("swarm", "Falador West!"), "desk-swarm-falador-west")
        self.assertEqual((dc.pod_short("swarm-rc-0"), dc.pod_short("swarm-0")), ("rc", "swarm"))

    def test_parse_podrun_output(self):
        doc = json.dumps({"pod": "swarm-rc-0", "desks": {"D": {"operator": "A"}}})
        out = dc.parse_stats(f"===== swarm-rc-0\n{doc}\n===== swarm-rc-0: 2 s\n===== swarm-wood-0: TIMEOUT after 170 s\n")
        self.assertEqual(out, {"rc": {"D": {"operator": "A"}}})

    def test_operator_change(self):
        self.assertIsNone(dc.operator_change({}, "t", "Ann"))                                  # first sight: no post
        self.assertIsNone(dc.operator_change({"operators": {"t": "Ann"}}, "t", "Ann"))
        self.assertEqual(dc.operator_change({"operators": {"t": "Bob"}}, "t", "Ann"), ("Bob", "Ann"))


class Apply(unittest.TestCase):
    def run_apply(self, bstate, state):
        calls = []
        st = dc.apply(dc.plan(stats(), state), bstate, state, api=lambda route, body=None: calls.append((route, body)) or {})
        return calls, st

    def test_first_run_creates_board_thread_card_no_post(self):
        calls, st = self.run_apply({"boards": [], "threads": []}, {})
        self.assertEqual([c[0] for c in calls], ["import", "thread", "card"])
        self.assertTrue(calls[1][1]["sticky"]); self.assertEqual(calls[1][1]["id"], "desk-rc-quartermaster")
        self.assertEqual(st["operators"], {"desk-rc-quartermaster": "Ann"})

    def test_operator_change_posts_then_cards_and_unchanged_is_quiet(self):
        b = {"boards": [{"id": "desks"}], "threads": [{"id": "desk-rc-quartermaster"}]}
        calls, st = self.run_apply(b, {"operators": {"desk-rc-quartermaster": "Bob"}})
        self.assertEqual([c[0] for c in calls], ["post", "card"])
        self.assertEqual(calls[0][1]["body"], "Ann takes over from Bob.")
        calls2, _ = self.run_apply(b, st)
        self.assertEqual(calls2, [])  # same operator, same card: nothing written


if __name__ == "__main__":
    unittest.main()
