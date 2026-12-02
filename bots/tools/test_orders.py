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
          "swarm-rc": state(duel=[{"name": "S1", "att": 69, "pray": 60000, "pen": "firegiants"}, {"name": "S2", "att": 40, "pray": 100}])}


def rec(*reqs): return {"requests": list(reqs), "now": 1000}


class Coverage(unittest.TestCase):
    def one(self, house, req, bots=BOTS, states=STATES):
        d = orders.coverage({house: rec(req)}, bots, states)
        return d["orders"][0], d["totals"]

    def test_serving_needs_job_site_and_level(self):
        x, t = self.one(CH, {"type": "job", "item": "mithril_ore", "job": "Digger", "bots": 4, "site": "the mithril rocks", "skill": "mine",
                             "level": 55, "best": 70, "site_key": MITH})
        self.assertEqual((x["requested"], x["qualified"], x["serving"]), (4, 3, 3))       # D1, D2, D4 are on the sites (membership, as wood.rs counts a crew); D3 at iron
        self.assertEqual(x["serving_bots"], ["D1", "D2", "D4"])
        self.assertEqual(x["reasons"], {"actionable": 1})                                  # D3 could be dealt
        self.assertEqual(t["coverage"], 0.75)

    def test_no_site_names_the_branch(self):
        x, t = self.one(GREEN, {"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 6, "site": "the maples", "skill": "wc", "level": 45, "site_key": None})
        self.assertEqual((x["serving"], x["reasons"]), (0, {"no-site": 6}))
        self.assertIn("site/behaviour on branch wood-bows", x["detail"]); self.assertEqual(t["coverage"], 0)

    def test_duelists_on_a_hunt_serve_its_order(self):
        x, _ = self.one(OATH, {"type": "job", "item": "rune_scimitar", "job": "Duelist", "bots": 3, "site": "the fire giants", "skill": "attack", "level": 60})
        self.assertEqual((x["qualified"], x["serving"], x["reasons"]), (1, 1, {"no-bot": 2}))   # S1 (attack 69) hunts the fire giants; S2 is too weak
        self.assertEqual(x["keys_from"], "GAPS"); self.assertNotIn("other-system", x["reasons"])

    def test_altar_lines_serve_crafter_orders_and_name_the_talisman_gap(self):
        NINTH = "ninth-altar"
        req = {"type": "job", "item": "earthrune", "job": "Crafter", "bots": 1, "site": "the earth altar", "skill": "rc", "level": 9}
        bots = [bot("A1", NINTH, "Altar")]
        states = {"swarm-rc": {"altars": {"A1": {"site": "earth", "talisman": False}}}}
        x, _ = self.one(NINTH, req, bots, states)       # on the line, whatever the talisman: the crafter is serving
        self.assertEqual((x["serving"], x["reasons"], x["keys_from"]), (1, {}, "GAPS"))
        fire = {**req, "item": "firerune", "level": 14, "site": "the fire altar"}
        x, _ = self.one(NINTH, fire, [bot("M1", NINTH, "Miner")], {"swarm-rc": {}})   # no crafter, no fire talisman anywhere
        self.assertEqual((x["serving"], x["reasons"]), (0, {"no-talisman": 1}))
        held = bot("S9", OATH, "Duelist"); held["status"]["bank"] = {"fire_talisman": 1}
        x, _ = self.one(NINTH, fire, [held], {"swarm-rc": {}})                          # held by a Steel: the line could start
        self.assertEqual(x["reasons"], {"actionable": 1})

    def test_smith_order_is_served_by_a_qualified_furnace_smith(self):
        req = {"type": "job", "item": "runite_bar", "job": "Smith", "bots": 1, "site": "the furnace", "skill": "smith", "level": 85}
        smith = lambda n, anvil, lv: entry(n, "Smith", None, [1, 1, 1, 1, 1, lv]) | {"anvil": anvil}
        bots = [bot("Z1", CH, "Smith"), bot("F1", CH, "Smith")]
        # the only Smith at 85 works the anvils: not served, the blocker names him (a set role is never flipped)
        x, _ = self.one(CH, req, bots, {"swarm": state(smith("Z1", True, 85), smith("F1", False, 76))})
        self.assertEqual((x["qualified"], x["serving"], x["reasons"], x["keys_from"]), (1, 0, {"no-bot": 1}, "GAPS"))
        self.assertIn("Z1", " ".join(x["detail"]))
        # a furnace Smith at 85 serves it
        x, _ = self.one(CH, req, bots, {"swarm": state(smith("Z1", True, 85), smith("F1", False, 85))})
        self.assertEqual((x["serving"], x["serving_bots"], x["reasons"]), (1, ["F1"], {}))
        # nobody at 85: no-bot, never other-system
        x, _ = self.one(CH, req, bots, {"swarm": state(smith("Z1", True, 80), smith("F1", False, 76))})
        self.assertEqual(x["reasons"], {"no-bot": 1})

    def test_training_is_a_gap(self):
        x, _ = self.one(CH, {"type": "training", "item": "runite_ore", "skill": "mine", "level": 85, "best": 77, "bots": 1, "job": "Digger", "site_key": None})
        self.assertEqual((x["qualified"], x["serving"], x["reasons"]), (0, 0, {"trainable": 1}))   # D3 (mine 70) is not on the top ore band (iron_zoo)
        self.assertIn("highest ore band", " ".join(x["detail"]))

    def test_training_pin_serves_and_no_capability_is_named(self):
        req = {"type": "training", "item": "runite_ore", "skill": "mine", "level": 85, "best": 77, "bots": 1, "job": "Digger", "site_key": None}
        bots = BOTS + [bot("D5", CH, "Digger", "train_iron_varrock_east")]
        states = {"swarm": state(entry("D5", "Digger", "train_iron_varrock_east", [1, 1, 77, 1, 1, 1]), entry("D3", "Digger", "iron_zoo", [1, 1, 70, 1, 1, 1]))}
        x, t = self.one(CH, req, bots, states)
        self.assertEqual((x["serving"], x["serving_bots"], x["reasons"], t["coverage"]), (1, ["D5"], {}, 1.0))   # the best bot below 85 holds the top band
        for sk, lv, item, cap in (("pray", 70, "dragon_bones", True), ("craft", 46, "stafforb", False), ("craft", 10, "bow_string", False)):
            x, _ = self.one(GREEN, {"type": "training", "item": item, "skill": sk, "level": lv, "best": 0, "bots": 1, "job": "Woodcutter", "site_key": None})
            self.assertEqual(x["reasons"], {"no-capability": 1} if cap else {"trainable": 1}, item)
            if cap: self.assertTrue(any(d.startswith("missing:") for d in x["detail"]), x["detail"])
        # fletch: a house bot on the yew crew is the pin, qualified or not
        b2 = BOTS + [bot("W2", GREEN, "Woodcutter", "trees_yew")]
        x, _ = self.one(GREEN, {"type": "training", "item": "magic_longbow", "skill": "fletch", "level": 85, "best": 80, "bots": 1, "job": "Woodcutter", "site_key": ["trees_yew"]}, b2, STATES)
        self.assertEqual((x["serving"], x["reasons"]), (1, {}))

    def test_the_crafting_trainer_serves_the_ninth_altar_craft_order(self):
        NA = "ninth-altar"
        req = {"type": "training", "item": "stafforb", "skill": "craft", "level": 46, "best": 0, "bots": 1, "job": "Crafter", "site_key": None}
        bots = [bot("P1", NA, "Miner"), bot("P2", NA, "Miner")]
        x, _ = self.one(NA, req, bots, {"swarm-rc": state()})
        self.assertEqual((x["serving"], x["reasons"]), (0, {"trainable": 1}))
        # the RC pod's status `potters` names the dealt trainer: it serves the order, its level counts
        x, t = self.one(NA, req, bots, {"swarm-rc": {**state(), "potters": {"P2": {"level": 12, "xp": 1500, "bank_clay": 900}}}})
        self.assertEqual((x["serving"], x["serving_bots"], x["reasons"], t["coverage"]), (1, ["P2"], {}, 1.0))

    def test_the_magic_trainer_serves_the_ninth_altar_magic_order(self):
        NA = "ninth-altar"
        req = {"type": "training", "item": "water_orb", "skill": "magic", "level": 56, "best": 0, "bots": 1, "job": "Crafter", "site_key": None}
        bots = [bot("M1", NA, "Miner"), bot("M2", NA, "Miner")]
        x, _ = self.one(NA, req, bots, {"swarm-rc": state()})
        self.assertEqual((x["serving"], x["reasons"]), (0, {"trainable": 1}))
        x, t = self.one(NA, req, bots, {"swarm-rc": {**state(), "mages": {"M2": {"level": 9, "xp": 500, "bank_chaos": 900}}}})
        self.assertEqual((x["serving"], x["serving_bots"], x["reasons"], t["coverage"]), (1, ["M2"], {}, 1.0))

    def test_the_ranged_trainer_serves_the_greenwardens_ranged_order(self):
        req = {"type": "training", "item": "ranged_50", "skill": "ranged", "level": 50, "best": 0, "bots": 1, "job": "Woodcutter", "site_key": None}
        bots = [bot("R1", GREEN, "Woodcutter", "oak_varrock"), bot("R2", GREEN, "Woodcutter", "oak_varrock")]
        x, _ = self.one(GREEN, req, bots, {"swarm-wood": state()})
        self.assertEqual((x["serving"], x["reasons"]), (0, {"trainable": 1}))
        x, t = self.one(GREEN, req, bots, {"swarm-wood": {**state(), "rangers": {"R2": {"level": 9, "xp": 500, "bank_arrows": 900}}}})
        self.assertEqual((x["serving"], x["serving_bots"], x["reasons"], t["coverage"]), (1, ["R2"], {}, 1.0))

    def test_a_closed_order_the_bots_still_hold_counts_as_served(self):
        closed = {"type": "job", "item": "mithril_ore", "job": "Digger", "bots": 2, "skill": "mine", "level": 55, "site_key": MITH, "at": 900}
        gone = {"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 6, "skill": "wc", "level": 45, "site_key": ["trees_maple"], "at": 900}
        d = orders.coverage({CH: {"requests": [], "closedOrders": [closed]}, GREEN: {"requests": [], "closedOrders": [gone]}}, BOTS, STATES)
        self.assertEqual([(x["item"], x["requested"], x["serving"]) for x in d["orders"]], [("mithril_ore", 2, 2)])   # D1, D2 hold it
        self.assertEqual(d["totals"]["coverage"], 1.0); self.assertEqual(d["totals"]["closed_served"], 2)
        self.assertEqual([v["order"][:12] for v in d["vanished"]], ["Woodcutter t"])   # nobody on the maples: it vanished, not counted

    def test_asks_and_other_houses_bots_are_ignored(self):
        d = orders.coverage({CH: rec({"type": "ask", "item": "bow_string", "n": 2, "to": CH, "for": []})}, BOTS, STATES)
        self.assertEqual((d["orders"], d["totals"]["coverage"]), ([], None))
        x, _ = self.one(GREEN, {"type": "job", "item": "mithril_ore", "job": "Digger", "bots": 1, "site": "m", "skill": "mine", "level": 55, "site_key": MITH})
        self.assertEqual(x["qualified"], 0)                                                # the Charter's Diggers are not the Wardens'

    def test_an_owed_row_with_no_order_and_no_producer_is_blind(self):
        """2026-12-02: three owed Altar rune rows had no order while coverage read 90%"""
        ALT = "ninth-altar"
        w = lambda item, owed, kind="stretch": {"work": "abyss", "item": item, "kind": kind, "owed": owed}
        r = {"works": [w("firerune", 17_973), w("earthrune", 4_595), w("law_talisman", 1, "keystone"), w("dragon_bones", 2, "keystone"), w("bodyrune", 9, "bulk")],
             "stock": {"firerune": {"total": 191}, "earthrune": {"total": 405}, "dragon_bones": {"total": 2}},
             "requests": [{"type": "ask", "item": "law_talisman", "n": 1, "to": OATH, "for": ["law_talisman"]}],
             "closedOrders": [{"type": "job", "item": "firerune", "job": "Crafter", "skill": "rc", "level": 14, "site_key": ["fire"], "bots": 1}]}
        blind, pending = orders.blind_rows({ALT: r})
        self.assertEqual([b["item"] for b in blind], ["firerune", "earthrune"])      # the ask covers the talisman; bulk is not a capability row
        self.assertTrue(blind[0]["closed"] and not blind[1]["closed"])
        self.assertEqual([p["item"] for p in pending], ["dragon_bones"])             # held >= owed: delivery-pending, not blind
        r["requests"].append({"type": "job", "item": "firerune", "job": "Crafter", "bots": 1, "skill": "rc", "level": 14, "site_key": ["fire"]})
        self.assertEqual([b["item"] for b in orders.blind_rows({ALT: r})[0]], ["earthrune"])
        self.assertIn("BLIND: ninth-altar/abyss earthrune", orders.render({**orders.coverage({ALT: r}, BOTS, STATES), "records": "x"}))

    def test_render_has_the_total_line(self):
        d = orders.coverage({GREEN: rec({"type": "job", "item": "runite_ore", "job": "Digger", "bots": 2, "site": "s", "skill": "wc", "level": 45})}, BOTS, STATES)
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
