//! Gear knowledge (docs/toolkit/10-group-combat.md phase 1): every wearable obj with its slot, wear requirements, bonuses
//! and sources, generated from the content configs by `bots/tools/gen-gear.py` into `bots/data/gear.json`.
//! `best_for(stats, slot, sources)` is the one question a fighter asks: what's the best thing I can wear in this slot that
//! we can actually get; `best_tool` is the same question for a gatherer's axe or pickaxe. supply.rs (the book) is its only caller; the Smiths read `smith` for their menu position.
use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize, Debug, Default, Clone)]
pub struct Bonus {
    #[serde(default)] pub stabattack: i32, #[serde(default)] pub slashattack: i32, #[serde(default)] pub crushattack: i32,
    #[serde(default)] pub stabdefence: i32, #[serde(default)] pub slashdefence: i32, #[serde(default)] pub crushdefence: i32,
    #[serde(default)] pub rangedefence: i32, #[serde(default)] pub strengthbonus: i32,
}
/// wear requirements (levelrequire tier scripts): levels, and the quest that gates it
#[derive(Deserialize, Debug, Default, Clone)]
pub struct Req {
    #[serde(default)] pub attack: u8, #[serde(default)] pub defence: u8, #[serde(default)] pub strength: u8,
    #[serde(default)] pub ranged: u8, #[serde(default)] pub magic: u8, #[serde(default)] pub quest: Option<String>,
}
/// the anvil recipe: Smithing level, bars of `bar`, and the menu position (smithing.if column 1-5, slot in it)
#[derive(Deserialize, Debug, Clone)]
pub struct Smith { pub level: u8, pub bars: u32, pub bar: Option<u16>, #[serde(default)] pub col: u8, #[serde(default)] pub slot: usize }
/// a woodcutting axe or pickaxe: the skill it serves, the skill level it needs, and its speed order (0 bronze … 6 rune)
#[derive(Deserialize, Debug, Clone)]
pub struct Tool { pub skill: String, pub level: u8, pub tier: u8 }
#[derive(Deserialize, Debug, Clone)]
/// a shop that stocks it: the owner npc and its spawn, the stock slot, base stock and restock ticks (World.ts restocks one at every
/// `tick % restock == 0` while below base). The Champions' Guild shops (gen-gear QP_GATED) also carry their floor, the quest points
/// the door wants and the price at full stock; every other shop is on the ground floor and ungated.
pub struct Shop { pub npc: u16, pub at: [i32; 2], pub slot: usize, pub stock: u32, pub restock: u32,
    #[serde(default)] pub level: u8, #[serde(default)] pub qp: u32, #[serde(default)] pub price: u32 }
impl Shop {
    /// a shop the Buyer walks to: ground floor, no door gate
    pub fn open(&self) -> bool { self.level == 0 && self.qp == 0 }
}
#[derive(Deserialize, Debug, Clone)]
pub struct Gear {
    #[serde(skip)] pub obj: u16,
    pub key: String, pub name: String, pub slot: String,
    #[serde(default)] pub also: Vec<String>, #[serde(default)] pub members: bool, #[serde(default)] pub cost: u32,
    #[serde(default)] pub bonus: Bonus, #[serde(default)] pub req: Req,
    pub smith: Option<Smith>, pub tool: Option<Tool>, #[serde(default)] pub shops: Vec<Shop>,
}

/// the worn-inventory index of a wearpos (ObjType.ts wearpos)
pub fn worn_index(slot: &str) -> Option<usize> {
    Some(match slot { "hat" => 0, "back" => 1, "front" => 2, "righthand" => 3, "torso" => 4, "lefthand" => 5, "arms" => 6, "legs" => 7, "head" => 8,
        "hands" => 9, "feet" => 10, "jaw" => 11, "ring" => 12, "quiver" => 13, _ => return None })
}
/// the slots a fighter fills from the book
pub const COMBAT_SLOTS: [&str; 5] = ["righthand", "hat", "torso", "legs", "lefthand"];

static ALL: LazyLock<HashMap<u16, Gear>> = LazyLock::new(|| {
    let raw: HashMap<String, Gear> = serde_json::from_str(include_str!("../../../data/gear.json")).expect("gear.json");
    raw.into_iter().filter_map(|(k, mut g)| { let id = k.parse().ok()?; g.obj = id; Some((id, g)) }).collect()
});
pub fn get(obj: u16) -> Option<&'static Gear> { ALL.get(&obj) }
pub fn all() -> impl Iterator<Item = &'static Gear> { ALL.values() }

/// a fighter's levels (base, not boosted) and finished quests
#[derive(Clone, Debug, Default)]
pub struct Stats { pub attack: u8, pub strength: u8, pub defence: u8, pub ranged: u8, pub magic: u8, pub quests: Vec<String> }
impl Stats {
    pub fn can_wear(&self, g: &Gear) -> bool {
        let r = &g.req;
        self.attack >= r.attack && self.defence >= r.defence && self.strength >= r.strength && self.ranged >= r.ranged && self.magic >= r.magic
            && r.quest.as_ref().is_none_or(|q| self.quests.iter().any(|x| x == q))
    }
}
/// where wares can come from right now
#[derive(Clone, Debug, Default)]
pub struct Sources { /** bar objs the Smiths can get */ pub bars: Vec<u16>, /** the most bars one Smith holds or banks, per bar obj (empty: no limit, only `bars` counts) */ pub stock: Vec<(u16, u32)>, /** the best Smithing level among the Smiths */ pub smithing: u8, /** shops the Buyer visits */ pub shops: bool,
    /** the right-hand weapons the combat style code knows how to fight with (duel::WEAPONS); empty = any */ pub weapons: Vec<u16>,
    /** the orderer's quest points (the Champions' Guild door: a gated shop with `qp` at most this sells to it) */ pub qp: u32,
    /** coins left under the guild spend cap (supply::GUILD_CAP): a gated ware dearer than this is not ordered */ pub guild_left: u32 }
impl Sources {
    /// a Smith of `level` can make it from these bars
    pub fn smithable(&self, g: &Gear) -> bool { g.smith.as_ref().is_some_and(|s| s.col > 0 && s.level <= self.smithing && s.bar.is_some_and(|b| self.bars.contains(&b) && (self.stock.is_empty() || self.stock.iter().any(|(o, n)| *o == b && *n >= s.bars)))) }
    pub fn buyable(&self, g: &Gear) -> bool { self.shops && g.shops.iter().any(Shop::open) }
    /// the quest-point-gated shop the orderer buys `g` at itself (the Champions' Guild), within the spend cap
    pub fn guild_shop<'a>(&self, g: &'a Gear) -> Option<&'a Shop> { g.shops.iter().find(|s| s.qp > 0 && s.qp <= self.qp && s.price <= self.guild_left) }
    /// a tool a shop stocks, or a Smith can make from the bars (a tier a shop stocks is bought, only the rest is smithed)
    pub fn any_tool(&self, g: &Gear) -> bool { self.buyable(g) || self.smithable(g) }
    pub fn any(&self, g: &Gear) -> bool { (g.slot != "righthand" || self.weapons.is_empty() || self.weapons.contains(&g.obj)) && (self.smithable(g) || self.buyable(g)) }
}

/// how good it is in its slot: a weapon by the damage it adds (slash and strength: max hit is what speeds kills), the rest
/// by melee and ranged defence
pub fn score(g: &Gear) -> i32 {
    let b = &g.bonus;
    if g.slot == "righthand" { b.slashattack + 2 * b.strengthbonus } else { b.stabdefence + b.slashdefence + b.crushdefence + b.rangedefence }
}
/// a piece a fighter's combat slot may hold: not a two-hander (it takes the shield's hand), and it adds something
fn fits(g: &Gear, slot: &str) -> bool { g.slot == slot && !g.also.iter().any(|a| a == "lefthand") && score(g) > 0 }

/// Everything wearable by `stats` in `slot`, best first: (score, cost) descending/ascending. `ok` filters the sources.
pub fn ranked(stats: &Stats, slot: &str, ok: &dyn Fn(&Gear) -> bool) -> Vec<&'static Gear> {
    let mut v: Vec<&Gear> = all().filter(|g| fits(g, slot) && stats.can_wear(g) && ok(g)).collect();
    v.sort_by(|a, b| score(b).cmp(&score(a)).then(a.cost.cmp(&b.cost)).then(a.obj.cmp(&b.obj)));
    v
}
/// The best thing `stats` can wear in `slot` that some source supplies. None: nothing we can get adds anything.
pub fn best_for(stats: &Stats, slot: &str, src: &Sources) -> Option<&'static Gear> { ranked(stats, slot, &|g| src.any(g)).into_iter().next() }

