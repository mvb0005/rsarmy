#!/usr/bin/env python3
"""Tests for steward.py: the allocation rules, the reserve math, the delivery caps, the unique tags, the control merge,
the requests and the posts.  python3 bots/tools/test_steward.py"""
import importlib.util, os, unittest

spec = importlib.util.spec_from_file_location("steward", os.path.join(os.path.dirname(__file__), "steward.py"))
st = importlib.util.module_from_spec(spec); spec.loader.exec_module(st)
ITEMS = st.items_table()
CH = "falador-charter"
OATH = "iron-oath"


def bot(account, house, job, pod="swarm-0"):
    return {"spec": {"account": account, "job": job}, "metadata": {"labels": {"rsarmy.dev/faction": house}}, "status": {"owner": pod, "job": job}}


def work(name, aspects, delivered=None, phase="Open", landed=None):
    return {"metadata": {"name": name}, "spec": {"title": name.title(), "aspects": aspects},
            "status": {"phase": phase, "delivered": delivered or {}, "keystonesLanded": landed or []}}


def asp(house, item, qty, kind="bulk"): return {"house": house, "item": item, "qty": qty, "kind": kind, "aspect": item}


def state(bots=(), pantry=None, bars=None):
    """a pod state: bots = [(name, [(obj, n)])]"""
    return {"bots": [], "fleet": {"bots": [{"name": n, "inv": inv, "job": "x"} for n, inv in bots],
                                  "pantry": pantry or {}, "qm": {"bars": bars or {}}, "loot_runners": {}}}


def ctx(works, bots, states, now=10_000, steward="Edda Reeve"):
    facs = [{"metadata": {"name": CH}, "spec": {"title": "The Falador Charter", "steward": {"account": steward}}}]
    return {"works": works, "factions": facs, "bots": bots, "states": states, "now": now}


def oath_ctx(works, bots, states, **kw):
    c = ctx(works, bots + [bot("Tuff", OATH, "Miner")], states, **kw)
    c["factions"].append({"metadata": {"name": OATH}, "spec": {"title": "The Iron Oath", "steward": {"account": "Tuff"}}})
    return c


STEEL, CSTEEL, SWORD = 2353, 2354, 373
BOTS = [bot("Edda Reeve", CH, "Thief"), bot("Ned Smith", CH, "Cook"), bot("Cy Chandl", CH, "Digger"), bot("Zed Cooper", CH, "Smith")]


class Reserve(unittest.TestCase):
    def test_reserve_is_owed_capped_by_stock_over_keep(self):
        c = ctx([work("slayer", [asp(CH, "swordfish", 1900)])], BOTS, {"swarm": state(pantry={"owner": "Ned Smith", "cooked": {"swordfish": 28000}})})
        r = st.plan_house(CH, c, {}, ITEMS, lv={})
        self.assertEqual(r["reserve"], {"swordfish": 1900})
        self.assertEqual(r["keep"], {"swordfish": 1000})
        self.assertEqual(r["surplus"], {"swordfish": 28000 - 1000 - 1900})
        self.assertEqual(r["reservePods"], {"swarm": {"swordfish": 1900}})

    def test_keep_comes_first(self):
        c = ctx([work("slayer", [asp(CH, "swordfish", 1900)])], BOTS, {"swarm": state(pantry={"owner": "Ned Smith", "cooked": {"swordfish": 1500}})})
        r = st.plan_house(CH, c, {}, ITEMS, lv={})
        self.assertEqual(r["reserve"], {"swordfish": 500})        # 1,500 held, 1,000 kept running
        self.assertEqual(r["surplus"], {})

    def test_paid_and_delivered_are_not_owed(self):
        ws = [work("slayer", [asp(CH, "swordfish", 1900)], delivered={f"{CH}/swordfish": 1400}),
              work("farming", [asp(CH, "swordfish", 500)], phase="Paid")]
        c = ctx(ws, BOTS, {"swarm": state(pantry={"owner": "Ned Smith", "cooked": {"swordfish": 28000}})})
        r = st.plan_house(CH, c, {}, ITEMS, lv={})
        self.assertEqual(r["reserve"], {"swordfish": 500})


