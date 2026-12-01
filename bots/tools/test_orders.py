#!/usr/bin/env python3
"""Tests for orders.py (order coverage) and liverec.py (the live steward records).  python3 bots/tools/test_orders.py"""
import importlib.util, json, os, sys, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import orders, liverec   # noqa: E402

GREEN, CH, OATH = "greenwardens", "falador-charter", "iron-oath"
MITH = ["mithril_falador_underground", "mithril_lumbridge_swamp"]


def bot(acct, house, job, site=None):
    return {"spec": {"account": acct, "job": job, "site": site}, "metadata": {"labels": {"rsarmy.dev/faction": house}}, "status": {"job": job, "owner": "swarm-0"}}


def entry(name, job, site, lv, online=True):
    return {"name": name, "job": job, "site": site, "online": online, "levels": lv}   # wc fish mine cook thieve smith


def state(*es, duel=()):
    return {"fleet": {"bots": list(es)}, "duel": {"bots": list(duel)}}


BOTS = [bot("D1", CH, "Digger", "mithril_lumbridge_swamp"), bot("D2", CH, "Digger", "mithril_falador_underground"),
        bot("D3", CH, "Digger", "iron_zoo"), bot("D4", CH, "Digger", "mithril_lumbridge_swamp"),
        bot("W1", GREEN, "Woodcutter", "trees_willow"), bot("S1", OATH, "Duelist"), bot("S2", OATH, "Duelist")]
STATES = {"swarm": state(entry("D1", "Digger", "mithril_lumbridge_swamp", [1, 1, 60, 1, 1, 1]),
                         entry("D2", "Digger", "mithril_falador_underground", [1, 1, 62, 1, 1, 1]),
                         entry("D3", "Digger", "iron_zoo", [1, 1, 70, 1, 1, 1]),
                         entry("D4", "Digger", "mithril_lumbridge_swamp", [1, 1, 50, 1, 1, 1]),   # under the gate: not serving
                         entry("W1", "Woodcutter", "trees_willow", [80, 1, 1, 1, 1, 1])),
          "swarm-wood": state(entry("D1", "Digger", None, [9, 9, 9, 9, 9, 9], online=False)),    # another pod's offline copy never wins
          "swarm-rc": state(duel=[{"name": "S1", "att": 69, "pray": 60000}, {"name": "S2", "att": 40, "pray": 100}])}


def rec(*reqs): return {"requests": list(reqs), "now": 1000}


class Coverage(unittest.TestCase):
    def one(self, house, req, bots=BOTS, states=STATES):
        d = orders.coverage({house: rec(req)}, bots, states)
        return d["orders"][0], d["totals"]

    def test_serving_needs_job_site_and_level(self):
        x, t = self.one(CH, {"type": "job", "item": "mithril_ore", "job": "Digger", "bots": 4, "site": "the mithril rocks", "skill": "mine",
                             "level": 55, "best": 70, "site_key": MITH})
        self.assertEqual((x["requested"], x["qualified"], x["serving"]), (4, 3, 2))       # D1, D2 serve; D3 qualified but at iron; D4 under 55
        self.assertEqual(x["serving_bots"], ["D1", "D2"])
        self.assertEqual(x["reasons"], {"actionable": 1, "no-bot": 1})                     # D3 could be dealt; nobody else qualifies
        self.assertEqual(t["coverage"], 0.5)

    def test_no_site_names_the_branch(self):
        x, t = self.one(GREEN, {"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 6, "site": "the maples", "skill": "wc", "level": 45, "site_key": None})
        self.assertEqual((x["serving"], x["reasons"]), (0, {"no-site": 6}))
        self.assertIn("site/behaviour on branch wood-bows", x["detail"]); self.assertEqual(t["coverage"], 0)

    def test_other_systems_are_not_dealt(self):
        x, _ = self.one(OATH, {"type": "job", "item": "rune_scimitar", "job": "Duelist", "bots": 3, "site": "the fire giants", "skill": "attack", "level": 60})
        self.assertEqual((x["qualified"], x["serving"], x["reasons"]), (1, 0, {"other-system": 3}))   # S1 has attack 69 (keys from GAPS)
        self.assertEqual(x["keys_from"], "GAPS"); self.assertIn("branch oath-hunts", " ".join(x["detail"]))

    def test_training_is_a_gap(self):
        x, _ = self.one(CH, {"type": "training", "item": "runite_ore", "skill": "mine", "level": 85, "best": 77, "bots": 1, "job": "Digger", "site_key": None})
        self.assertEqual((x["qualified"], x["serving"], x["reasons"]), (0, 0, {"no-bot": 1}))

    def test_asks_and_other_houses_bots_are_ignored(self):
        d = orders.coverage({CH: rec({"type": "ask", "item": "bow_string", "n": 2, "to": CH, "for": []})}, BOTS, STATES)
        self.assertEqual((d["orders"], d["totals"]["coverage"]), ([], None))
        x, _ = self.one(GREEN, {"type": "job", "item": "mithril_ore", "job": "Digger", "bots": 1, "site": "m", "skill": "mine", "level": 55, "site_key": MITH})
        self.assertEqual(x["qualified"], 0)                                                # the Charter's Diggers are not the Wardens'

    def test_render_has_the_total_line(self):
        d = orders.coverage({GREEN: rec({"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 2, "site": "s", "skill": "wc", "level": 45})}, BOTS, STATES)
        out = orders.render({**d, "records": "x"})
        self.assertIn("coverage: 0/2 = 0%", out); self.assertIn("no-site 2", out)


class Live(unittest.TestCase):
    def dump(self, now_a, now_b, ref=10_000):
        return (f"{liverec.SEP}steward-greenwardens.json\n" + json.dumps({"house": GREEN, "now": now_a, "requests": []}) + "\n"
                + f"{liverec.SEP}steward-iron-oath.json\n" + json.dumps({"house": OATH, "now": now_b}, indent=1) + "\n"
                + f"{liverec.SEP}now {ref}\n")

    def test_parse_and_fresh(self):
        recs, ref = liverec.read_live(dump=self.dump(9900, 9500))
        self.assertEqual((sorted(recs), ref), ([GREEN, OATH], 10_000))

    def test_a_stale_record_fails_loudly(self):
        with self.assertRaises(liverec.StaleRecords) as c: liverec.read_live(dump=self.dump(9900, 10_000 - 31 * 60))
        self.assertIn("iron-oath 31 min old", str(c.exception))
        recs, _ = liverec.read_live(dump=self.dump(9900, 10_000 - 31 * 60), strict=False)      # requirements.py: warn only
        self.assertEqual(len(recs), 2)

    def test_empty_or_missing_is_an_error(self):
        with self.assertRaises(liverec.LiveRecordError): liverec.read_live(dump=f"{liverec.SEP}now 5\n")
        with self.assertRaises(liverec.LiveRecordError): liverec.read_live(dump=f"{liverec.SEP}steward-iron-oath.json\n\n{liverec.SEP}now 5\n")


if __name__ == "__main__":
    unittest.main()