/// The best tool of `skill` a gatherer at skill level `level` can use, faster than tier `above`, that `ok` allows (the shops
/// the gatherers walk to, a tier not sold out); fastest tier first, then the cheapest.
pub fn best_tool(skill: &str, level: u8, above: Option<u8>, src: &Sources, ok: &dyn Fn(&Gear) -> bool) -> Option<&'static Gear> {
    all().filter(|g| g.tool.as_ref().is_some_and(|t| t.skill == skill && t.level <= level && above.is_none_or(|a| t.tier > a)) && ok(g) && src.any_tool(g))
        .max_by_key(|g| (g.tool.as_ref().map(|t| t.tier), std::cmp::Reverse(g.cost)))
}

#[cfg(test)]
mod tests {
    use super::*;
    const IRON_BAR: u16 = 2351; const MITHRIL_BAR: u16 = 2359; const STEEL_BAR: u16 = 2353;
    fn stats(att: u8, def: u8) -> Stats { Stats { attack: att, strength: att, defence: def, ..Default::default() } }
    fn smiths(bars: &[u16]) -> Sources { Sources { bars: bars.to_vec(), smithing: 70, shops: false, ..Default::default() } }
    #[test]
    fn defence_20_gets_a_mithril_body() {
        let g = best_for(&stats(40, 20), "torso", &smiths(&[IRON_BAR, STEEL_BAR, MITHRIL_BAR])).unwrap();
        assert_eq!(g.key, "mithril_platebody");
    }
    #[test]
    fn defence_1_gets_iron_or_bronze() {
        let g = best_for(&stats(40, 1), "torso", &smiths(&[IRON_BAR, MITHRIL_BAR])).unwrap();
        assert_eq!(g.key, "iron_platebody");
        let g = best_for(&stats(1, 1), "legs", &smiths(&[IRON_BAR])).unwrap();
        assert!(g.key.starts_with("iron_"), "{}", g.key);
    }
    #[test]
    fn what_the_bars_allow() {
        // only iron bars: iron, whatever the Defence
        assert_eq!(best_for(&stats(60, 40), "hat", &smiths(&[IRON_BAR])).unwrap().key, "iron_full_helm");
        // no bars, no shops: nothing
        assert!(best_for(&stats(60, 40), "hat", &smiths(&[])).is_none());
        // a Smith too low for the metal
        let low = Sources { bars: vec![MITHRIL_BAR], smithing: 40, ..Default::default() };
        assert!(best_for(&stats(60, 40), "torso", &low).is_none());
    }
    #[test]
    fn the_rune_body_needs_dragon_slayer() {
        let rune = all().find(|g| g.key == "rune_platebody").unwrap();
        let mut s = stats(60, 60);
        assert!(!s.can_wear(rune));
        s.quests.push("dragon_slayer".into());
        assert!(s.can_wear(rune));
        assert!(!stats(60, 39).can_wear(rune));
    }
    #[test]
    fn weapons_by_attack_and_the_shop() {
        let shop = Sources { smithing: 1, shops: true, weapons: vec![1321, 1323, 1325, 1329], ..Default::default() };
        assert_eq!(best_for(&stats(20, 1), "righthand", &shop).unwrap().key, "mithril_scimitar");
        // a two-hander never takes the right-hand slot of a fighter with a shield
        assert!(!best_for(&stats(60, 1), "righthand", &shop).unwrap().also.iter().any(|a| a == "lefthand"));
        assert_eq!(best_for(&stats(10, 1), "righthand", &shop).unwrap().key, "steel_scimitar");
    }
    #[test]
    fn anvil_positions_come_from_the_content() {
        let g = all().find(|g| g.key == "iron_platebody").unwrap();
        let s = g.smith.as_ref().unwrap();
        assert_eq!((s.col, s.slot, s.bars, s.level, s.bar), (3, 3, 5, 33, Some(IRON_BAR)));
    }
}