class Moves(unittest.TestCase):
    def test_consolidate_to_the_steward_then_deliver_with_caps_and_unique_tags(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 90_000)]), work("slayer", [asp(CH, "steel_bar", 1500)])]
        s = state(bots=[("Cy Chandl", [(CSTEEL, 70_000)]), ("Edda Reeve", [(CSTEEL, 60_000)])])
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        # owed 91,500; the steward holds 60,000, so 31,500 more comes in
        self.assertEqual([(e["from"], e.get("to"), e["items"][0]["n"]) for e in r["consolidate"]], [("Cy Chandl", "Edda Reeve", 31_500)])
        # the steward's 60,000: one entry per item in flight, to the first Work in build order, capped
        self.assertEqual([(e["work"], e["items"][0]["n"]) for e in r["deliver"]], [("blast-furnace", st.DELIVER_CAP)])
        self.assertLessEqual(len(r["consolidate"]) + len(r["deliver"]), st.MAX_NEW)
        tags = [e["tag"] for e in r["issued"]]
        self.assertEqual(len(tags), len(set(tags)))
        self.assertTrue(all(t.startswith("stw-falador-charter-") for t in tags))
        self.assertEqual(r["nextSeq"], 1 + len(tags))

    def test_deliveries_go_to_works_in_build_order_and_never_past_what_is_owed(self):
        ws = [work("slayer", [asp(CH, "steel_bar", 1500)]), work("blast-furnace", [asp(CH, "steel_bar", 900)])]
        s = state(bots=[("Edda Reeve", [(CSTEEL, 2000)])])
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual([(e["work"], e["items"][0]["n"]) for e in r["deliver"]], [("blast-furnace", 900)])
        self.assertEqual(r["consolidate"], [])
        # the tally shows 900: it settles, and only then does the next Work's entry go
        ws2 = [work("slayer", [asp(CH, "steel_bar", 1500)]), work("blast-furnace", [asp(CH, "steel_bar", 900)], delivered={f"{CH}/steel_bar": 900})]
        r2 = st.plan_house(CH, ctx(ws2, BOTS, {"swarm": s}), r, ITEMS, lv={})
        self.assertEqual([(e["work"], e["items"][0]["n"]) for e in r2["deliver"]], [("slayer", 1500)])

    def test_the_steward_banks_what_it_receives_and_is_not_sent_it_again(self):
        ws = [work("farming", [asp(CH, "swordfish", 1900)])]
        pan = lambda n: {"swarm": state(pantry={"owner": "Ned Smith", "cooked": {"swordfish": n}})}
        r1 = st.plan_house(CH, ctx(ws, BOTS, pan(28000), now=1000), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["items"][0]["n"]) for e in r1["consolidate"]], [("Ned Smith", 1900)])
        # Ned's pantry fell by 1,900; the steward banked them (its pack reads 0): the book carries them, so it delivers
        r2 = st.plan_house(CH, ctx(ws, BOTS, pan(26100), now=1600), r1, ITEMS, lv={})
        self.assertEqual(r2["consolidate"], [])
        self.assertEqual([(e["from"], e["items"][0]["n"], e["work"]) for e in r2["deliver"]], [("Edda Reeve", 1900, "farming")])
        self.assertEqual(r2.get("book", {}), {})

    def test_orders_post_at_most_every_six_hours(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        lv = {CH: {"mine": (77, "Bram Miller")}}
        r1 = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}, now=100_000), {}, ITEMS, lv=lv)
        self.assertEqual([e["type"] for e in r1["events"]], ["orders"])
        ws.append(work("blast-furnace", [asp(CH, "runite_bar", 1, "keystone")]))
        r2 = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}, now=100_600), r1, ITEMS, lv={CH: {"mine": (77, "x"), "smith": (85, "y")}})
        self.assertEqual(r2["events"], [])                       # changed, but 10 min after the last
        r3 = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}, now=100_000 + st.ORDERS_EVERY), r2, ITEMS, lv={CH: {"mine": (77, "x"), "smith": (85, "y")}})
        self.assertEqual([e["type"] for e in r3["events"]], ["orders"])

    def test_runes_and_shafts_have_the_larger_cap(self):
        self.assertEqual(st.cap_of("bodyrune"), st.RUNES_CAP); self.assertEqual(st.cap_of("steel_bar"), st.DELIVER_CAP)

    def test_protected_and_small_holders_are_not_givers(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        s = state(bots=[("Zed Cooper", [(CSTEEL, 8000)]), ("Cy Chandl", [(STEEL, 27)])])
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [])                    # a Smith's pack is working stock; 27 bars are not a trade
        self.assertEqual(r["reserve"], {"steel_bar": 8000 + 27 - 4000})
        self.assertTrue(any("Zed Cooper (Smith)" in n for n in r["notes"]))

    def test_a_carriers_ferry_is_working_stock_a_loot_runner_is_not(self):
        # the bar ferry (2026-11-29): three armour Carriers' steel notes were consolidated to the steward, and the anvils got no bars
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        bots = BOTS + [bot("Tia Turner", CH, "Carrier"), bot("Gwen Miller", CH, "Carrier")]
        s = state(bots=[("Tia Turner", [(CSTEEL, 2856)]), ("Cy Chandl", [(STEEL, 600)]), ("Zed Cooper", [(CSTEEL, 8000)])])
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual([e["from"] for e in r["consolidate"]], ["Cy Chandl"])   # a Digger's bars still move; the Carrier's don't
        self.assertTrue(any("Tia Turner (Carrier)" in n for n in r["notes"]))
        # a Carrier consolidation still in flight from an earlier run is dropped at once (cancelled), not held to SETTLE_S
        old = {"from": "Tia Turner", "to": "Edda Reeve", "items": [{"item": "steel_bar", "n": 2856}], "tag": "stw-x-1", "at": 9_900, "base": 2856}
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": s}), {"issued": [old]}, ITEMS, lv={})
        self.assertNotIn("Tia Turner", [e["from"] for e in r["issued"]])
        # a loot runner's banked loot is a toll: it stays a giver, to the pen house's steward (class Loot)
        s = state(bots=[("Gwen Miller", [(532, 900)])])
        s["fleet"]["loot_runners"] = {"giants": {"runner": "Gwen Miller", "banked": {}}}
        r = st.plan_house(OATH, oath_ctx([work("slayer", [asp(OATH, "big_bones", 900)])], bots, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["to"]) for e in r["consolidate"]], [("Gwen Miller", "Tuff")])

    def test_a_move_must_be_worth_a_trip(self):
        ws = [work("farming", [asp(CH, "arrow_shaft", 300_000)])]
        s = state(bots=[("Cy Chandl", [(52, 3000)]), ("Ned Smith", [(52, 2900)])])
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [])                    # 3,000 of 300,000 owed: under a twentieth
        self.assertEqual(r["reserve"], {"arrow_shaft": 5900})
        self.assertTrue(any("under the 15,000" in n for n in r["notes"]))

    def test_in_flight_is_not_sent_twice_then_settles_on_the_tally(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        s = {"swarm": state(bots=[("Edda Reeve", [(CSTEEL, 9000)])])}
        r1 = st.plan_house(CH, ctx(ws, BOTS, s, now=1000), {}, ITEMS, lv={})
        self.assertEqual([e["items"][0]["n"] for e in r1["deliver"]], [9000])
        # ten minutes on, nothing tallied yet: the entry is re-emitted with its tag, no new one
        r2 = st.plan_house(CH, ctx(ws, BOTS, s, now=1600), r1, ITEMS, lv={})
        self.assertEqual(r2["deliver"], []); self.assertEqual([e["tag"] for e in r2["issued"]], [r1["deliver"][0]["tag"]])
        # the tally shows 9,000: settled, a delivery event, nothing in flight
        ws2 = [work("blast-furnace", [asp(CH, "steel_bar", 9000)], delivered={f"{CH}/steel_bar": 9000})]
        r3 = st.plan_house(CH, ctx(ws2, BOTS, {"swarm": state()}, now=2200), r2, ITEMS, lv={})
        self.assertEqual(r3["issued"], []); self.assertEqual(r3["settled"][0]["rise"], 9000)
        self.assertIn("delivery", [e["type"] for e in r3["events"]])

    def test_an_entry_never_seen_expires(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        s = {"swarm": state(bots=[("Edda Reeve", [(CSTEEL, 9000)])])}
        r1 = st.plan_house(CH, ctx(ws, BOTS, s, now=1000), {}, ITEMS, lv={})
        r2 = st.plan_house(CH, ctx(ws, BOTS, s, now=1000 + st.SETTLE_S + 1), r1, ITEMS, lv={})
        self.assertEqual(len(r2["expired"]), 1)
        self.assertNotEqual(r2["deliver"][0]["tag"], r1["deliver"][0]["tag"])   # a fresh tag, never a reused one


class Loot(unittest.TestCase):
    """the orchestrator's ruling (2026-11-28): a loot runner's bank is the pen house's, not the runner's label's"""
    def test_a_former_runners_bank_is_the_oaths_and_goes_to_its_steward(self):
        bots = BOTS + [bot("Bo Chandl", CH, "Fisher")]
        bots[-1]["status"]["bank"] = {"big_bones": 11856, "swordfish": 600, "chaos_talisman": 20}
        ws = [work("slayer", [asp(OATH, "big_bones", 1800), asp(CH, "swordfish", 500)])]
        c = oath_ctx(ws, bots, {"swarm": state()})
        r = st.plan_house(OATH, c, {}, ITEMS, lv={})
        self.assertEqual(r["stock"]["big_bones"]["total"], 11856)
        self.assertEqual([(e["from"], e["to"], e["items"][0]["n"]) for e in r["consolidate"]], [("Bo Chandl", "Tuff", 1800)])
        self.assertIn("Bo Chandl", r["lootHolders"])
        # his own swordfish stay the Charter's; his big bones are not
        rc = st.plan_house(CH, c, {}, ITEMS, lv={})
        self.assertEqual(rc["stock"]["swordfish"]["total"], 600)
        self.assertNotIn("big_bones", rc["stock"])

    def test_a_runner_seen_once_stays_a_loot_holder(self):
        s = state(); s["fleet"]["loot_runners"] = {"hobgoblins": {"runner": "Gwen Miller"}, "cows": {"runner": "Ada Smith"}}
        h = st.loot_holders({"states": {"swarm": s}}, [{"Cy Wright": "giants"}])
        self.assertEqual(h, {"Bo Chandl": "giants", "Cy Wright": "giants", "Gwen Miller": "hobgoblins"})   # a pen with no house is not loot


class Direct(unittest.TestCase):
    """the Mule delivers to the Architect itself: the Altar's steward mines essence and never received a hand-over"""
    ALT = "ninth-altar"

    def actx(self, talc=14_405_818, now=10_000):
        bots = [bot("Talc", self.ALT, "Mule", "swarm-rc-0"), bot("Ned Sunstone", self.ALT, "Miner", "swarm-rc-0")]
        bots[0]["status"]["bank"] = {"bodyrune": talc}
        ws = [work("blast-furnace", [asp(self.ALT, "bodyrune", 62_000)]), work("abyss-essence-pouches", [asp(self.ALT, "bodyrune", 380_000)])]
        s = state(bots=[("Ned Sunstone", [(559, 400_000)])])
        return {"works": ws, "factions": [{"metadata": {"name": self.ALT}, "spec": {"steward": {"account": "Ned Sunstone"}}}],
                "bots": bots, "states": {"swarm-rc": s}, "now": now}

    def test_the_mule_delivers_direct_and_the_stewards_stuck_entries_step_aside(self):
        prev = {"issued": [
            {"from": "Talc", "to": "Ned Sunstone", "items": [{"item": "bodyrune", "n": 296_000}], "tag": "stw-ninth-altar-00016", "at": 9_500, "base": 14_405_818},
            {"from": "Ned Sunstone", "items": [{"item": "bodyrune", "n": 62_000}], "work": "blast-furnace", "tag": "stw-ninth-altar-00017", "at": 9_500, "base": 0}],
            "book": {}, "nextSeq": 18}
        r = st.plan_house(self.ALT, self.actx(), prev, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [])
        self.assertEqual([(e["from"], e.get("to"), e["items"][0]["n"], e["work"]) for e in r["deliver"]], [("Talc", None, 62_000, "blast-furnace")])
        self.assertEqual(sorted(e["tag"] for e in r["dropped"]), ["stw-ninth-altar-00016", "stw-ninth-altar-00017"])
        self.assertEqual([e["tag"] for e in r["issued"]], [r["deliver"][0]["tag"]])
        self.assertEqual(r["deliver"][0]["pod"], "swarm-rc")
        # the steward's dropped Architect entry goes back on its book; Talc's never touches it
        self.assertEqual(r["book"], {"bodyrune": 62_000})
        # it lands: settled, the next Work's entry goes, still from Talc, and the book is unchanged
        c = self.actx(talc=14_343_818, now=10_600); c["works"][0]["status"]["delivered"] = {f"{self.ALT}/bodyrune": 62_000}
        r2 = st.plan_house(self.ALT, c, r, ITEMS, lv={})
        self.assertEqual(r2["settled"][0]["from"], "Talc")
        self.assertEqual([(e["from"], e["items"][0]["n"], e["work"]) for e in r2["deliver"]], [("Talc", 380_000, "abyss-essence-pouches")])
        self.assertEqual(r2["book"], {"bodyrune": 62_000})
        # never seen: it expires, and the steward's book is still unchanged
        c3 = self.actx(talc=14_343_818, now=10_600 + st.SETTLE_S + 1); c3["works"][0]["status"]["delivered"] = {f"{self.ALT}/bodyrune": 62_000}
        r3 = st.plan_house(self.ALT, c3, r2, ITEMS, lv={})
        self.assertEqual([e["from"] for e in r3["expired"]], ["Talc"])
        self.assertEqual(r3["book"], {"bodyrune": 62_000})


class SetAside(unittest.TestCase):
    def test_the_smiths_bank_over_the_floor_is_collectable_its_pack_and_a_carrier_are_not(self):
        bots = BOTS + [bot("Tia Turner", CH, "Carrier"), bot("Una Wright", CH, "Smith")]
        banks = {"Zed Cooper": 8588, "Una Wright": 2102, "Tia Turner": 2856}
        for b in bots:
            if b["spec"]["account"] in banks: b["status"]["bank"] = {"steel_bar": banks[b["spec"]["account"]]}
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state(bars={"steel": 10_690})}), {}, ITEMS, lv={})
        # it goes straight to the Architect (no hand-over to the steward that would park the Smith at the booth)
        self.assertEqual(r["consolidate"], [])
        self.assertEqual([(e["from"], e.get("to"), e["items"][0]["n"]) for e in r["deliver"]], [("Zed Cooper", None, 8588 - st.SMITH_FLOOR["steel_bar"])])
        # the fleet.qm.bars aggregate is the Smiths' banks summed: not counted again once status.bank names them
        self.assertEqual(r["stock"]["steel_bar"]["total"], 8588 + 2102 + 2856)
        # in flight: kept, not re-sent, not cancelled as working stock
        r2 = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}, now=10_300), r, ITEMS, lv={})
        self.assertEqual([e["tag"] for e in r2["issued"]], [r["deliver"][0]["tag"]]); self.assertEqual(r2["dropped"], [])
        # a Smith whose bank is under the floor gives nothing
        bots[3]["status"]["bank"] = {"steel_bar": 3000}
        r3 = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        self.assertNotIn("Zed Cooper", [e["from"] for e in r3["issued"]])


