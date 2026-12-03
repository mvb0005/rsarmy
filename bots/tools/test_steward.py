#!/usr/bin/env python3
"""Tests for steward.py: the allocation rules, the reserve math, the delivery caps, the unique tags, the control merge,
the requests and the posts.  python3 bots/tools/test_steward.py"""
import datetime, importlib.util, os, unittest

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


def lvl(s, name, fish, pos=None, coins=0):
    """a fleet bot of the state with a Fishing level (fleet.bots[].levels = wc fish mine cook thieve smith), a position and coins"""
    for b in s["fleet"]["bots"]:
        if b["name"] == name:
            b["levels"] = [1, fish, 1, 1, 1, 1]; b["pos"] = pos or [2586, 3418, 0]
            if coins: b["inv"] = list(b["inv"]) + [(995, coins)]
    return s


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
        pan = lambda n: {"swarm": lvl(state(bots=[("Edda Reeve", [])], pantry={"owner": "Ned Smith", "cooked": {"swordfish": n}}), "Edda Reeve", 70)}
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

    def test_a_keystone_held_only_as_working_stock_keeps_its_hunt_order(self):
        """2026-12-02: Ada Steel's own rune scimitar (a Duelist: working stock, never a giver) closed the fire giants order: 'held >= owed'"""
        bots = BOTS + [bot("Ada Steel", OATH, "Duelist")]
        bots[-1]["status"]["bank"] = {"rune_scimitar": 1}
        ws = [work("castle-wars", [asp(OATH, "rune_scimitar", 1, "keystone")])]
        lv = {OATH: {"attack": (70, "Ada Steel")}}
        r = st.plan_house(OATH, oath_ctx(ws, bots, {"swarm": state()}), {}, ITEMS, lv=lv)
        self.assertEqual([(q["type"], q["job"], q["site_key"]) for q in r["requests"] if q["item"] == "rune_scimitar"], [("job", "Duelist", ["firegiants"])])
        # one in a non-working account's bank (a runner or a Fisher) is collectable: no order
        bots2 = BOTS + [bot("Gwen Miller", OATH, "Fisher")]
        bots2[-1]["status"]["bank"] = {"rune_scimitar": 1}
        r2 = st.plan_house(OATH, oath_ctx(ws, bots2, {"swarm": state()}), {}, ITEMS, lv=lv)
        self.assertEqual([q for q in r2["requests"] if q["item"] == "rune_scimitar"], [])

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


class Wood(unittest.TestCase):
    """the wood tolls (swarm wood.rs): a Woodcutter's banked maples and magic logs and the Bowyer's strung bow go direct"""
    GW = "greenwardens"

    def wctx(self, banks):
        bots = [bot("Lena Reeve", self.GW, "Woodcutter", "swarm-wood-0"), bot("Ada Hewer", self.GW, "Woodcutter", "swarm-wood-0"),
                bot("Bo Hewer", self.GW, "Woodcutter", "swarm-wood-0"), bot("Kai Tanner", self.GW, "Woodcutter", "swarm-wood-0")]
        for b in bots:
            if b["spec"]["account"] in banks: b["status"]["bank"] = banks[b["spec"]["account"]]
        ws = [work("farming", [asp(self.GW, "maple_logs", 2000, "stretch"), asp(self.GW, "magic_logs", 5, "keystone"),
                               asp(self.GW, "magic_longbow", 1, "keystone")]),
              work("castle-wars", [asp(self.GW, "yew_longbow", 1, "keystone")])]
        return {"works": ws, "factions": [{"metadata": {"name": self.GW}, "spec": {"steward": {"account": "Lena Reeve"}}}],
                "bots": bots, "states": {"swarm-wood": state()}, "now": 10_000}

    def test_banked_wood_delivers_direct_and_a_keystone_is_worth_a_trip_at_one(self):
        r = st.plan_house(self.GW, self.wctx({"Ada Hewer": {"maple_logs": 700}, "Bo Hewer": {"maple_logs": 300, "magic_logs": 3},
                                              "Kai Tanner": {"yew_longbow": 1}}), {}, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [], "no hand-over to the steward")
        got = sorted((e["from"], e["items"][0]["item"], e["items"][0]["n"], e["work"]) for e in r["deliver"])
        self.assertEqual(got, [("Ada Hewer", "maple_logs", 700, "farming"), ("Bo Hewer", "magic_logs", 3, "farming"),
                               ("Kai Tanner", "yew_longbow", 1, "castle-wars")])
        self.assertTrue(all("to" not in e for e in r["deliver"]))

    def test_the_bowyer_makes_its_own_bowstrings(self):
        r = st.plan_house(self.GW, self.wctx({}), {}, ITEMS, lv={self.GW: {"fletch": (80, "Kai Tanner")}})
        asks = [q for q in r["requests"] if q["type"] == "ask"]
        self.assertEqual(asks, [], "no bowstring ask to the Charter")
        self.assertIn(("training", "bow_string"), [(q["type"], q["item"]) for q in r["requests"]])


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


