#!/usr/bin/env python3
"""Tests for requirements.py: the toll rows' status, allocation and UNOWNED rule, and the build rows.
python3 bots/tools/test_requirements.py"""
import importlib.util, os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
spec = importlib.util.spec_from_file_location("requirements", os.path.join(os.path.dirname(__file__), "requirements.py"))
rq = importlib.util.module_from_spec(spec); spec.loader.exec_module(rq)
st = rq.stw
CH, OATH = "falador-charter", "iron-oath"


def bot(account, house, job, bank=None):
    return {"spec": {"account": account, "job": job}, "metadata": {"labels": {"rsarmy.dev/faction": house}},
            "status": {"owner": "swarm-0", "job": job, **({"bank": bank} if bank else {})}}


def work(name, aspects, delivered=None):
    return {"metadata": {"name": name}, "spec": {"aspects": aspects}, "status": {"phase": "Open", "delivered": delivered or {}}}


def asp(house, item, qty, kind="bulk"): return {"house": house, "item": item, "qty": qty, "kind": kind}


class Tolls(unittest.TestCase):
    def rows(self, works, bots, owners=None, plan=None, live=None):
        ctx = {"works": live if live is not None else works, "bots": bots, "states": {}, "factions": [], "now": 0}
        return rq.toll_rows(works, ctx["works"], ctx, plan or {}, {"tolls": owners or {}, "builds": {}}, st.items_table())

    def test_status_ladder_and_unowned(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000), asp(CH, "runite_bar", 1, "keystone"), asp(OATH, "dragon_bones", 3, "keystone")],
                   delivered={f"{CH}/runite_bar": 1})]
        bots = [bot("Zed Cooper", CH, "Smith", {"steel_bar": 20_000})]
        r = {x["item"]: x for x in self.rows(ws, bots, owners={f"blast-furnace/{OATH}/dragon_bones": {"blocker": "Dragon Slayer"}})}
        self.assertEqual(r["runite_bar"]["status"], "done"); self.assertFalse(r["runite_bar"]["unowned"])
        self.assertTrue(r["steel_bar"]["status"].startswith("stock, delivery pending (no entry planned)"))
        self.assertTrue(r["steel_bar"]["unowned"], "no steward path: nobody owns it")
        self.assertEqual(r["dragon_bones"]["status"], "blocked (Dragon Slayer)"); self.assertFalse(r["dragon_bones"]["unowned"])

    def test_stock_is_allocated_in_build_order_after_keep(self):
        ws = [work("slayer", [asp(CH, "steel_bar", 1500)]), work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        bots = [bot("Zed Cooper", CH, "Smith", {"steel_bar": 13_500})]   # 13,500 - 4,000 kept = 9,500
        r = {x["work"]: x for x in self.rows(ws, bots)}
        self.assertTrue(r["blast-furnace"]["status"].startswith("stock"))
        self.assertEqual(r["slayer"]["status"], "not started")          # 500 left of 9,500: not enough for slayer's 1,500

    def test_a_pens_loot_is_the_oaths_stock_and_the_path_is_the_stewards(self):
        ws = [work("slayer", [asp(OATH, "big_bones", 1800)])]
        bots = [bot("Bo Chandl", CH, "Fisher", {"big_bones": 11_856})]
        plan = {OATH: {"steward": "Tuff", "issued": [{"from": "Bo Chandl", "to": "Tuff", "items": [{"item": "big_bones", "n": 1800}], "tag": "stw-iron-oath-00001"}]}}
        r = self.rows(ws, bots, plan=plan)[0]
        self.assertEqual(r["stock"], 11_856)
        self.assertEqual(r["status"], "stock, delivery pending (Bo Chandl -> Tuff -> Architect)")
        self.assertEqual(r["owner"], "steward planner (Tuff)")

    def test_working_stock_is_not_payable_stock(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        bots = [bot("Tia Turner", CH, "Carrier", {"steel_bar": 20_000}), bot("Zed Cooper", CH, "Smith", {"steel_bar": 6_028})]
        r = self.rows(ws, bots)[0]
        self.assertEqual(r["status"], "blocked (working stock: 2,000 of 9,000 collectable)")
        self.assertTrue(r["unowned"], "an automatic blocker names nobody")

    def test_a_superseded_live_aspect_is_listed_not_counted(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        live = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone"), asp("ninth-altar", "chaos_talisman", 1, "keystone")])]
        rows = self.rows(ws, [], live=live)
        self.assertEqual([r.get("superseded", False) for r in rows], [False, True])
        self.assertFalse(rows[1]["unowned"])

    def test_a_live_spec_that_differs_is_flagged(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        live = [work("castle-wars", [asp(CH, "chaos_talisman", 1, "keystone")])]
        self.assertFalse(self.rows(ws, [], live=live)[0]["applied"])


class Builds(unittest.TestCase):
    def test_release_needs_every_own_branch_and_approval(self):
        owners = {"builds": {"slayer": {"work": "slayer", "branches": {"content": "slayer", "engine": "slayer"}, "testworld": "slayer"}}}
        facts = {"slayer": {"slayer": {"content": {"sha": "a", "date": "2026-11-27", "release": True, "rsarmy": True},
                                       "engine": {"sha": "b", "date": "2026-11-28", "release": False, "rsarmy": False}}}}
        r = rq.build_rows(owners, facts, {"slayer": {"phase": "Running", "ready": True}}, [])[0]
        self.assertFalse(r["release"]); self.assertEqual(r["lastCommit"], "2026-11-28")
        self.assertEqual(r["testworld"], "tw-slayer up"); self.assertTrue(r["unowned"])
        r = rq.build_rows(owners, None, None, [])[0]
        self.assertTrue(r["status"].startswith("unknown"))


if __name__ == "__main__":
    unittest.main()