class TollPile(unittest.TestCase):
    """the Quartermaster's toll pile (swarm tollpile.rs): its bars and ore are house stock it delivers direct"""
    def bots(self, qm_bank, smiths=None):
        bots = BOTS + [bot("Ada Smith", CH, "Quartermaster"), bot("Una Wright", CH, "Smith")]
        for b in bots:
            a = b["spec"]["account"]
            if a == "Ada Smith": b["status"]["bank"] = qm_bank
            elif a in (smiths or {}): b["status"]["bank"] = smiths[a]
        return bots

    def test_the_pile_goes_direct_to_the_architect(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        bots = self.bots({"steel_bar": 7_500}, {"Una Wright": {"steel_bar": 300}, "Zed Cooper": {"steel_bar": 7_578}})
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [])
        # the larger direct holder goes first, one entry per item in flight; the pile isn't working stock
        self.assertEqual([(e["from"], e.get("to"), e["items"][0]["n"]) for e in r["deliver"]], [("Ada Smith", None, 7_500)])
        bots = self.bots({"steel_bar": 2_000}, {"Una Wright": {"steel_bar": 300}, "Zed Cooper": {"steel_bar": 7_578}})
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["items"][0]["n"], e["work"]) for e in r["deliver"]], [("Zed Cooper", 7_578 - st.SMITH_FLOOR["steel_bar"], "blast-furnace")])
        self.assertEqual(r["reserve"], {"steel_bar": 5_878}, "the house's 9,878 over the 4,000 kept")
        # the Quartermaster's smelting ore is never a giver
        self.assertEqual(st.giveable({"account": "Ada Smith", "item": "coal", "n": 900, "src": "pack"}, {"Ada Smith": "Quartermaster"}, set()), 0)

    def test_a_pile_entry_in_flight_is_not_dropped_as_working_stock(self):
        ws = [work("blast-furnace", [asp(CH, "steel_bar", 9000)])]
        bots = self.bots({"steel_bar": 7_500}, {"Zed Cooper": {"steel_bar": 4_000}})
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        self.assertEqual([e["from"] for e in r["deliver"]], ["Ada Smith"])
        r2 = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}, now=10_300), r, ITEMS, lv={})
        self.assertEqual(r2["dropped"], []); self.assertEqual([e["tag"] for e in r2["issued"]], [r["deliver"][0]["tag"]])

    def test_the_mithril_ore_reserve_yields_the_ore_the_bar_row_needs(self):
        ws = [work("blast-furnace", [asp(CH, "mithril_ore", 2500, "stretch")]), work("abyss-essence-pouches", [asp(CH, "mithril_bar", 390)])]
        bots = self.bots({"mithril_ore": 1_004, "mithril_bar": 100}, {"Una Wright": {"mithril_bar": 635}})
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        # bars: 735 held against 500 kept + 390 owed = 155 to smelt, so 155 ore stay spendable
        self.assertEqual(r["reserve"]["mithril_ore"], 1_004 - 155)
        self.assertEqual(r["reserve"]["mithril_bar"], 235)
        ore = [e for e in r["deliver"] if e["items"][0]["item"] == "mithril_ore"]
        self.assertEqual([(e["from"], e["items"][0]["n"]) for e in ore], [("Ada Smith", 1_004 - 155)])
        self.assertFalse([e for e in r["deliver"] if e["items"][0]["item"] == "mithril_bar"], "100 in the pile is under the 390 a trip is worth")
        # bars made: nothing yields any more
        bots = self.bots({"mithril_ore": 1_004, "mithril_bar": 390}, {"Una Wright": {"mithril_bar": 500}})
        r = st.plan_house(CH, ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv={})
        self.assertEqual(r["reserve"]["mithril_ore"], 1_004)
        self.assertIn(("Ada Smith", 390), [(e["from"], e["items"][0]["n"]) for e in r["deliver"] if e["items"][0]["item"] == "mithril_bar"])

    def test_the_first_runite_ore_is_the_keystone(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")]), work("blast-furnace", [asp(CH, "runite_bar", 1, "keystone")])]
        r = st.plan_house(CH, ctx(ws, self.bots({"runite_ore": 1}), {"swarm": state()}), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["items"][0]["item"], e["items"][0]["n"], e["work"]) for e in r["deliver"]], [("Ada Smith", "runite_ore", 1, "castle-wars")])


