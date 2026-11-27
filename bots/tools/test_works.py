#!/usr/bin/env python3
"""Tests for works.py sync: allocation, percentages, stage crossings, over-delivery, idempotence.  python3 bots/tools/test_works.py"""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("works", os.path.join(os.path.dirname(__file__), "works.py"))
works = importlib.util.module_from_spec(spec); spec.loader.exec_module(works)


def work(name, aspects, hours=40, status=None):
    return {"metadata": {"name": name}, "spec": {"title": name.title(), "buildHours": hours, "aspects": aspects}, "status": status or {}}


def asp(house, item, qty): return {"house": house, "aspect": f"{house} {item}", "item": item, "qty": qty}


def row(at, partner, item, n, work_=None, toll=True):
    r = {"at": at, "partner": partner, "ticks": 5, "items": [{"item": item, "n": n, "toll": toll, "noted": True}]}
    if work_: r["work"] = work_
    return r


HOUSE = {"ada": "greenwardens", "bo": "iron-oath"}
def fo(r): return HOUSE.get(works.norm(r["partner"]))
TITLES = {"greenwardens": "The Greenwardens", "iron-oath": "The Iron Oath"}


class Sync(unittest.TestCase):
    def setUp(self):
        self.slayer = work("slayer", [asp("iron-oath", "big_bones", 1000), asp("greenwardens", "yew_logs", 1000)])
        self.farm = work("farming", [asp("iron-oath", "big_bones", 1000), asp("greenwardens", "maple_logs", 500)])
        self.ws = [self.slayer, self.farm]

    def test_paid_is_mean_of_capped_aspects(self):
        st, _ = works.compute(self.ws, [row(1, "Bo", "big_bones", 500, "slayer")], fo, TITLES, None)
        self.assertEqual(st["slayer"]["paidPercent"], 25.0)   # (0.5 + 0) / 2
        self.assertEqual(st["slayer"]["paid"], "25%"); self.assertEqual(st["slayer"]["phase"], "Open")

    def test_named_work_first_then_build_order(self):
        st, _ = works.compute(self.ws, [row(1, "Bo", "big_bones", 1500, "slayer")], fo, TITLES, None)
        self.assertEqual(st["slayer"]["delivered"]["iron-oath/big_bones"], 1000)
        self.assertEqual(st["farming"]["delivered"]["iron-oath/big_bones"], 500)   # the surplus carries to the next Work

    def test_unnamed_fills_lowest_build_order(self):
        st, _ = works.compute(self.ws, [row(1, "Bo", "big_bones", 1200)], fo, TITLES, None)
        self.assertEqual(st["farming"]["delivered"]["iron-oath/big_bones"], 1000)   # farming is built before slayer
        self.assertEqual(st["slayer"]["delivered"]["iron-oath/big_bones"], 200)

    def test_over_delivery_becomes_a_gift(self):
        st, _ = works.compute(self.ws, [row(1, "Bo", "big_bones", 2500)], fo, TITLES, None)
        self.assertEqual(st["slayer"]["gifts"], {"big_bones": 500})

    def test_wrong_house_non_toll_and_unknown_are_gifts(self):
        rows = [row(1, "Ada", "big_bones", 10), row(2, "Bo", "obj995", 99, toll=False), row(3, "Stranger", "yew_logs", 7)]
        st, _ = works.compute(self.ws, rows, fo, TITLES, None)
        self.assertEqual(st["slayer"]["gifts"], {"big_bones": 10, "obj995": 99, "yew_logs": 7})
        self.assertEqual(st["slayer"]["paidPercent"], 0)

    def test_stages_post_once_and_name_the_tipper(self):
        rows = [row(1, "Bo", "big_bones", 1000, "slayer"), row(2, "Ada", "yew_logs", 600, "slayer")]   # 50% then 80%
        st, posts = works.compute([self.slayer], rows, fo, TITLES, None)
        self.assertEqual([p["stage"] for p in posts], [25, 50, 75])
        self.assertIn("Iron Oath", posts[0]["body"]); self.assertIn("The Iron Oath", posts[1]["body"])
        self.assertIn("The Greenwardens", posts[2]["body"])
        self.assertEqual(posts[0]["thread"], "build-slayer")
        # applied: nothing more to post, and the patch is unchanged
        self.slayer["status"] = {**st["slayer"], "stagesPosted": [25, 50, 75]}
        st2, posts2 = works.compute([self.slayer], rows, fo, TITLES, None)
        self.assertEqual(posts2, []); self.assertEqual(st2["slayer"], self.slayer["status"])

    def test_full_payment_is_paid_never_built(self):
        rows = [row(1, "Bo", "big_bones", 1000, "slayer"), row(2, "Ada", "yew_logs", 1000, "slayer")]
        st, posts = works.compute([self.slayer], rows, fo, TITLES, None)
        self.assertEqual(st["slayer"]["phase"], "Paid"); self.assertEqual(posts[-1]["stage"], 100)
        self.slayer["status"] = {"phase": "Built"}
        st, _ = works.compute([self.slayer], rows, fo, TITLES, None)
        self.assertEqual(st["slayer"]["phase"], "Built")

    def test_waived_aspect_not_counted_and_pending_without_hours(self):
        w = work("castle-wars", [asp("iron-oath", "big_bones", 100), {"house": "unbanked", "aspect": "x", "item": "castle_wars_ticket (new obj)", "qty": 0}])
        st, _ = works.compute([w], [row(1, "Bo", "big_bones", 100)], fo, TITLES, None)
        self.assertEqual(st["castle-wars"]["paidPercent"], 100.0)
        w["spec"]["buildHours"] = None
        st, _ = works.compute([w], [], fo, TITLES, None)
        self.assertEqual(st["castle-wars"]["phase"], "Pending")

    def test_replay_is_idempotent(self):
        rows = [row(2, "Ada", "yew_logs", 300), row(1, "Bo", "big_bones", 700)]
        a = works.compute(self.ws, rows, fo, TITLES, None); b = works.compute(self.ws, list(reversed(rows)), fo, TITLES, None)
        self.assertEqual(a, b)

    def test_faction_stamp_is_remembered(self):
        bots = [{"spec": {"account": "Ada Steel"}, "metadata": {"labels": {"rsarmy.dev/faction": "iron-oath"}}}]
        stamps = {}; f = works.make_faction_of(bots, stamps)
        r = {"at": 5, "partner": "Ada Steel"}
        self.assertEqual(f(r), "iron-oath")
        bots[0]["metadata"]["labels"]["rsarmy.dev/faction"] = "unbanked"      # shunned later
        self.assertEqual(works.make_faction_of(bots, stamps)(r), "iron-oath")


if __name__ == "__main__":
    unittest.main()