class Altar(unittest.TestCase):
    """the N-altar line (altar.rs): a crafter's runes go direct to the Architect, and a crafter without its talisman is
    handed one from whoever banks it"""
    ALT = "ninth-altar"

    def actx(self, view, now=10_000, fire_bank=None):
        bots = [bot("Ada Fire", self.ALT, "Altar", "swarm-rc-0"), bot("Ned Sunstone", self.ALT, "Miner", "swarm-rc-0"),
                bot("Sol Steel", OATH, "Duelist", "swarm-0"), bot("Ula Steel", OATH, "Duelist", "swarm-0")]
        bots[0]["status"]["bank"] = fire_bank or {}
        bots[2]["status"]["bank"] = {"earth_talisman": 35}
        bots[3]["status"]["bank"] = {"earth_talisman": 46}
        ws = [work("abyss-essence-pouches", [asp(self.ALT, "firerune", 18_000, "stretch")])]
        rc = state(); rc["altars"] = {"Ada Fire": view}
        sw = state(bots=[("Ula Steel", [])]); sw["fleet"]["bots"][0]["pos"] = [3253, 3420, 0]
        return {"works": ws, "factions": [{"metadata": {"name": self.ALT}, "spec": {"steward": {"account": "Ned Sunstone"}}}],
                "bots": bots, "states": {"swarm-rc": rc, "swarm": sw}, "now": now}

    def test_an_altar_crafter_delivers_its_runes_direct(self):
        c = self.actx({"site": "fire", "talisman": True}, fire_bank={"firerune": 2_400})
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv={})
        self.assertEqual(r["consolidate"], [], "never to the steward in the essence mine")
        self.assertEqual([(e["from"], e.get("to"), e["items"][0]["n"]) for e in r["deliver"]], [("Ada Fire", None, 2_400)])

    def test_the_owner_pods_altar_view_wins_over_another_pods_default(self):
        c = self.actx({"site": "fire", "talisman": True, "level": 89})
        c["bots"][0]["status"]["owner"] = "swarm-rc-0"
        c["states"]["swarm-wood"] = state(); c["states"]["swarm-wood"]["altars"] = {"Ada Fire": {"site": "fire", "level": 0}}
        self.assertEqual(st.altar_crafters(c)["Ada Fire"][1].get("level"), 89)

    def test_the_fed_owner_gets_the_next_lines_talisman_ahead_once(self):
        c = self.actx({"site": "fire", "talisman": True, "fed": True, "spare_ok": True, "spare": None})
        c["bots"][2]["status"]["bank"] = {"earth_talisman": 35, "water_talisman": 54}
        out, notes = st.spare_moves(c, [], 10_000)
        self.assertEqual([(e["from"], e["to"], e["obj"], e["site"]) for e in out], [("Sol Steel", "Ada Fire", 1444, "water")], notes)
        # in flight: kept, not duplicated
        again, _ = st.spare_moves(c, out, 10_100)
        self.assertEqual(again, out)
        # the owner reports it carries one: settled
        c["states"]["swarm-rc"]["altars"]["Ada Fire"]["spare"] = "water"
        self.assertEqual(st.spare_moves(c, out, 10_200)[0], [])
        # the water line has no slot (food), a trainee is not fed: nothing
        for v in ({"site": "water", "fed": True, "spare_ok": False}, {"site": "fire", "fed": False, "spare_ok": False}):
            self.assertEqual(st.spare_moves(self.actx(v), [], 10_000)[0], [])

    def test_the_fed_strong_crafter_delivers_in_lumps_a_trainee_as_before(self):
        small = self.actx({"site": "fire", "talisman": True, "level": 89}, fire_bank={"firerune": 1_600})
        self.assertEqual(st.plan_house(self.ALT, small, {}, ITEMS, lv={})["deliver"], [], "1,600 of the strong crafter's 10k/h is not worth a 6 min round trip")
        big = self.actx({"site": "fire", "talisman": True, "level": 89}, fire_bank={"firerune": 6_100})
        self.assertEqual([e["items"][0]["n"] for e in st.plan_house(self.ALT, big, {}, ITEMS, lv={})["deliver"]], [6_100])
        trainee = self.actx({"site": "fire", "talisman": True, "level": 21}, fire_bank={"firerune": 600})
        self.assertEqual([e["items"][0]["n"] for e in st.plan_house(self.ALT, trainee, {}, ITEMS, lv={})["deliver"]], [600], "a trainee's few hundred still go")
        last = self.actx({"site": "fire", "talisman": True, "level": 89}, fire_bank={"firerune": 1_600})
        last["works"] = [work("abyss-essence-pouches", [asp(self.ALT, "firerune", 1_500, "stretch")])]
        self.assertEqual([e["items"][0]["n"] for e in st.plan_house(self.ALT, last, {}, ITEMS, lv={})["deliver"]], [1_500], "the row's remainder goes whole (what is owed)")

    def test_a_strong_crafter_under_its_lump_is_neither_consolidated_nor_delivered(self):
        c = self.actx({"site": "fire", "talisman": True, "level": 89}, fire_bank={"firerune": 1_650})
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv={})
        self.assertEqual((r["consolidate"], r["deliver"]), ([], []), "it waits at its line")
        stale = {"from": "Ada Fire", "to": "Ned Sunstone", "items": [{"item": "firerune", "n": 1_650}], "tag": "stw-x", "at": 9_900, "base": 0, "pod": "swarm-rc", "bank": "seers"}
        r2 = st.plan_house(self.ALT, c, {"issued": [stale]}, ITEMS, lv={})
        self.assertEqual(r2["consolidate"], [], "a hand-over issued before the lump rule is dropped (cancelled)")
        self.assertEqual([e["tag"] for e in r2["dropped"]], ["stw-x"])

    def test_a_stretch_row_that_banked_a_few_keeps_its_production_order(self):
        """2026-12-02: 191 of 18,000 fire banked, `total == 0` was false, so the Crafter order closed and the line went with it"""
        c = self.actx({"site": "fire", "talisman": True}, fire_bank={"firerune": 191})
        c["bots"][0]["status"]["job"] = "Miner"          # not a direct giver: its 191 is a pile, not a delivery
        lv = {self.ALT: {"rc": (89, "Quartz")}}
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv=lv)
        jobs = [q for q in r["requests"] if q["type"] == "job" and q["item"] == "firerune"]
        self.assertEqual(len(jobs), 1, "a job order stays open while the house holds less than it owes")
        self.assertEqual((jobs[0]["job"], jobs[0]["site_key"], jobs[0]["n"]), ("Crafter", ["fire"], 18_000 - 191))
        # held >= owed is delivery-pending (the direct giver / hand-over carries it), not a production order
        c2 = self.actx({"site": "fire", "talisman": True}, fire_bank={"firerune": 18_000})
        r2 = st.plan_house(self.ALT, c2, {}, ITEMS, lv=lv)
        self.assertEqual([q for q in r2["requests"] if q["item"] == "firerune"], [])

    def test_an_altar_order_is_ready_only_while_its_talisman_exists(self):
        c = self.actx({"site": "fire", "talisman": False, "want": "a fire talisman"})
        self.assertEqual(st.altar_ready(c), {"fire": False, "earth": True, "water": False})   # the Steels bank 81 earth talismans
        c2 = self.actx({"site": "fire", "talisman": True})
        self.assertTrue(st.altar_ready(c2)["fire"])                                          # its crafter holds one
        rec = {"house": self.ALT, "altarReady": st.altar_ready(c),
               "requests": [{"type": "job", "item": i, "job": "Crafter", "bots": 1, "level": 9, "site_key": [k]} for i, k in
                            (("firerune", "fire"), ("earthrune", "earth"))]}
        self.assertEqual({o["item"]: o["ready"] for o in st.open_orders(rec)}, {"firerune": False, "earthrune": True})
        self.assertEqual(st.GAPS["waterrune"]["site_key"], ["water"])

    def test_a_crafter_wanting_its_talisman_gets_one_from_the_biggest_bank_once(self):
        v = {"site": "earth", "talisman": False, "want": "a earth talisman"}
        moves, notes = st.talisman_moves(self.actx(v), [], 10_000)
        self.assertEqual([(e["from"], e["to"], e["obj"], e["n"], e["pod"], e["rpod"], e.get("bank")) for e in moves],
                         [("Ula Steel", "Ada Fire", 1440, 1, "swarm", "swarm-rc", "varrock east")])
        # in flight: not issued again; settled once the crafter reports it; re-issued after TAL_SETTLE_S
        again, _ = st.talisman_moves(self.actx(v), moves, 10_060)
        self.assertEqual([e["tag"] for e in again], [moves[0]["tag"]])
        done, _ = st.talisman_moves(self.actx({**v, "talisman": True, "want": None}), moves, 10_120)
        self.assertEqual(done, [])
        late, _ = st.talisman_moves(self.actx(v, now=10_000 + st.TAL_SETTLE_S + 1), moves, 10_000 + st.TAL_SETTLE_S + 1)
        self.assertEqual(len(late), 1); self.assertNotEqual(late[0]["tag"], moves[0]["tag"])
        # waiting on a level, not a talisman: nothing moves; no holder: a note
        self.assertEqual(st.talisman_moves(self.actx({"site": "earth", "talisman": False, "want": "Runecraft 3/9"}), [], 10_000)[0], [])
        m, n = st.talisman_moves(self.actx({"site": "fire", "talisman": False, "want": "a fire talisman"}), [], 10_000)
        self.assertEqual(m, []); self.assertIn("no bank shows one", n[0])
        # the biggest holder offline (retired): the next bank gives
        c = self.actx(v); c["bots"][3]["status"]["phase"] = "Offline"
        self.assertEqual([e["from"] for e in st.talisman_moves(c, [], 10_000)[0]], ["Sol Steel"])
        # into both pods' handover keys, hand-written entries kept
        rec = {"issued": [], "works": [], "reservePods": {}, "prevReserveItems": {}, "talismans": moves}
        ps = st.control_patches({self.ALT: rec}, {"swarm": {"handover": [{"from": "Fen Steel", "to": "Quartz", "obj": 1462, "n": 1}]}},
                                {self.ALT: "Ned Sunstone"}, [self.ALT])
        self.assertEqual([e.get("tag") for e in ps["swarm"]["handover"]], [None, moves[0]["tag"]])
        self.assertEqual([e["tag"] for e in ps["swarm-rc"]["handover"]], [moves[0]["tag"]])
        self.assertNotIn("at", ps["swarm-rc"]["handover"][0])

    def test_the_charter_asks_its_diggers_for_clay_while_the_potter_needs_it(self):
        """no Digger site mined clay and the Quartermaster held 0 notes: the Charter's record carries an open Digger order for the clay sites,
        and it reaches the pods' `orders` control key with the Charter as its house"""
        def ctx(view, stock=0):
            return {"states": {"swarm": {"fleet": {"qm": {"stock": {"clay": stock}}}}, "swarm-rc": {"potters": {"Pebble": view}}}}
        sites = ["clay_rimmington"]
        v = {"level": 20, "xp": 25_000, "bank_clay": 100}
        r = st.clay_request(ctx(v), sites)
        self.assertEqual((r["type"], r["item"], r["job"], r["skill"], r["level"], r["bots"], r["site_key"]),
                         ("job", "clay", "Digger", "mine", 1, st.CLAY_DIGGERS, sites))
        self.assertEqual(r["n"], (st.CLAY_XP_46 - 25_000) // st.CLAY_XP + 1 - 100, "bowls to Crafting 46, less the trainer's bank")
        self.assertTrue(2200 < r["n"] < 2500, "~2.4k clay for Bloodstn's 25k xp (iteration 10)")
        # covered by the Quartermaster's notes and the trainer's bank, the potter done, no trainer, or no clay site on main: no order
        self.assertIsNone(st.clay_request(ctx(v, stock=st.CLAY_KEEP + r["n"]), sites))
        self.assertIsNone(st.clay_request(ctx({**v, "level": 46, "xp": st.CLAY_XP_46}), sites))
        self.assertIsNone(st.clay_request({"states": {}}, sites))
        self.assertIsNone(st.clay_request(ctx(v), []))
        self.assertEqual(st.clay_request(ctx({"level": 1, "bank_clay": 0}), sites)["n"], 3800, "xp unseen: the whole climb")
        # through the Charter's plan and the control keys
        c = {**ctx(v), "works": [], "factions": [{"metadata": {"name": CH}, "spec": {"title": "The Falador Charter", "steward": {"account": "Edda Reeve"}}}],
             "bots": BOTS, "now": 10_000}
        rec = st.plan_house(CH, c, {}, ITEMS, lv={})
        got = [q for q in rec["requests"] if q["item"] == "clay"]
        self.assertEqual([q["site_key"] for q in got], [st.CLAY_SITES])
        oo = st.open_orders(rec)
        self.assertEqual([(o["house"], o["job"], o["site_key"], o["bots"], o["level"], o["item"]) for o in oo],
                         [(CH, "Digger", st.CLAY_SITES, st.CLAY_DIGGERS, 1, "clay")])
        ps = st.control_patches({CH: rec}, {"swarm": {}}, {CH: "Edda Reeve"}, [CH])
        self.assertEqual([(o["house"], o["site_key"]) for o in ps["swarm"]["orders"]], [(CH, st.CLAY_SITES)])

    def test_the_clay_sites_are_fleet_sites_and_one_digger_a_rock(self):
        import json
        sites = {x["name"]: x for x in json.load(open(os.path.join(st.ROOT, "bots/data/fleet-sites.json")))["sites"]}
        self.assertEqual(sorted(st.CLAY_SITES), sorted(n for n in sites if n.startswith("clay_")))
        self.assertEqual(st.CLAY_DIGGERS, sum(sites[n]["cap"] for n in st.CLAY_SITES))
        for n in st.CLAY_SITES: self.assertEqual((sites[n]["ore"], sites[n]["cert"], sites[n]["min"]), (434, 435, 1), n)

    def test_the_crafting_trainer_gets_clay_notes_from_the_quartermaster_once(self):
        """the ninth altar's craft trainer (swarm potter.rs) runs short of clay: the Quartermaster's notes come over by a raw hand-over"""
        def ctx(view, stock=4021):
            qm = {"spec": {"account": "Ada Smith", "job": "Quartermaster"}, "metadata": {"labels": {}}, "status": {"owner": "swarm-0", "phase": "Busy"}}
            return {"bots": [qm], "states": {"swarm": {"fleet": {"qm": {"stock": {"clay": stock}}, "bots": [{"name": "Ada Smith", "pos": [2946, 3368, 0]}]}},
                                             "swarm-rc": {"potters": {"Pebble": view}}}}
        v = {"level": 1, "bank_clay": 0}
        moves, notes = st.potter_moves(ctx(v), [], 10_000)
        self.assertEqual([(e["from"], e["to"], e["obj"], e["n"], e["noted"], e["pod"], e["rpod"], e["site"]) for e in moves],
                         [("Ada Smith", "Pebble", 434, st.CLAY_CHUNK, True, "swarm", "swarm-rc", "clay")])
        self.assertTrue(moves[0]["tag"].startswith(st.TAL_TAG), "rides the talisman hand-over keys")
        self.assertEqual(moves[0]["bank"], "falador west", "the trainer comes to the Quartermaster's desk")
        again, _ = st.potter_moves(ctx(v), moves, 10_060)
        self.assertEqual([e["tag"] for e in again], [moves[0]["tag"]], "in flight: not issued twice")
        self.assertEqual(st.potter_moves(ctx({**v, "bank_clay": 1200}), [], 10_000)[0], [], "stocked: nothing moves")
        self.assertEqual(st.potter_moves(ctx({**v, "bank_clay": None}), [], 10_000)[0], [], "bank unseen: nothing yet")
        m, n = st.potter_moves(ctx(v, stock=100), [], 10_000)
        self.assertEqual(m, []); self.assertIn("wants clay", n[0])
        # the pack is empty (each hand-in is banked at once) but the bank view shows 2,700: that is the stock
        c = ctx(v, stock=0); c["bots"][0]["status"]["bank"] = {"clay": 2_700}
        self.assertEqual([e["n"] for e in st.potter_moves(c, [], 10_000)[0]], [st.CLAY_CHUNK])
        late, _ = st.potter_moves(ctx(v), moves, 10_000 + st.TAL_SETTLE_S + 1)
        self.assertNotEqual(late[0]["tag"], moves[0]["tag"], "re-issued after the settle time")


class Casket(unittest.TestCase):
    """the cosmic talisman (abyss/Altar keystone): the Charter's Fishers cast the Big Net (swarm casket.rs), the talisman is the Altar's"""
    ALT = "ninth-altar"

    def ctx(self, fisher_bank=None):
        bots = BOTS + [bot("Ned Sunstone", self.ALT, "Miner", "swarm-rc-0"), bot("Iris Mason", CH, "Fisher")]
        if fisher_bank: bots[-1]["status"]["bank"] = fisher_bank
        ws = [work("abyss-essence-pouches", [asp(self.ALT, "cosmic_talisman", 1, "keystone")])]
        facs = [{"metadata": {"name": CH}, "spec": {"steward": {"account": "Edda Reeve"}}},
                {"metadata": {"name": self.ALT}, "spec": {"steward": {"account": "Ned Sunstone"}}}]
        return {"works": ws, "factions": facs, "bots": bots, "states": {"swarm": state(), "swarm-rc": state()}, "now": 10_000}

    def test_the_charter_orders_fishers_to_the_casket_site_until_a_talisman_exists(self):
        r = st.plan_house(CH, self.ctx(), {}, ITEMS, lv={})
        o = [q for q in r["requests"] if q["type"] == "job" and q["item"] == "cosmic_talisman"]
        self.assertEqual([(q["job"], q["site_key"], q["bots"], q["level"]) for q in o], [("Fisher", ["fish_casket_catherby"], 4, 16)])
        self.assertEqual([(x["house"], x["job"], x["site_key"], x["bots"]) for x in st.open_orders(r)], [(CH, "Fisher", ["fish_casket_catherby"], 4)])
        # one banked by a Fisher (anywhere): the order closes
        r2 = st.plan_house(CH, self.ctx({"cosmic_talisman": 1}), {}, ITEMS, lv={})
        self.assertEqual([q for q in r2["requests"] if q["item"] == "cosmic_talisman"], [])

    def test_a_fishers_talisman_is_the_altars_and_is_collected_for_it(self):
        c = self.ctx({"cosmic_talisman": 1})
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv={})
        self.assertEqual(r["stock"]["cosmic_talisman"]["total"], 1)
        self.assertEqual([q for q in r["requests"] if q["type"] != "ask"], [])
        self.assertEqual([(e["from"], e["items"][0]["item"]) for e in r["consolidate"]], [("Iris Mason", "cosmic_talisman")])
        # an altar crafter that reaches the bank receives it (it then delivers direct), not the essence-mining steward
        c["bots"].append(bot("Ada Fire", self.ALT, "Altar", "swarm-rc-0"))
        c["states"]["swarm-rc"]["bots"].append({"name": "Ada Fire", "pos": [2940, 3370, 0]})
        c["states"]["swarm"]["fleet"]["bots"].append({"name": "Iris Mason", "inv": [], "job": "x", "pos": [2843, 3432, 0]})
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["to"]) for e in r["consolidate"]], [("Iris Mason", "Ada Fire")])
        # it is not the Charter's: no stock of the Charter's
        rc = st.plan_house(CH, c, {}, ITEMS, lv={})
        self.assertNotIn("cosmic_talisman", rc["stock"])

    def test_the_law_talisman_a_steel_banks_is_the_altars_and_collected_from_the_duelist(self):
        """Troll Stronghold's reward: a Duelist's bank (working stock for everything else) hands a keystone talisman over; the rune scimitar it keeps"""
        c = self.ctx()
        c["bots"].append(bot("Ned Steel", OATH, "Duelist")); c["bots"][-1]["status"]["bank"] = {"law_talisman": 1, "rune_scimitar": 1}
        c["works"] = [work("abyss-essence-pouches", [asp(self.ALT, "law_talisman", 1, "keystone")])]
        r = st.plan_house(self.ALT, c, {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["items"][0]["item"]) for e in r["consolidate"]], [("Ned Steel", "law_talisman")])
        self.assertEqual([q for q in r["requests"] if q["type"] != "ask"], [], "held and collectable: no order")
        # the next run keeps that hand-over live (it was dropped as "a giver that is working stock now" and re-issued from the other holder every run,
        # cancelling Ned Steel and Onyx mid-trade, 2026-12-03)
        # two holders: the one nearest an east bank gives, and it meets there (Ivo Steel at Burthorpe would have met at Seers: REFUSED for the crafter)
        c2 = {**c, "bots": c["bots"] + [bot("Ivo Steel", OATH, "Duelist")]}
        c2["bots"][-1]["status"]["bank"] = {"law_talisman": 1}
        c2["states"]["swarm"]["fleet"]["bots"] += [{"name": "Ivo Steel", "inv": [], "job": "x", "pos": [2856, 3525, 0]}, {"name": "Ned Steel", "inv": [], "job": "x", "pos": [2947, 3370, 0]}]
        rr = st.plan_house(self.ALT, c2, {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["bank"]) for e in rr["consolidate"]], [("Ned Steel", "falador west")])
        # a live entry that meets at Seers is dropped and replanned east
        seers = {"from": "Ivo Steel", "to": "Ada Fire", "items": [{"item": "law_talisman", "n": 1}], "tag": "stw-ninth-altar-00099", "at": 9_900, "base": 1, "pod": "swarm", "bank": "seers"}
        rs = st.plan_house(self.ALT, c2, {"issued": [seers], "nextSeq": 100}, ITEMS, lv={})
        self.assertEqual([e["tag"] for e in rs["dropped"]], ["stw-ninth-altar-00099"])
        self.assertEqual([(e["from"], e["bank"]) for e in rs["consolidate"]], [("Ned Steel", "falador west")])
        r2 = st.plan_house(self.ALT, {**c, "now": c["now"] + 600}, r, ITEMS, lv={})
        self.assertEqual([e["tag"] for e in r2["issued"]], [e["tag"] for e in r["issued"]]); self.assertEqual(r2["dropped"], [])
        c["works"] = [work("castle-wars", [asp(OATH, "rune_scimitar", 1, "keystone")])]
        ro = st.plan_house(OATH, c, {}, ITEMS, lv={OATH: {"attack": (70, "Ned Steel")}})
        self.assertEqual([e for e in ro["consolidate"] if e["items"][0]["item"] == "rune_scimitar"], [], "the scimitar stays working stock")


