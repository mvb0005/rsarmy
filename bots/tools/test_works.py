#!/usr/bin/env python3
"""Tests for works.py sync: allocation, percentages, stage crossings, over-delivery, idempotence.  python3 bots/tools/test_works.py"""
import importlib.util, json, os, unittest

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


def kasp(house, item, qty, kind):
    a = asp(house, item, qty); a["kind"] = kind; return a


class TollsV2(unittest.TestCase):
    """the keystone weighting and gate (docs/factions/STEWARDS.md)"""
    def setUp(self):
        self.w = work("slayer", [kasp("iron-oath", "big_bones", 1000, "bulk"), kasp("greenwardens", "arrow_shaft", 500, "stretch"),
                                 kasp("iron-oath", "dragon_bones", 3, "keystone"), kasp("greenwardens", "magic_logs", 5, "keystone")])

    def st(self, rows):
        return works.compute([self.w], rows, fo, TITLES, None)

    def test_bulk_and_stretch_alone_stop_at_60(self):
        st, posts = self.st([row(1, "Bo", "big_bones", 1000), row(2, "Ada", "arrow_shaft", 500)])
        self.assertEqual(st["slayer"]["paidPercent"], 60.0); self.assertEqual(st["slayer"]["phase"], "Open")
        self.assertEqual([p["stage"] for p in posts], [25, 50])     # 75 waits on a keystone

    def test_partial_keystone_does_not_open_the_gate(self):
        st, _ = self.st([row(1, "Bo", "big_bones", 1000), row(2, "Ada", "arrow_shaft", 500), row(3, "Bo", "dragon_bones", 2)])
        self.assertEqual(st["slayer"]["paidPercent"], 60.0)          # 2 of 3 dragon bones is not a landed keystone
        self.assertEqual(st["slayer"]["keystonesLanded"], [])

    def test_keystone_weight_is_40_percent(self):
        st, _ = self.st([row(1, "Bo", "dragon_bones", 3)])
        self.assertEqual(st["slayer"]["paidPercent"], 20.0)          # 0.4 x (1 + 0) / 2
        self.assertEqual(st["slayer"]["keystonesLanded"], ["iron-oath/dragon_bones"])

    def test_one_keystone_landed_opens_past_60_but_not_paid(self):
        st, posts = self.st([row(1, "Bo", "big_bones", 1000), row(2, "Ada", "arrow_shaft", 500), row(3, "Bo", "dragon_bones", 3), row(4, "Ada", "magic_logs", 4)])
        self.assertAlmostEqual(st["slayer"]["paidPercent"], 96.0)    # 60 + 0.4 x (1 + 0.8) / 2
        self.assertEqual(st["slayer"]["phase"], "Open")
        self.assertEqual([p["stage"] for p in posts], [25, 50, 75])

    def test_all_keystones_pay_it(self):
        rows = [row(1, "Bo", "big_bones", 1000), row(2, "Ada", "arrow_shaft", 500), row(3, "Bo", "dragon_bones", 3), row(4, "Ada", "magic_logs", 5)]
        st, posts = self.st(rows)
        self.assertEqual(st["slayer"]["paidPercent"], 100.0); self.assertEqual(st["slayer"]["phase"], "Paid")
        self.assertEqual(posts[-1]["stage"], 100)

    def test_keystones_without_bulk_lose_nothing_to_the_weight(self):
        w = work("castle-wars", [kasp("iron-oath", "rune_scimitar", 1, "keystone"), kasp("greenwardens", "yew_longbow", 1, "keystone")])
        st, _ = works.compute([w], [row(1, "Bo", "rune_scimitar", 1)], fo, TITLES, None)
        self.assertEqual(st["castle-wars"]["paidPercent"], 50.0)
        w2 = work("farming", [kasp("iron-oath", "big_bones", 100, "bulk")])
        st, _ = works.compute([w2], [row(1, "Bo", "big_bones", 50)], fo, TITLES, None)
        self.assertEqual(st["farming"]["paidPercent"], 50.0)          # no keystone: no gate, all weight on bulk

    def test_an_item_asked_twice_of_one_house_is_an_error(self):
        w = work("slayer", [kasp("iron-oath", "big_bones", 10, "bulk"), kasp("iron-oath", "big_bones", 5, "stretch")])
        with self.assertRaises(ValueError): works.compute([w], [], fo, TITLES, None)

    def test_size_by_kind(self):
        self.assertEqual(works.size({"kind": "bulk", "rate": 1530, "hours": 6, "qty": 1}), 9200)
        self.assertEqual(works.size({"kind": "stretch", "rate": 500, "hours": 2}), 1000)
        self.assertEqual(works.size({"kind": "keystone", "rate": 99, "hours": 6, "qty": 3}), 3)   # never resized
        # a stretch sits on top of every house's stock, so new production is needed (fire runes, 2026-11-29)
        self.assertEqual(works.size({"kind": "stretch", "rate": 1000, "hours": 2, "stock": 15295}), 18000)
        self.assertEqual(works.size({"kind": "bulk", "rate": 1000, "hours": 2, "stock": 15295}), 2000)   # bulk: stock counts toward it

    def test_the_live_works_parse_and_follow_the_rules(self):
        _, docs = works.load()
        for d in docs:
            ks = works.kinds_of(d)                                     # no duplicate aspect
            owner = d["spec"]["owner"]
            for a in d["spec"]["aspects"]:
                if not a.get("qty"): continue
                self.assertIn(a.get("kind"), works.KINDS, a)
                self.assertTrue(a.get("note"), a)
                if a["kind"] == "keystone": self.assertTrue(1 <= a["qty"] <= 5, a)
                else: self.assertEqual(a["qty"], works.size(a), a)
            if owner != "unbanked":
                self.assertIn("keystone", ks.values(), d["metadata"]["name"])


class Tally(unittest.TestCase):
    def test_tally_merges_pods_and_dedupes(self):
        import tempfile
        a, b = row(2, "Ada", "yew_logs", 300), row(1, "Bo", "big_bones", 700)
        c = dict(a); c["items"] = [dict(a["items"][0], n=301)]     # same time and partner, another trade
        with tempfile.TemporaryDirectory() as d:
            f1, f2 = os.path.join(d, "old.jsonl"), os.path.join(d, "new.jsonl")
            open(f1, "w").write("\n".join(json.dumps(x) for x in (a, b)) + "\nnot json\n")
            open(f2, "w").write("\n".join(json.dumps(x) for x in (b, c)) + "\n")
            rows = works.read_tally(f"{f1},{f2}")
        self.assertEqual(len(rows), 3, "b is in both pods' files: once")
        self.assertEqual([r["at"] for r in rows], [1, 2, 2], "time order")


if __name__ == "__main__":
    unittest.main()