class Control(unittest.TestCase):
    def test_merge_keeps_other_entries_and_releases_old_reserves(self):
        rec = {"issued": [{"from": "Edda Reeve", "items": [{"item": "steel_bar", "n": 5}], "tag": "stw-falador-charter-00009", "pod": "swarm", "at": 0, "base": 0}],
               "works": [{"item": "steel_bar"}], "reservePods": {"swarm": {"steel_bar": 100}}, "prevReserveItems": {"swarm": ["swordfish"]}}
        cur = {"swarm": {"deliver": [{"from": "X", "tag": "hand"}, {"from": "Tuff", "tag": "stw-iron-oath-00001"},
                                     {"from": "Old", "tag": "stw-falador-charter-00001"}]}}
        p = st.control_patches({CH: rec}, cur, {CH: "Edda Reeve"}, [CH])["swarm"]
        self.assertEqual([e["tag"] for e in p["deliver"]], ["hand", "stw-iron-oath-00001", "stw-falador-charter-00009"])
        self.assertEqual(p["reserve"], {"steel_bar": 100, "swordfish": 0})
        self.assertEqual(p["steward"], {CH: "Edda Reeve"})
        self.assertNotIn("pod", p["deliver"][-1]); self.assertNotIn("base", p["deliver"][-1])

    def test_a_consolidation_meets_at_the_givers_nearest_bank(self):
        """Ned Smith at the fishing guild gives at Ardougne (not Edgeville over White Wolf Mountain, 2026-11-28); a live entry
        issued without a bank gets one; an unknown position leaves it to the Edgeville default"""
        banks = st.banks_table()
        self.assertEqual(len(banks), 8)
        self.assertEqual(dict(banks)["edgeville"], (3095, 3489))
        self.assertEqual(st.meeting_bank([2586, 3418, 0], banks), "ardougne")
        self.assertEqual(st.meeting_bank([3093, 9891, 0], banks), "edgeville", "a dungeon tile: the ground above")
        self.assertIsNone(st.meeting_bank(None, banks))
        ws = [work("blast-furnace", [asp(CH, "swordfish", 5_000)])]
        s = state(bots=[("Ned Smith", [(SWORD + 1, 2_000)]), ("Edda Reeve", [])])
        for b in s["fleet"]["bots"]: b["pos"] = {"Ned Smith": [2586, 3418, 0], "Edda Reeve": [3093, 3491, 0]}[b["name"]]
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["bank"]) for e in r["consolidate"]], [("Ned Smith", "ardougne")])
        ps = st.control_patches({CH: r}, {}, {CH: "Edda Reeve"}, [CH])
        self.assertEqual(ps["swarm"]["deliver"][0]["bank"], "ardougne", "the bank reaches the control file")
        old = {**r["consolidate"][0]}; old.pop("bank")
        r2 = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}, now=10_060), {"issued": [old], "nextSeq": 2}, ITEMS, lv={})
        self.assertEqual([e.get("bank") for e in r2["issued"] if e.get("to")], ["ardougne"])

    def test_consolidation_goes_to_both_pods(self):
        rec = {"issued": [{"from": "Bo Chandl", "to": "Tuff", "items": [{"item": "big_bones", "n": 900}], "tag": "stw-iron-oath-00003",
                           "pod": "swarm", "rpod": "swarm-rc", "at": 0, "base": 900}],
               "works": [{"item": "big_bones"}], "reservePods": {}, "prevReserveItems": {}}
        ps = st.control_patches({"iron-oath": rec}, {}, {"iron-oath": "Tuff"}, ["iron-oath"])
        for pod in ("swarm", "swarm-rc"):
            self.assertEqual([e["tag"] for e in ps[pod]["deliver"]], ["stw-iron-oath-00003"], pod)
            self.assertEqual(ps[pod]["deliver"][0]["to"], "Tuff"); self.assertNotIn("rpod", ps[pod]["deliver"][0])

    def test_sts_of(self):
        self.assertEqual(st.sts_of("swarm-rc-0"), "swarm-rc"); self.assertEqual(st.sts_of("swarm-0"), "swarm"); self.assertIsNone(st.sts_of(None))