class MageSupply(unittest.TestCase):
    def test_the_magic_trainer_is_topped_up_with_runes_and_food_from_banks_that_are_not_working_stock(self):
        def bot(a, job, bank, phase="Busy"):
            return {"spec": {"account": a, "job": job}, "metadata": {"labels": {}}, "status": {"owner": "swarm-0", "phase": phase, "job": job, "bank": bank}}
        bots = [bot("Fish", "Fisher", {"chaosrune": 839, "swordfish": 60}), bot("Gwen", "Carrier", {"chaosrune": 2242}), bot("Steel", "Duelist", {"chaosrune": 900}),
                bot("Miner", "Miner", {"airrune": 300000}), bot("Quartz", "Crafter2", {"airrune": 5000000}), bot("Cook", "Cook", {"swordfish": 37000}), bot("Far", "Fisher", {"chaosrune": 5000})]
        view = {"level": 20, "bank_chaos": 0, "bank_air": 0, "bank_mind": 0, "bank_food": 0}
        ctx = {"bots": bots, "states": {"swarm-rc": {"mages": {"Mage": view}}, "swarm": {"fleet": {"bots": [{"name": "Fish", "pos": [2946, 3368, 0]}, {"name": "Far", "pos": [2655, 3283, 0]}]}}}}
        moves, notes = st.mage_moves(ctx, [], 10_000)
        got = {e["site"]: (e["from"], e["n"], e["to"], e["pod"], e["rpod"], e["noted"]) for e in moves}
        self.assertEqual(got["mage-chaosrune"], ("Fish", 839, "Mage", "swarm", "swarm-rc", False), "the nearest big holder: not the Carrier, not Far (Ardougne: too far to walk)")
        self.assertEqual(got["mage-airrune"][:3], ("Miner", 30000, "Mage"), "not the Crafter2 (the army's air)")
        self.assertEqual(got["mage-swordfish"][:2], ("Fish", 25))
        self.assertEqual(got["mage-chaosrune"][0], "Fish")
        self.assertNotIn("mage-mindrune", got, "past 17 it casts bolts: no mind runes")
        self.assertTrue(all(e["tag"].startswith(st.TAL_TAG) for e in moves))
        again, _ = st.mage_moves(ctx, moves, 10_060)
        self.assertEqual([e["tag"] for e in again][:len(moves)], [e["tag"] for e in moves], "in flight: not issued twice (a second chaos entry may join)")
        self.assertEqual(len(again), len(moves) + 1)
        stocked = {**view, "bank_chaos": 900, "bank_air": 9000, "bank_food": 20}
        ctx["states"]["swarm-rc"]["mages"]["Mage"] = stocked
        self.assertEqual(st.mage_moves(ctx, [], 10_000)[0], [])
        ctx["states"]["swarm-rc"]["mages"]["Mage"] = {**view, "level": 3, "bank_chaos": None, "bank_mind": 0, "bank_air": 9000, "bank_food": 20}
        self.assertEqual(st.mage_moves(ctx, [], 10_000)[0], [], "bank unseen: nothing yet")
        ctx["states"]["swarm-rc"]["mages"]["Mage"] = {**view, "level": 3, "bank_chaos": 0, "bank_air": 9000, "bank_food": 20}
        m, n = st.mage_moves(ctx, [], 10_000)
        self.assertEqual(m, []); self.assertIn("mindrune", n[0])


class FletchFunnel(unittest.TestCase):
    def test_the_bowyer_is_fed_noted_logs_best_xp_first_one_chunk_at_a_time(self):
        def bot(a, job, bank, phase="Busy"):
            return {"spec": {"account": a, "job": job}, "metadata": {"labels": {}}, "status": {"owner": "swarm-wood-0", "phase": phase, "job": job, "bank": bank}}
        bots = [bot("Kai", "Woodcutter", {"magic_logs": 1692}), bot("Lia", "Woodcutter", {"magic_logs": 2279, "maple_logs": 6000}), bot("Eli", "Woodcutter", {"maple_logs": 6551}),
                bot("Far", "Woodcutter", {"magic_logs": 9000}), bot("Rhea", "Woodcutter", {"magic_logs": 5})]
        view = {"who": "Rhea", "fletch": 83, "bank_magic": 5, "bank_maple": 0}
        ctx = {"bots": bots, "states": {"swarm-wood": {"fleet": {"wood": {"funnel": view}, "bots": [
            {"name": "Kai", "pos": [2724, 3494, 0]}, {"name": "Lia", "pos": [2700, 3490, 0]}, {"name": "Eli", "pos": [2677, 3535, 0]}, {"name": "Far", "pos": [3070, 3258, 0]}]}}}}
        moves, _ = st.fletch_moves(ctx, [], 10_000)
        self.assertEqual([(e["from"], e["to"], e["obj"], e["n"], e["noted"], e["bank"], e["rpod"]) for e in moves], [("Lia", "Rhea", 1513, 2000, True, "seers", "swarm-wood")],
                         "magic first (83.3 xp a log), the biggest bank near Seers' (not Far, 340 tiles), a 2k chunk, noted, met at Seers'")
        self.assertTrue(moves[0]["tag"].startswith(st.TAL_TAG))
        again, _ = st.fletch_moves(ctx, moves, 10_060)
        self.assertEqual([e["tag"] for e in again], [e["tag"] for e in moves], "in flight: not issued twice")
        # magic stocked: the maples are not asked for yet (one kind at a time)
        ctx["states"]["swarm-wood"]["fleet"]["wood"]["funnel"] = {**view, "bank_magic": 2000}
        self.assertEqual(st.fletch_moves(ctx, [], 10_000)[0], [])
        # no magic holder left over the minimum: the maples (58.3 xp)
        bots[0]["status"]["bank"] = {}; bots[1]["status"]["bank"] = {"maple_logs": 6000}
        ctx["states"]["swarm-wood"]["fleet"]["wood"]["funnel"] = {**view, "bank_magic": 5}
        m, n = st.fletch_moves(ctx, [], 10_000)
        self.assertEqual([(e["obj"], e["n"]) for e in m], [(1517, 3000)]); self.assertIn("magic_logs", n[0])
        # Fletching 85: the funnel is over; bank unseen: nothing yet
        ctx["states"]["swarm-wood"]["fleet"]["wood"]["funnel"] = {**view, "fletch": 85}
        self.assertEqual(st.fletch_moves(ctx, [], 10_000)[0], [])
        ctx["states"]["swarm-wood"]["fleet"]["wood"]["funnel"] = {**view, "bank_magic": None}
        self.assertEqual(st.fletch_moves(ctx, [], 10_000)[0], [])