class Requests(unittest.TestCase):
    def test_training_below_the_gate_job_above_and_asks_merged(self):
        ws = [work("blast-furnace", [asp(CH, "runite_bar", 1, "keystone")]), work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        lv = {CH: {"smith": (85, "Zed Cooper"), "mine": (77, "Bram Miller")}}
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}), {}, ITEMS, lv=lv)
        self.assertEqual([(q["type"], q["item"]) for q in r["requests"]], [("job", "runite_bar"), ("training", "runite_ore")])
        reqs = st.merge_requests([{"type": "ask", "item": "bow_string", "n": 1, "to": CH, "for": "magic_longbow"},
                                  {"type": "ask", "item": "bow_string", "n": 1, "to": CH, "for": "yew_longbow"}])
        self.assertEqual(reqs, [{"type": "ask", "item": "bow_string", "n": 2, "to": CH, "for": ["magic_longbow", "yew_longbow"]}])

    def test_a_held_keystone_asks_for_nothing(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state(bots=[("Cy Chandl", [(451, 1)])])}), {}, ITEMS, lv={})
        self.assertEqual(r["requests"], [])


class Posts(unittest.TestCase):
    def test_events_and_texts(self):
        ws = [work("blast-furnace", [asp(CH, "runite_bar", 1, "keystone")], delivered={f"{CH}/runite_bar": 1}, landed=[f"{CH}/runite_bar"])]
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}), {"requests": [], "landed": []}, ITEMS, lv={CH: {"smith": (85, "Zed Cooper")}})
        kinds = [e["type"] for e in r["events"]]
        self.assertEqual(kinds, ["keystone"])
        t = st.post_text(r, r["events"][0], {CH: "The Falador Charter"}, {"blast-furnace": "The Blast Furnace"})
        self.assertIn("runite bar", t); self.assertLessEqual(len(t), 700)
        known = {"Charter", "Architect", "The", "Blast", "Furnace", "Mark"}
        self.assertEqual(st.check_canon(t, known), [])
        self.assertEqual(st.check_canon("We met Zanaris folk.", known), ["Zanaris"])

    def test_every_voice_fills_every_template(self):
        rec = {"house": None, "works": []}
        for h in st.VOICE:
            rec["house"] = h
            for ev in [{"type": "orders", "requests": [{"type": "training", "item": "runite_ore", "skill": "mine", "level": 85, "best": 77, "bots": 1}], "reserve": {"steel_bar": 13500}},
                       {"type": "delivery", "item": "steel_bar", "n": 9000, "work": "slayer"},
                       {"type": "keystone", "item": "magic_logs", "n": 5, "work": "farming"},
                       {"type": "ask", "to": CH, "items": [["bow_string", 2]], "for": ["yew_longbow"]}]:
                t = st.post_text(rec, ev, {CH: "The Falador Charter"}, {})
                self.assertTrue(t and t[0].isupper() and "{" not in t, (h, ev["type"], t))


if __name__ == "__main__":
    unittest.main()