class MageSupplyIteration12(unittest.TestCase):
    def bot(self, a, job, bank, phase="Busy", updated=None):
        s = {"owner": "swarm-0", "phase": phase, "job": job, "bank": bank}
        if updated: s["updated"] = updated
        return {"spec": {"account": a, "job": job}, "metadata": {"labels": {}}, "status": s}

    def test_big_holders_first_two_chaos_entries_a_silent_giver_skipped_and_the_orbs_cosmic_runes(self):
        now = 1_800_000_000
        stamp = lambda ago: datetime.datetime.fromtimestamp(now - ago, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
        bots = [self.bot("Small", "Fisher", {"chaosrune": 170}, updated=stamp(5)), self.bot("Big", "Duelist", {"chaosrune": 900, "cosmicrune": 800}, updated=stamp(5)),
                self.bot("Stale", "Fisher", {"chaosrune": 1500}, updated=stamp(3600)), self.bot("Mid", "Fisher", {"chaosrune": 400}, updated=stamp(5)),
                self.bot("Mage", "Altar", {"airrune": 26000}, updated=stamp(5)), self.bot("Miner", "Miner", {"airrune": 90000}, updated=stamp(5))]
        view = {"level": 39, "bank_chaos": 300, "bank_air": 26000, "bank_mind": 0, "bank_food": 25}
        pos = lambda x, z: {"name": None, "pos": [x, z, 0]}
        fleet = [{"name": "Small", "pos": [3000, 3360, 0]}, {"name": "Big", "pos": [3185, 3436, 0]}, {"name": "Stale", "pos": [3000, 3360, 0]}, {"name": "Mid", "pos": [3020, 3350, 0]}]
        ctx = {"bots": bots, "states": {"swarm-rc": {"mages": {"Mage": view}}, "swarm": {"fleet": {"bots": fleet}}}}
        moves, notes = st.mage_moves(ctx, [], now)
        chaos = [e for e in moves if e["site"] == "mage-chaosrune"]
        self.assertEqual([(e["from"], e["n"]) for e in chaos], [("Big", 900)], "the 900 holder beats the 170 one next door; the stale 1500 is not a giver")
        cos = [e for e in moves if e["site"] == "mage-cosmicrune"]
        self.assertEqual([(e["from"], e["to"], e["n"]) for e in cos], [("Big", "Mage", 6)], "the orb caster gets its cosmic runes")
        again, _ = st.mage_moves(ctx, moves, now + 60)
        self.assertEqual(len([e for e in again if e["site"] == "mage-chaosrune"]), 2, "a second chaos entry runs beside the live one")
        self.assertNotEqual({e["from"] for e in again if e["site"] == "mage-chaosrune"}, {"Big"})
        bots[4] = self.bot("Mage", "Altar", {"airrune": 26000, "cosmicrune": 6}, updated=stamp(5))
        self.assertEqual([e for e in st.mage_moves(ctx, [], now)[0] if e["site"] == "mage-cosmicrune"], [], "stocked: no more cosmic")


class RangerSupply(unittest.TestCase):
    def test_the_ranged_trainer_is_handed_a_bow_arrows_and_food(self):
        def bot(a, job, bank, phase="Busy"):
            return {"spec": {"account": a, "job": job}, "metadata": {"labels": {}}, "status": {"owner": "swarm-0", "phase": phase, "job": job, "bank": bank}}
        bots = [bot("Fish", "Fisher", {"shortbow": 1, "swordfish": 60}), bot("Steel", "Duelist", {"iron_arrow": 1680}), bot("Gwen", "Carrier", {"iron_arrow": 9000}),
                bot("Small", "Digger", {"iron_arrow": 120}), bot("Far", "Fisher", {"iron_arrow": 5000})]
        view = {"level": 1, "bank_bow": 0, "bank_arrows": 0, "bank_food": 0}
        ctx = {"bots": bots, "states": {"swarm-wood": {"rangers": {"Ranger": view}}, "swarm": {"fleet": {"bots": [
            {"name": "Fish", "pos": [3011, 3354, 0]}, {"name": "Steel", "pos": [3094, 3491, 0]}, {"name": "Far", "pos": [2655, 3283, 0]}]}}}}
        moves, notes = st.ranger_moves(ctx, [], 10_000)
        got = {e["site"]: (e["from"], e["n"], e["to"], e["pod"], e["rpod"], e["noted"]) for e in moves}
        self.assertEqual(got["ranger-shortbow"], ("Fish", 1, "Ranger", "swarm", "swarm-wood", False))
        self.assertEqual(got["ranger-iron_arrow"][:3], ("Steel", 1500, "Ranger"), "a Steel's bank is no working stock; not the Carrier, not Far (Ardougne)")
        self.assertEqual(got["ranger-swordfish"][:2], ("Fish", 25))
        self.assertTrue(all(e["tag"].startswith(st.TAL_TAG) for e in moves))
        again, _ = st.ranger_moves(ctx, moves, 10_060)
        self.assertEqual([e["tag"] for e in again], [e["tag"] for e in moves], "in flight: not issued twice")
        ctx["states"]["swarm-wood"]["rangers"]["Ranger"] = {**view, "bank_bow": 1, "bank_arrows": 900, "bank_food": 20}
        self.assertEqual(st.ranger_moves(ctx, [], 10_000)[0], [])
        ctx["states"]["swarm-wood"]["rangers"]["Ranger"] = {**view, "bank_bow": None, "bank_arrows": None, "bank_food": None}
        self.assertEqual(st.ranger_moves(ctx, [], 10_000)[0], [], "bank unseen: nothing yet")

    def test_ranged_50_is_a_training_order_only_and_closes_when_the_house_has_it(self):
        self.assertEqual([x for x in st.GAPS["magic_longbow"]["needs"] if x[0] == "ranged_50"], [("ranged_50", 1, None)])
        r = st.gap_requests("greenwardens", "ranged_50", 1, {}, [], {})
        self.assertEqual([(x["type"], x["skill"], x["level"], x["best"]) for x in r], [("training", "ranged", 50, 0)])
        self.assertTrue(st.trainable("ranged", 50))
        done = st.gap_requests("greenwardens", "ranged_50", 1, {"greenwardens": {"ranged": (50, "Ada")}}, [], {})
        self.assertEqual(done, [], "no bogus job order once the level is held")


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

    def test_closed_orders_are_remembered_for_the_metric(self):
        job = {"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 6, "skill": "wc", "level": 45, "site_key": ["trees_maple"]}
        ask = {"type": "ask", "item": "x", "n": 1, "to": CH}
        r1 = st.closed_orders({"requests": [job, ask]}, {"requests": [], "now": 1000})
        self.assertEqual([(c["item"], c["at"], c["bots"]) for c in r1], [("maple_logs", 1000, 6)], "an ask is not an order")
        r2 = st.closed_orders({"requests": [], "closedOrders": r1}, {"requests": [], "now": 2000})
        self.assertEqual(r2, r1, "kept, not re-stamped")
        self.assertEqual(st.closed_orders({"requests": [], "closedOrders": r1}, {"requests": [job], "now": 2000}), [], "open again: not closed")
        self.assertEqual(st.closed_orders({"requests": [], "closedOrders": r1}, {"requests": [], "now": 1000 + st.CLOSED_KEEP}), [], "expired")

    def test_orders_ride_the_control_patch(self):
        """the open job orders with a site_key go to every pod ("orders": fleet::set_orders); a house's entries are replaced
        (and [] releases), the other houses' kept; orders without a site are not sent; a training order is sent only when a fleet job
        on main trains it (TRAINABLE: mine, fletch, craft <= 10), keyed by skill and level (the dealer pins a bot)"""
        GW = "greenwardens"
        req = [{"type": "job", "item": "maple_logs", "job": "Woodcutter", "bots": 6, "site": "the maples", "n": 1, "skill": "wc", "level": 45,
                "best": 99, "site_key": ["trees_maple"]},
               {"type": "job", "item": "runite_ore", "job": "Digger", "bots": 1, "site": "x", "n": 1, "skill": "mine", "level": 85, "best": 99, "site_key": None},
               {"type": "training", "item": "magic_longbow", "job": "Woodcutter", "bots": 1, "n": 1, "skill": "fletch", "level": 85, "best": 80, "site_key": ["trees_yew"]},
               {"type": "ask", "item": "bow_string", "n": 1, "to": CH}]
        rec = {"house": GW, "requests": req, "issued": [], "works": [], "reservePods": {"swarm-wood": {}}, "prevReserveItems": {}}
        cur = {"swarm-wood": {"orders": [{"house": GW, "job": "old", "site_key": ["x"], "bots": 1, "level": 1}, {"house": CH, "job": "Digger", "site_key": ["mithril_lumbridge_swamp"], "bots": 2, "level": 55}]}}
        p = st.control_patches({GW: rec}, cur, {GW: "Ash"}, [GW])["swarm-wood"]
        self.assertEqual([(o["house"], o["site_key"], o["bots"], o["level"]) for o in p["orders"]],
                         [(CH, ["mithril_lumbridge_swamp"], 2, 55), (GW, ["trees_maple"], 6, 45), (GW, ["trees_yew"], 1, 85)])
        tr = [o for o in p["orders"] if o.get("train")]
        self.assertEqual([(o["skill"], o["level"], o["site_key"]) for o in tr], [("fletch", 85, ["trees_yew"])])
        rec["requests"] = [{"type": "training", "item": "water_orb", "skill": "magic", "level": 56, "best": 0, "bots": 1, "job": "Crafter", "site_key": None},
                           {"type": "training", "item": "stafforb", "skill": "craft", "level": 46, "best": 0, "bots": 1, "job": "Crafter", "site_key": None},
                           {"type": "training", "item": "bow_string", "skill": "craft", "level": 10, "best": 0, "bots": 1, "job": "Woodcutter", "site_key": None},
                           {"type": "training", "item": "runite_ore", "skill": "mine", "level": 85, "best": 77, "bots": 1, "job": "Digger", "site_key": None}]
        self.assertEqual([(o["skill"], o["level"]) for o in st.control_patches({GW: rec}, cur, {GW: "Ash"}, [GW])["swarm-wood"]["orders"] if o.get("train")],
                         [("magic", 56), ("craft", 46), ("craft", 10), ("mine", 85)], "magic 56 is the mage's (swarm mage.rs); craft 46 the potter's")
        rec["requests"] = []
        self.assertEqual([o["house"] for o in st.control_patches({GW: rec}, cur, {GW: "Ash"}, [GW])["swarm-wood"]["orders"]], [CH], "released")
        self.assertEqual(st.GAPS["maple_logs"]["site_key"], ["trees_maple"])
        self.assertEqual(st.GAPS["magic_logs"]["site_key"], ["trees_magic"])

    def test_a_consolidation_meets_at_the_givers_nearest_bank(self):
        """Ned Smith at the fishing guild gives at Ardougne (not Edgeville over White Wolf Mountain, 2026-11-28); a live entry
        issued without a bank gets one; an unknown position leaves it to the Edgeville default"""
        banks = st.banks_table()
        self.assertEqual(len(banks), 9)
        self.assertEqual(st.meeting_bank([2722, 3560, 0], banks), "seers", "the maples bank at Seers' (W2)")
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

    def test_a_station_owner_gives_at_its_own_booth(self):
        """the pantry owner never travels as a giver (2026-12-01: Ned Smith left the guild for Ardougne): the meeting is the
        guild booth, an entry in flight at Ardougne is moved there even while the pantry reads ownerless"""
        ws = [work("blast-furnace", [asp(CH, "swordfish", 5_000)])]
        s = state(bots=[("Ned Smith", []), ("Edda Reeve", [])])
        s["fleet"]["pantry"] = {"owner": "Ned Smith", "cooked": {"swordfish": 3_000}}
        for b in s["fleet"]["bots"]: b["pos"] = {"Ned Smith": [2586, 3418, 0], "Edda Reeve": [3093, 3491, 0]}[b["name"]]
        lvl(s, "Edda Reeve", 70, [3093, 3491, 0], coins=100)
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s}), {}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["bank"], e["items"][0]["n"]) for e in r["consolidate"]], [("Ned Smith", "fishing guild", 2_000)], "stock above KEEP counts")
        self.assertEqual(r["stationOwners"], ["Ned Smith"])
        # next run: he is away (pantry.owner null, at Ardougne) with the entry in flight at Ardougne
        away = {**r["consolidate"][0], "bank": "ardougne"}
        s2 = state(bots=[("Ned Smith", []), ("Edda Reeve", [])])
        s2["fleet"]["pantry"] = {"owner": None, "cooked": {}}
        for b in s2["fleet"]["bots"]: b["pos"] = {"Ned Smith": [2652, 3282, 0], "Edda Reeve": [3093, 3491, 0]}[b["name"]]
        lvl(s2, "Edda Reeve", 70, [3093, 3491, 0], coins=100)
        r2 = st.plan_house(CH, ctx(ws, BOTS, {"swarm": s2}, now=10_060), {"issued": [away], "nextSeq": 2, "stationOwners": ["Ned Smith"]}, ITEMS, lv={})
        self.assertEqual([e.get("bank") for e in r2["issued"] if e.get("to")], ["fishing guild"])

    def test_a_gated_booth_needs_a_receiver_that_reaches_it(self):
        """the guild booth is behind Fishing 68 and White Wolf Mountain: Edda Reeve (a Thief at Lumbridge) is no receiver. No
        qualified house member: no entry, a note. A Fisher >= 68: it receives, and carries the goods on to the Architect"""
        ws = [work("blast-furnace", [asp(CH, "swordfish", 5_000)])]
        fisher = bot("Fay Fisher", CH, "Fisher")
        def run(prev, fish, bots, now=10_000):
            s = state(bots=[("Ned Smith", []), ("Edda Reeve", []), ("Fay Fisher", [])])
            s["fleet"]["pantry"] = {"owner": "Ned Smith", "cooked": {"swordfish": 3_000}}
            lvl(s, "Ned Smith", 80); lvl(s, "Edda Reeve", 40, [3226, 3222, 0]); lvl(s, "Fay Fisher", fish, [2590, 3420, 0])
            return st.plan_house(CH, ctx(ws, bots, {"swarm": s}, now=now), prev, ITEMS, lv={})
        r = run({}, 50, BOTS + [fisher])
        self.assertEqual(r["consolidate"], [])
        self.assertTrue(any("fishing guild" in n and "fish 40 < 68" in n for n in r["notes"]), r["notes"])
        r = run({}, 70, BOTS + [fisher])
        self.assertEqual([(e["from"], e["to"], e["bank"]) for e in r["consolidate"]], [("Ned Smith", "Fay Fisher", "fishing guild")])
        # a REFUSED entry still in flight to Edda is dropped and re-planned to the Fisher
        old = {**r["consolidate"][0], "to": "Edda Reeve"}
        r2 = run({"issued": [old], "nextSeq": 2, "stationOwners": ["Ned Smith"]}, 70, BOTS + [fisher], now=10_060)
        self.assertEqual([e["to"] for e in r2["consolidate"]], ["Fay Fisher"])
        self.assertEqual(len(r2["dropped"]), 1)
        # it landed: the Fisher carries the goods to the Architect
        done = {**r["consolidate"][0]}
        r3 = run({"issued": [done], "nextSeq": 2, "stationOwners": ["Ned Smith"]}, 70, BOTS + [fisher], now=10_600)
        s = state(bots=[("Ned Smith", []), ("Edda Reeve", []), ("Fay Fisher", [])]); s["fleet"]["pantry"] = {"owner": "Ned Smith", "cooked": {"swordfish": 1_000}}
        lvl(s, "Ned Smith", 80); lvl(s, "Edda Reeve", 40, [3226, 3222, 0]); lvl(s, "Fay Fisher", 70)
        r4 = st.plan_house(CH, ctx(ws, BOTS + [fisher], {"swarm": s}, now=10_600), {"issued": [done], "nextSeq": 2, "stationOwners": ["Ned Smith"]}, ITEMS, lv={})
        self.assertEqual([(e["from"], e["work"]) for e in r4["deliver"]], [("Fay Fisher", "blast-furnace")])

    def test_the_live_copy_of_a_bot_wins_over_the_zeroed_offline_ones(self):
        """every pod lists every fleet account; Cy Smith (Fisher, fish 77, 0 coins, at the guild) runs in swarm, the others read
        zeros and no position: he qualifies for the guild (live, 2026-12-01 'no other house member can')"""
        live = state(bots=[("Cy Smith", [])]); lvl(live, "Cy Smith", 77, [2603, 3416, 0])
        dead = {"bots": [], "fleet": {"bots": [{"name": "Cy Smith", "inv": [], "levels": [0] * 6, "pos": None, "online": False}], "pantry": {}}}
        banks = dict(st.banks_table())
        for order in ({"swarm": live, "swarm-wood": dead}, {"swarm-wood": dead, "swarm": live}):
            f = st.bot_facts({"states": order})
            self.assertIsNone(st.reaches("Cy Smith", "fishing guild", f, banks))
            self.assertEqual(st.pick_receiver("Edda Reeve", "Ned Smith", "fishing guild", ["Cy Smith", "Edda Reeve", "Ned Smith"], f, banks)[0], "Cy Smith")

    def test_a_west_bank_needs_the_boat_fares_from_the_mainland(self):
        banks = dict(st.banks_table())
        self.assertIn("boat fares", st.reaches("Edda Reeve", "ardougne", {"Edda Reeve": {"pos": [3226, 3222, 0], "levels": {}, "coins": 5}}, banks))
        self.assertIsNone(st.reaches("Edda Reeve", "ardougne", {"Edda Reeve": {"pos": [3226, 3222, 0], "levels": {}, "coins": 80}}, banks))
        self.assertIsNone(st.reaches("Edda Reeve", "edgeville", {"Edda Reeve": {"pos": [3226, 3222, 0], "levels": {}, "coins": 0}}, banks))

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

    def test_orders_carry_machine_keys_beside_the_prose(self):
        ws = [work("blast-furnace", [asp(CH, "runite_bar", 1, "keystone")]), work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")]),
              work("w", [asp(CH, "mithril_ore", 5, "stretch")])]
        lv = {CH: {"smith": (85, "Zed Cooper"), "mine": (77, "Bram Miller")}}
        r = st.plan_house(CH, ctx(ws, BOTS, {"swarm": state()}), {}, ITEMS, lv=lv)
        by = {q["item"]: q for q in r["requests"]}
        job, train = by["runite_bar"], by["runite_ore"]
        self.assertEqual((job["job"], job["skill"], job["level"], job["bots"], job["site_key"]), ("Smith", "smith", 85, 1, ["furnace"]))   # the role of a Smith, not a fleet site
        self.assertEqual(job["site"], "the furnace")            # the prose stays
        self.assertEqual((train["job"], train["skill"], train["level"], train["bots"], train["site_key"]), ("Digger", "mine", 85, 1, None))
        self.assertEqual(train["best"], 77)
        # a site that exists on main is named by its fleet-sites.json name
        mith = st.gap_requests(CH, "mithril_ore", 5, {CH: {"mine": (60, "x")}}, [], {})[0]
        self.assertEqual((mith["type"], mith["job"], mith["site_key"]), ("job", "Digger", ["mithril_falador_underground", "mithril_lumbridge_swamp"]))
        self.assertEqual(mith["site"], "the mithril rocks, the north ones too")

    def test_every_site_key_is_a_fleet_site(self):
        import json
        names = {x["name"] for x in json.load(open(os.path.join(st.ROOT, "bots/data/fleet-sites.json")))["sites"]}
        pens = names | {"dragons", "firegiants"}   # the Duelists' hunts are farm pens (hunts.rs), not fleet sites
        altars = {"fire", "earth", "water"}        # the RC Crafters' lines are altar.rs sites (site.rs ALL)
        smith = {"furnace"}                        # a Smith's role (fleet.rs assign_smith_roles, furnace_order_ok)
        for item, g in st.GAPS.items():
            for k in g.get("site_key") or []: self.assertIn(k, pens if g["job"] == "Duelist" else altars if g["job"] == "Crafter" else smith if g["job"] == "Smith" else names, item)

    def test_plan_all_takes_the_records_it_is_given(self):
        ws = [work("castle-wars", [asp(CH, "runite_ore", 1, "keystone")])]
        c = ctx(ws, BOTS, {"swarm": state()})
        c["factions"] = [{"metadata": {"name": CH}, "spec": {"steward": {"account": "Cy Chandl"}}}]
        seen = []
        orig = st.load_rec
        st.load_rec = lambda h: seen.append(h) or {}
        try: st.plan_all(c, prevs={CH: {"requests": [], "landed": []}})
        finally: st.load_rec = orig
        self.assertEqual(seen, [])                              # the host's copy is never read when records are passed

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
