//! The generic courier (docs/COURIER.md): `Job::Carrier`, about 3 accounts (user, 2026-11-18). By default they farm law
//! runes (the Ardougne chaos-druid tower); otherwise they deliver items across the world, only in large quantities.
//! `Job::Courier` is the RC bank pipeline's note carrier (army.rs), to be folded in later.
//!
//! Phase 1, here: abilities. A courier starts as a Thieving-49 thief (hp 10, combat 3), and the druids ignore only
//! combat > 26 (Npc.ts: huntmode `ranged`, check_nottoostrong outside the wilderness; vislevel 13). Magic 50 alone
//! takes a 10-hp account to combat 27 (world.rs combat_level), and Magic 37 unlocks Falador Teleport, the risk-0
//! loaded leg from Ardougne. So it trains Magic first: strike spells on the Falador-farm chickens (max hit 0) with a
//! staff of air from Zaff (no air runes), other runes from Betty in Port Sarim.
//!
//! The user's rules for anything training with runes (2026-11-18), as hard gates here:
//! - never take too many runes at once: on the farm (chickens hit 0) the user lifted this for training (2026-11-19:
//!   "buy the whole rune stock"); a visit buys what finishing Magic 50 needs. Trips that carry runes stay small;
//! - always have food: no casting under FOOD_MIN pieces; the cooks' food desk at the Rimmington range;
//! - always have an escape plan: the tick-eater runs every frame (think), and out of food at low hp → the nearest bank.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use parking_lot::Mutex;
use std::time::{Duration, Instant};

use crate::army::{Member, Routes, Shared};
use crate::exec::{Action, Cond, Exec};
use crate::ids::COINS;
use crate::net::Out;
use crate::quest::survive;
use crate::webwalk::render::Goal;
use crate::world::World;

pub const STAT_MAGIC: u8 = 6;
pub const STAT_HP: u8 = 3;

pub const STAFF_OF_AIR: u16 = 1381;
pub const AIR: u16 = 556;
pub const WATER: u16 = 555;
pub const EARTH: u16 = 557;
pub const FIRE: u16 = 554;
pub const MIND: u16 = 558;
pub const CHAOS: u16 = 562;
pub const DEATH: u16 = 560;
pub const LAW: u16 = 563;
pub const SHRIMPS: u16 = 315;

const NPC_CHICKEN: u16 = 41;
const NPC_COW: u16 = 81;
const NPC_BETTY: u16 = 583;
const NPC_ZAFF: u16 = 546;
const NPC_AUBURY: u16 = 553;
/// the Falador farm's chicken pen (spawns 3015-3019, 3283-3294; chickens hit 0)
const CHICKENS: (i32, i32) = (3017, 3289);
/// A rune shop: npc, where to stand, and its worst price per rune in tenths of the obj cost (shop.rs2 calc_shop_value:
/// sell multiplier + up to 5000 as the stock drains, /1000; with a margin). Both stock fire, water, air, earth, mind in
/// slots 0-4, 1,000 each (2,000 fire at Aubury's), and restock 1 per 10 ticks: 600 an hour. Every strike takes a mind
/// rune, so one shop alone feeds about 600 casts an hour between all the couriers (Betty ran dry, 2026-11-18).
struct RuneShop { npc: u16, at: (i32, i32), worst: u32 }
const SHOPS: &[RuneShop] = &[
    RuneShop { npc: NPC_BETTY, at: (3013, 3258), worst: 52 },  // Betty, Port Sarim (magicshop: default sell 100 → 0.1×-5.1×)
    RuneShop { npc: NPC_AUBURY, at: (3253, 3401), worst: 61 }, // Aubury, Varrock (runeshop: sell 1000 → 1×-6×)
];
/// a shop that ran out of a rune is skipped for that rune this long (it restocks 1 per 10 ticks: 100 in 10 minutes)
const SHORT_FOR: Duration = Duration::from_secs(600);
/// (shop index, obj) → when a courier left it short of a batch
static SHORT: LazyLock<Mutex<HashMap<(usize, u16), Instant>>> = LazyLock::new(Default::default);
/// courier → (shop index, when it arrived, the spells whose runes it has bought this visit, the last buy's targets)
static VISIT: LazyLock<Mutex<HashMap<String, (usize, Instant, Vec<u16>, Vec<(u16, u32)>)>>> = LazyLock::new(Default::default);
/// the most of one rune bought toward a target (a shop stocks 1,000-2,000)
const MAX_HELD: u32 = 2000;
/// magic xp for MAGIC_GOAL (51)
const GOAL_XP: u32 = 111_945;
fn xp_left(w: &World) -> u32 { GOAL_XP.saturating_sub(w.xp(STAT_MAGIC)) }
fn usable(w: &World) -> impl Iterator<Item = &'static Spell> + Clone + '_ { SPELLS.iter().filter(move |s| w.level(STAT_MAGIC) >= s.lvl) }
/// the xp the runes we hold are worth, cast best spell first (spells share runes: chaos, fire)
fn held_xp(w: &World, staff: bool) -> u32 {
    let mut inv: HashMap<u16, u32> = HashMap::new();
    for o in [AIR, WATER, EARTH, FIRE, MIND, CHAOS, DEATH] { inv.insert(o, w.inv.count(o)); }
    let mut xp = 0;
    for s in usable(w) {
        let need = needs(s, staff);
        let k = need.iter().map(|(o, n, _)| inv[o] / n).min().unwrap_or(0);
        for (o, n, _) in &need { *inv.get_mut(o).unwrap() -= k * n; }
        xp += k * s.xp10 / 10;
    }
    xp
}
fn short(shop: usize, obj: u16) -> bool { SHORT.lock().get(&(shop, obj)).is_some_and(|t| t.elapsed() < SHORT_FOR) }
/// the courier's own shop if it has none of these runes marked short, else the nearest that hasn't. Couriers are spread
/// over the shops by name order (user, 2026-11-19: all three drained Betty's together and came back with partial batches)
fn shop_for(m: &Member, w: &World, staff: bool) -> Option<usize> {
    let ok = |i: &usize| usable(w).any(|s| needs(s, staff).iter().all(|(o, _, _)| !short(*i, *o)));
    let mut names: Vec<String> = ROWS.lock().keys().cloned().collect();
    if !names.contains(&m.name) { names.push(m.name.clone()); }
    names.sort();
    let home = names.iter().position(|n| *n == m.name).unwrap_or(0) % SHOPS.len();
    if ok(&home) { return Some(home); }
    (0..SHOPS.len()).filter(ok).min_by_key(|i| w.dist(SHOPS[*i].at.0, SHOPS[*i].at.1))
}
/// the cows beside the pen (3027-3040, 3300-3312; hit 1, 8 hp): more targets for three couriers than 7 chickens
const COWS: (i32, i32) = (3033, 3306);
/// Zaff's staffs, Varrock (spawn 3203,3433; zaff.rs2 opens memberstaffshop on a members world: staff_of_air in slot 3).
/// 1,500 gp at full stock, about +30 a staff sold (shop.rs2 calc_shop_value, haggle 20): ask for a margin
const ZAFF: (i32, i32) = (3203, 3433);
const STAFF_SLOT: usize = 3;
const STAFF_PRICE: u32 = 1500;
const STAFF_COINS: u32 = 2000;
/// Zaff stocks 2 staffs and restocks slowly: a courier whose trip there failed trains with bought air runes meanwhile
const ZAFF_RETRY: Duration = Duration::from_secs(900);
static ZAFF_TRIED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const PID_FACE: u16 = 32768;
/// courier → (npc, magic xp) of its last cast; (courier, npc) → when a cast on it gained nothing
static TRIED: LazyLock<Mutex<HashMap<String, (u16, u32)>>> = LazyLock::new(Default::default);
static SKIP: LazyLock<Mutex<HashMap<(String, u16), Instant>>> = LazyLock::new(Default::default);
const SKIP_FOR: Duration = Duration::from_secs(30);

/// casts per rune batch (user: never too many runes at once)
pub const RUNE_BATCH: u32 = 100;
/// food pieces to carry, and the least to cast with
const FOOD_CARRY: u32 = 5;
const FOOD_MIN: u32 = 3;
/// food carried into Plague City at least (more when the stage asks: survive::need, 12 at the cure's snape grass), so the
/// quest role's own supply never fights cows for more
pub const QUEST_FOOD: u32 = 8;
/// out of food at this hp or less: off to the nearest bank (the escape plan)
const FLEE_HP: u8 = 4;
/// Magic the couriers train to: Ardougne Teleport (51, with Plague City done: user, 2026-11-20); Falador Teleport (37)
/// and combat > 26 (the druids' too-strong line) come on the way. Nothing past 51 opens travel until Watchtower (58, a quest)
pub const MAGIC_GOAL: u8 = 51;
/// the quest that unlocks Ardougne Teleport (magic_spells.dbrow: elenaquest), done through the quest role as a guest
const ARDY_QUEST: &str = "elena";

/// A strike spell: (min level, magic-tab component, runes per cast besides air, Betty's slot of each, air per cast)
struct Spell { lvl: u8, com: u16, runes: &'static [(u16, u32, usize)], air: u32, xp10: u32 }
const SPELLS: &[Spell] = &[
    // chaos and death runes: their own stock at both shops (slots 6 and 7, 1,000 each), untouched by the strikes' mind
    // runes (user, 2026-11-19: "buy more expensive runes to train faster")
    Spell { lvl: 41, com: 1172, runes: &[(DEATH, 1, 7)], xp10: 255, air: 3 },                // wind blast, 25.5 xp
    Spell { lvl: 35, com: 1169, runes: &[(CHAOS, 1, 6), (FIRE, 4, 0)], xp10: 225, air: 3 },  // fire bolt, 22.5 xp
    Spell { lvl: 29, com: 1166, runes: &[(CHAOS, 1, 6), (EARTH, 3, 3)], xp10: 195, air: 2 }, // earth bolt, 19.5 xp
    Spell { lvl: 23, com: 1163, runes: &[(CHAOS, 1, 6), (WATER, 2, 1)], xp10: 165, air: 2 }, // water bolt, 16.5 xp
    Spell { lvl: 17, com: 1160, runes: &[(CHAOS, 1, 6)], xp10: 135, air: 2 },                // wind bolt, 13.5 xp
    Spell { lvl: 13, com: 1158, runes: &[(MIND, 1, 4), (FIRE, 3, 0)], xp10: 115, air: 2 },  // fire strike, 11.5 xp
    Spell { lvl: 9, com: 1156, runes: &[(MIND, 1, 4), (EARTH, 2, 3)], xp10: 95, air: 1 },  // earth strike, 9.5 xp
    Spell { lvl: 5, com: 1154, runes: &[(MIND, 1, 4), (WATER, 1, 1)], xp10: 75, air: 1 },  // water strike, 7.5 xp
    Spell { lvl: 1, com: 1152, runes: &[(MIND, 1, 4)], xp10: 55, air: 1 },                 // wind strike, 5.5 xp
];
const AIR_SLOT: usize = 2;
#[cfg(test)]
fn spell(lvl: u8) -> &'static Spell { SPELLS.iter().find(|s| lvl >= s.lvl).unwrap_or(&SPELLS[SPELLS.len() - 1]) }
/// the runes a cast takes: the spell's own, and its air unless the staff of air is wielded
fn needs(sp: &Spell, staff: bool) -> Vec<(u16, u32, usize)> {
    let mut v = sp.runes.to_vec();
    if !staff { v.push((AIR, sp.air, AIR_SLOT)); }
    v
}
fn casts(w: &World, need: &[(u16, u32, usize)]) -> u32 { need.iter().map(|(o, n, _)| w.inv.count(*o) / n).min().unwrap_or(0) }
/// what a batch can cost at a shop, at worst: each rune under the base stock adds 1% of the obj cost, up to the cap
/// (shop.rs2 calc_shop_value). Three couriers out-buy a restock (Mira Tanner: 72 mind for ~454 gp at Betty's,
/// 2026-11-18): budget the cap
/// runes.obj cost
fn rune_cost(o: u16) -> u32 { match o { MIND => 3, CHAOS => 15, DEATH => 30, _ => 4 } }
fn batch_price(need: &[(u16, u32, usize)], shop: usize) -> u32 {
    need.iter().map(|(o, n, _)| RUNE_BATCH * n * rune_cost(*o) * SHOPS[shop].worst / 10).sum::<u32>()
}

/// what the courier is doing, for the status JSON (fleet.status → "carriers")
#[derive(Clone, Default, serde::Serialize)]
pub struct Row { pub phase: String, pub magic: u8, pub magic_xp: u32, pub hp: u8, pub combat: u8, pub food: u32, pub casts_left: u32 }
static ROWS: LazyLock<Mutex<HashMap<String, Row>>> = LazyLock::new(Default::default);
pub fn rows() -> HashMap<String, Row> { ROWS.lock().clone() }
fn note(m: &Member, w: &World, phase: &str, casts_left: u32) {
    ROWS.lock().insert(m.name.clone(), Row { phase: phase.into(), magic: w.level(STAT_MAGIC), magic_xp: w.xp(STAT_MAGIC),
        hp: w.level(STAT_HP), combat: w.combat_level(), food: survive::food_count(w), casts_left });
}

/// the objs a courier keeps (anything else is dropped: bones, feathers, raw chicken)
fn keep(w: &World) -> Vec<u16> {
    // (the armour book's wares the Smiths handed over ride until they're delivered)
    let mut k: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o).filter(|o| crate::supply::is_book_ware(*o)).collect();
    k.extend([COINS, STAFF_OF_AIR, AIR, WATER, EARTH, FIRE, MIND, CHAOS, DEATH, LAW, ARDY_SCROLL, crate::fleet::CERT_IRON]);
    // the bars it carries to the anvils, noted (and any unnoted left from before): dropping them as junk is where every ferried
    // bar went (Tia Turner "drop junk" at the bar spot with 5 of 14 steel bars left; ferried 0 for 4 h, 2026-11-22)
    k.extend(crate::fleet::BARS.iter().flat_map(|b| [*b, crate::fleet::bar_cert(*b)]));
    k.extend(survive::FOOD.iter().map(|(o, _)| *o));
    // the stock's pieces and notes on their way to the Quartermaster's bank (stock.rs)
    k.extend(crate::stock::objs());
    k
}

/// Plague City's reward scroll (ardougnescroll): reading it sets %elenaquest = 30, the real gate on Ardougne Teleport
/// (teleport.rs2). The server never sends that varp, so the courier records it (swarm::known) for web walking.
const ARDY_SCROLL: u16 = 1505;
const VARP_ELENA: u16 = 165;
const ELENA_READ: i32 = 30;
static READING: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);
fn read_scroll(m: &Member, w: &World) -> Option<Vec<Action>> {
    if crate::known::get(&m.name, VARP_ELENA).unwrap_or(0) >= ELENA_READ { return None; }
    // read it (the op's done when the scroll is gone: memorised, or burnt because it was read before)
    let was_reading = READING.lock().remove(&m.name);
    if was_reading && !w.has(ARDY_SCROLL) {
        crate::known::set(&m.name, VARP_ELENA, ELENA_READ);
        note(m, w, "read the Ardougne Teleport scroll", 0);
        return None;
    }
    if w.has(ARDY_SCROLL) {
        READING.lock().insert(m.name.clone());
        note(m, w, "reading the Ardougne Teleport scroll", 0);
        return Some(vec![Action::OpHeld { obj: ARDY_SCROLL, until: Cond::Lacks(ARDY_SCROLL), timeout: 10 }]);
    }
    // none held: Edmond hands out another while it's unread (edmond.rs2; if it's in the bank he only says so)
    note(m, w, "a new Ardougne Teleport scroll from Edmond", 0);
    let (l, x, z) = crate::quest::elena::AT_EDMOND;
    if w.dist(x, z) > 6 { return Some(vec![Action::Travel(Goal::near(l, x, z, 3))]); }
    Some(vec![Action::OpNpc { op: 1, ntype: crate::quest::elena::EDMOND, until: Cond::ChatOpen, timeout: 20 },
        Action::Dialog { choices: vec!["Do you have any more of those scrolls?"], until: Cond::Has(ARDY_SCROLL), timeout: 30 }])
}

/// this quest is green in our quest list; None until the server has sent the list
fn quest_done(w: &World, id: &str) -> Option<bool> {
    let d = crate::quest::db()?;
    crate::quest::qstate(w, d.quests.get(id)?.com).map(|s| s == crate::quest::QState::Done)
}

/// The courier's plan. None: no way there (fleet.rs `lost`).
pub fn plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    // right after a login the stats haven't arrived (levels read 1): hold, or the escape below fires on hp 1 (Tia
    // Turner, 2026-11-18). A real account never has 0 hitpoints xp (hp 10 = 1,154 xp)
    if w.xp(STAT_HP) == 0 { return Some(vec![Action::Wait { until: Cond::HpAtLeast(2), timeout: 10 }]); }
    // the Buyer is here with our scimitar (supply.rs, ordered by fighter_tick): stand for the trade
    if crate::supply::hold_for_pickup(&m.name, w) { return Some(vec![]); }
    let food = survive::food_count(w);
    // the escape plan: out of food and low → the nearest bank, rest there (1 hp a minute) until fed or healed
    if food == 0 && w.level(STAT_HP) <= FLEE_HP {
        note(m, w, "escape: low hp, no food", 0);
        let (l, x, z) = survive::refuge(w, None);
        if w.dist(x, z) > 3 { return Some(vec![Action::Travel(Goal::near(l, x, z, 3))]); }
        return Some(vec![Action::Wait { until: Cond::HpAtLeast(FLEE_HP + 3), timeout: 400 }]);
    }
    // the food couriers (food below) does nothing else; nor do the loot runners (loot below) or the quest-supply producers
    if let Some(v) = crate::questsupply::plan(m, w, rt, sh) { return Some(v); }
    if let Some(v) = food::plan(m, w, rt, sh) { return Some(v); }
    if let Some(v) = loot::plan(m, w, rt, sh) { return Some(v); }
    // the iron shipment first (user, 2026-11-20), but never from inside Plague City's pockets (web walking can't leave them)
    if w.level(STAT_MAGIC) >= 37 && !crate::quest::elena::in_pocket(w) {
        if let Some(v) = ship_plan(m, w, rt, sh) { crate::quest::role::unguest(&m.name); return Some(v); }
    }
    // Plague City (Ardougne Teleport), as a guest of the quest role: it keeps its own items, eats and escapes (rcarmy's
    // questing hooks follow role::active), so nothing below runs meanwhile
    if w.level(STAT_MAGIC) >= MAGIC_GOAL {
        if let Some(done) = quest_done(w, ARDY_QUEST) {
            if !done {
                // food first, from the cooks (free, no fighting): with none in the bank the quest role's own supply
                // fights cows for beef, and with only the staff to hit them Wren died 3 times and Mira once to cows at
                // the Falador farm (2026-11-20). Topped up whenever we're outside the quest's pockets (West Ardougne,
                // the sewer, McGrubor's Wood: web walking can't leave those)
                let food = survive::food_count(w);
                let near = near_cooks(w);
                let want = crate::quest::role::survival(&m.name).map(|n| n.food).unwrap_or(0).max(QUEST_FOOD);
                if !crate::quest::elena::in_pocket(w) && (food < FOOD_MIN.max(want / 2) || (near && food < want)) {
                    crate::quest::role::unguest(&m.name);
                    return shrimps(m, w, rt);
                }
                crate::quest::role::guest(&m.name, ARDY_QUEST);
                note(m, w, "Plague City (Ardougne Teleport)", 0);
                if let Some(v) = crate::quest::role::plan(&m.name, w, rt) { return Some(v); }
                // resting after a stuck retry: hold at the bank, the role picks it up again
                let (l, x, z) = survive::refuge(w, None);
                return Some(if w.dist(x, z) > 3 { vec![Action::Travel(Goal::near(l, x, z, 3))] } else { vec![Action::WalkNear(x, z, 3)] });
            }
            crate::quest::role::unguest(&m.name);
            if let Some(v) = read_scroll(m, w) { return Some(v); }
        }
    }
    if w.inv.slots.iter().flatten().any(|(o, _)| !keep(w).contains(o)) { return Some(vec![Action::Drop { keep: keep(w) }]); }
    if w.level(STAT_MAGIC) < MAGIC_GOAL { return train(m, w, rt, sh); }
    // trained: the armour courier (user 2026-11-22: "keep the smiths in place and use couriers instead")
    if let Some(v) = ware_plan(m, w, rt, sh) { return Some(v); }
    // trained: law farming and deliveries come next (docs/COURIER.md build order 2-3); hold at the bank meanwhile
    // (a Wait that times out counts as a failure and 12 relog: WalkNear is done at once when we're there)
    note(m, w, "trained: waiting for the law-farm phase", 0);
    let (l, x, z) = survive::refuge(w, None);
    Some(if w.dist(x, z) > 3 { vec![Action::Travel(Goal::near(l, x, z, 3))] } else { vec![Action::WalkNear(x, z, 3)] })
}

/// Magic training: staff, food, a rune batch, then strike the chickens one cast at a time.
fn train(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    // the staff of air: wielded, else bought at Zaff's with treasury coins (sold out or failed: air runes meanwhile)
    let staff = w.worn.count(STAFF_OF_AIR) > 0;
    let tried = ZAFF_TRIED.lock().get(&m.name).is_some_and(|t| t.elapsed() < ZAFF_RETRY);
    if !staff && w.has(STAFF_OF_AIR) { note(m, w, "wielding the staff", 0); return Some(vec![Action::Wield { obj: STAFF_OF_AIR, until: Cond::Worn(STAFF_OF_AIR), timeout: 10 }]); }
    if !staff && !tried {
        if w.inv.count(COINS) < STAFF_PRICE + 200 { note(m, w, "coins for a staff of air", 0); if let Some(v) = crate::fleet::want_coins(m, w, rt, sh, STAFF_COINS) { return Some(v); } }
        else {
            note(m, w, "buying a staff of air (Zaff)", 0);
            let v = crate::fleet::go(rt, w, ZAFF, &[], 3)?;
            if !v.is_empty() { return Some(v); }
            ZAFF_TRIED.lock().insert(m.name.clone(), Instant::now());
            return Some(vec![Action::Shop { npc: NPC_ZAFF, sell: vec![], buy: Some((STAFF_OF_AIR, STAFF_SLOT)), until: Cond::Has(STAFF_OF_AIR), timeout: 60 }]);
        }
    }
    // food: never cast without it. The Rimmington cooks' desk hands out cooked shrimps
    let food = survive::food_count(w);
    if food < FOOD_MIN || (food < FOOD_CARRY && near_cooks(w)) { return shrimps(m, w, rt); }
    // the shop visit (user, 2026-11-19: "fall back to worse spells as we can, and buy the whole rune stock"): at the
    // shop, spell by spell best first, buy its runes until what we hold covers the xp left to MAGIC_GOAL or the shop
    // runs out; a rune it didn't fill is short there for a while. Then cast down the list, back only when nothing is left
    let visit = VISIT.lock().get(&m.name).cloned();
    if let Some((i, t, tried, targets)) = visit {
        let shop = &SHOPS[i];
        if t.elapsed() < Duration::from_secs(600) && w.dist(shop.at.0, shop.at.1) <= 6 {
            // runes the last spell's buy didn't fill: short here
            for (o, n) in &targets { if w.inv.count(*o) < *n { SHORT.lock().insert((i, *o), Instant::now()); } }
            let left_xp = xp_left(w);
            let next = usable(w).find(|s| !tried.contains(&s.com) && needs(s, staff).iter().all(|(o, _, _)| !short(i, *o)));
            if let (Some(sp), true) = (next, held_xp(w, staff) < left_xp) {
                let want = (left_xp - held_xp(w, staff)) * 10 / sp.xp10 + 5;
                let need = needs(sp, staff);
                let tg: Vec<(u16, u32)> = need.iter().map(|(o, n, _)| (*o, (w.inv.count(*o) + want * n).min(MAX_HELD))).collect();
                VISIT.lock().entry(m.name.clone()).and_modify(|v| { v.2.push(sp.com); v.3 = tg.clone(); });
                note(m, w, &format!("buying runes (spell {}, npc {}, {} casts)", sp.com, shop.npc, want), 0);
                return Some(need.iter().zip(&tg).map(|((o, _, slot), (_, target))| Action::Shop { npc: shop.npc, sell: vec![], buy: Some((*o, *slot)),
                    // the shop running out ends the buy, not as a failure (12 in a row relogged Tia and Mira, 2026-11-19)
                    until: Cond::Any(vec![Cond::AtLeast(*o, *target), Cond::Msg("The shop has run out of stock")]),
                    timeout: 180 }).collect());
            }
        }
        VISIT.lock().remove(&m.name);
    }
    // cast the best spell we hold runes for, down the list
    let castable = usable(w).find(|s| casts(w, &needs(s, staff)) > 0);
    let Some(sp) = castable else {
        let Some(i) = shop_for(m, w, staff) else {
            note(m, w, "rune shops sold out: waiting for a restock", 0);
            return Some(vec![Action::WalkNear(CHICKENS.0, CHICKENS.1, 4)]);
        };
        // coins for the best spell's runes to the goal at this shop's worst price (bounded): the treasury trip is long
        let best = usable(w).next().unwrap_or(&SPELLS[SPELLS.len() - 1]);
        let casts_left = (xp_left(w) * 10 / best.xp10 + 5).min(MAX_HELD);
        let budget = (batch_price(&needs(best, staff), i) * casts_left / RUNE_BATCH).clamp(10_000, 150_000);
        if w.inv.count(COINS) < budget / 2 { note(m, w, "coins for runes", 0); return crate::fleet::want_coins(m, w, rt, sh, budget); }
        let shop = &SHOPS[i];
        note(m, w, &format!("to the rune shop (npc {})", shop.npc), 0);
        let v = crate::fleet::go(rt, w, shop.at, &[], 3)?;
        if !v.is_empty() { return Some(v); }
        VISIT.lock().insert(m.name.clone(), (i, Instant::now(), vec![], vec![]));
        return Some(vec![Action::WalkNear(shop.at.0, shop.at.1, 3)]);
    };
    let left = casts(w, &needs(sp, staff));
    // cast, one per action (done when the spell's first rune is used): whatever is fighting us first, else the nearest chicken or
    // cow nobody else is fighting (an npc facing another player is theirs: single combat; 0xffff faces nobody)
    note(m, w, &format!("training magic (spell {}{})", sp.com, if staff { "" } else { ", no staff" }), left);
    let v = crate::fleet::go(rt, w, CHICKENS, &[], 5)?;
    if !v.is_empty() { return Some(v); }
    let me = w.pos().map(|p| (p.0, p.1)).unwrap_or(CHICKENS);
    let mine = w.pid.map(|p| p.wrapping_add(PID_FACE));
    let near = |n: &&rs_proto::npc::Npc, c: (i32, i32)| (n.x - c.0).abs().max((n.z - c.1).abs()) <= 8;
    let target = |n: &&rs_proto::npc::Npc| (n.ntype == NPC_CHICKEN && near(n, CHICKENS)) || (n.ntype == NPC_COW && near(n, COWS));
    // a cast that gained no xp failed (taken, or out of sight across the pen fence): skip that npc a while. Three
    // couriers kept re-trying the same two (#457/#458 "taken or unreachable", 2026-11-19)
    {
        let mut tried = TRIED.lock();
        if let Some((nid, xp)) = tried.remove(&m.name) { if w.xp(STAT_MAGIC) == xp { SKIP.lock().insert((m.name.clone(), nid), Instant::now()); } }
    }
    let skip = |n: &&rs_proto::npc::Npc| SKIP.lock().get(&(m.name.clone(), n.nid)).is_some_and(|t| t.elapsed() < SKIP_FOR);
    let pick = w.npcs.list.iter().filter(target).filter(|n| !skip(n)).find(|n| Some(n.face) == mine)
        .or_else(|| w.npcs.list.iter().filter(target).filter(|n| !skip(n)).filter(|n| n.face == 0xffff || n.face < PID_FACE || Some(n.face) == mine)
            .min_by_key(|n| ((n.x - me.0).abs().max((n.z - me.1).abs()), n.nid)));
    let Some(c) = pick else { return Some(vec![Action::WalkNear(CHICKENS.0, CHICKENS.1, 4)]) };
    TRIED.lock().insert(m.name.clone(), (c.nid, w.xp(STAT_MAGIC)));
    Some(vec![Action::CastOnNpc { spell: sp.com, nid: c.nid, until: Cond::CountBelow(sp.runes[0].0, w.inv.count(sp.runes[0].0)), timeout: 15 }])
}

/// Food: the cooks' food desk at the Rimmington range (no fighting, no coins)
fn shrimps(m: &Member, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    note(m, w, "fetching food (the Rimmington cooks' desk)", 0);
    to_cook_food(&m.name, w, rt)
}

/// Walk to the cooks' waiting tile (couriers' food, and the gatherers' poison food: fleet::food_trip). Standing there, the
/// fleet think takes over: the owner cook's food desk (fleet::cook_food_desk) hands cooked shrimps over.
pub fn to_cook_food(name: &str, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let (_, wait) = cooks()?;
    ERRAND.lock().insert(name.to_string(), Instant::now());
    crate::fleet::go(rt, w, wait, &[], 3)
}
/// bot → when it last set out for the cooks' food (only a bot on the errand stands at the desk: others pass the room)
static ERRAND: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
pub fn food_errand(name: &str) -> bool { ERRAND.lock().get(name).is_some_and(|t| t.elapsed() < Duration::from_secs(900)) }
pub fn food_errand_end(name: &str) { ERRAND.lock().remove(name); }
/// within `r` tiles of the cooks' waiting tile
pub fn by_cooks(w: &World, r: i32) -> bool { cooks().is_some_and(|(_, (x, z))| w.dist(x, z) <= r) }

/// the cooks' room and the courier's waiting tile in it (fleet-sites.json: the first fishing site with a cook room)
fn cooks() -> Option<([i32; 4], (i32, i32))> {
    let s = crate::fleet::sites().sites.iter().find(|x| x.cook_room.is_some())?;
    let room = s.cook_room?;
    let wait = s.cook_wait.or(s.cook_idle).map(|[x, z]| (x, z)).unwrap_or(((room[0] + room[2]) / 2, (room[1] + room[3]) / 2));
    Some((room, wait))
}
fn near_cooks(w: &World) -> bool { by_cooks(w, 8) }

/// Every frame (fleet think): the tick-eater; out of food under attack → drop the action and escape to the nearest bank
pub fn tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>) {
    static EATERS: LazyLock<Mutex<HashMap<String, survive::Eater>>> = LazyLock::new(Default::default);
    let r = EATERS.lock().entry(name.to_string()).or_default().tick(w, out);
    if let survive::Tick::Flee(why) = r {
        if w.inv.count(crate::fleet::CERT_IRON) > 0 { FLED_LOADED.lock().insert(name.to_string()); }
        sh.lock().event(format!("{name}: COURIER escape: {why}"));
        let (l, x, z) = survive::refuge(w, None);
        exec.set(vec![Action::Travel(Goal::near(l, x, z, 3))]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// the first Carrier by name ships iron only while the Quartermaster wants it; otherwise all three serve the anvils
    #[test]
    fn the_shipper_exists_only_while_iron_is_wanted() {
        let mut s = Shared::default();
        for n in ["Mira Tanner", "Tia Turner", "Wren Chandl"] {
            s.roster.push(Member { name: n.into(), job: crate::army::Job::Carrier, stage: 0, retired: false, site: None, anvil: None });
            s.live.insert(n.into(), crate::army::Live { online: true, ..Default::default() });
        }
        assert_eq!(shipper(&s).as_deref(), Some("Mira Tanner"));
        assert_eq!(crate::supply::couriers(&s), vec!["Tia Turner".to_string(), "Wren Chandl".to_string()]);
        s.fleet.stock.insert(crate::fleet::CERT_IRON, IRON_WANT);
        assert_eq!(shipper(&s), None, "the Quartermaster is full: no shipper");
        assert_eq!(crate::supply::couriers(&s).len(), 3, "Mira serves the anvils too");
    }
    /// BACKLOG 57: the second bar run takes another bar the furnace side can fill, or the same bar with two keepers; never a third, never with two couriers
    #[test]
    fn a_second_run_takes_another_bar_or_a_second_keeper() {
        let (iron, adamant, steel) = (2351u16, 2361u16, 2353u16);
        let list = vec![(adamant, 4), (iron, 90), (steel, 300)];
        assert_eq!(first_run_pick(&list), Some((iron, 90)), "the first run: the first the furnace side can fill (4 adamant is under BAR_MIN)");
        assert_eq!(first_run_pick(&[(adamant, 4)]), Some((adamant, 4)), "else the first short: the run is refused on the BAR_MIN check");
        let one = |_: u16| 1usize; let two = |_: u16| 2usize;
        assert_eq!(second_run_pick(&list, &[iron], &one, 3, 2), Some((steel, 300)), "iron is out with one keeper: the steel is next");
        assert_eq!(second_run_pick(&list, &[iron], &two, 3, 2), Some((iron, 90)), "two keepers hold iron: a second iron run");
        assert_eq!(second_run_pick(&list, &[steel], &one, 3, 2), Some((iron, 90)));
        assert_eq!(second_run_pick(&[(iron, 90)], &[iron], &one, 3, 2), None, "the one keeper's stack is on its way");
        assert_eq!(second_run_pick(&[(adamant, 4)], &[iron], &one, 3, 2), None, "a second run is never a thin one");
        assert_eq!(second_run_pick(&list, &[iron, steel], &two, 3, 2), None, "two runs are out: BAR_RUNS");
        assert_eq!(second_run_pick(&list, &[iron], &two, 2, 2), None, "two couriers: one stays at the anvils");
    }
    #[test]
    fn a_bar_run_over_five_minutes_is_over() {
        CARRY.lock().insert("T Bar".into(), Instant::now());
        assert!(!carry_over("T Bar"));
        CARRY.lock().insert("T Bar".into(), Instant::now() - CARRY_MAX - Duration::from_secs(1));
        assert!(carry_over("T Bar"));
        assert!(CARRY.lock().get("T Bar").is_none());
        assert!(CARRY_SKIP.lock().get("T Bar").is_some_and(|t| *t > Instant::now()));
    }
    /// the carried bars are never junk: the courier dropped every ferried bar (keep() lacked them), ferried 0 for 4 h
    #[test]
    fn carried_bars_are_kept() {
        let k = keep(&World::default());
        for o in [2351u16, 2352, 2353, 2354, 2359, 2360] { assert!(k.contains(&o), "{o}"); }
    }
    #[test]
    fn a_pack_full_of_food_banks_the_surplus() {
        // Tia Turner (25 slots, 12 food) and Wren Chandl (21, 12) took no wares at the anvils (2026-11-22)
        assert!(food_surplus(25, 12));
        assert!(food_surplus(21, 12));
        assert!(!food_surplus(20, 12));
        assert!(!food_surplus(25, FOOD_CARRY));
    }
    #[test]
    fn spells_by_level() {
        assert_eq!(spell(1).com, 1152);
        assert_eq!(spell(4).com, 1152);
        assert_eq!(spell(5).com, 1154);
        assert_eq!(spell(12).com, 1156);
        assert_eq!(spell(16).com, 1158);
        assert_eq!(spell(40).com, 1169);
        assert_eq!(spell(45).com, 1172);
    }
    #[test]
    fn law_line_wins_at_the_pickup() {
        assert!(law_wins(true, true));
        assert!(!law_wins(true, false));
        assert!(law_wins(false, false));
    }
    #[test]
    fn a_batch_is_small() {
        // fire strike: 100 mind (300 gp) + 300 fire (1,200 gp)
        assert_eq!(batch_price(&needs(spell(1), true), 0), 1560);
        assert_eq!(batch_price(&needs(spell(13), false), 0), 11_960);
        assert_eq!(batch_price(&needs(spell(13), true), 1), 9_150);
        assert!(SPELLS.iter().all(|s| needs(s, false).iter().all(|(_, n, _)| RUNE_BATCH * n <= 400)));
    }
}


/// freeze diagnostics (locks.rs): which of this module's static mutexes are held right now
pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
    crate::held!(v, ROWS);
    crate::held!(v, VISIT);
    food::lock_probe(v);
    loot::lock_probe(v);
}

// ---------------------------------------------------------------- shipments (docs/COURIER.md build order 2-3)
// `ardy_iron` (user, 2026-11-20: "get the smithing going ... a ton of ore for our couriers to use, with teleports"):
// ~290k iron ore sits in the Ardougne hub Diggers' banks while the Falador Quartermaster runs dry. One courier at a time:
//   laws from the Steels (they hold the only 160, 8 each) → the trip's runes (1 law, 1 water, 3 air: the renderer
//   doesn't count the staff of air) and food → the Ardougne south bank (iron_zoo's haul bank) → every note the hub
//   Diggers hand over (no load cap: user, "with a risk factor of 0 we should take them all") → Falador Teleport, only
//   when webwalk renders the loaded leg at risk 0 → the Quartermaster's desk.
// Every step is read from the inventory and position, never a module static (a reload broke two desks on 2026-11-20).

/// the pickup: the Ardougne south bank, iron_zoo's haul bank (13 Diggers, ~170k ore)
pub const PICKUP_BOOTH: (u16, i32, i32) = (2213, 2656, 3283);
pub const PICKUP: (i32, i32) = (2656, 3284);
/// ship while the Quartermaster holds fewer iron notes than this
pub const IRON_WANT: u32 = 3000;
/// the loaded leg's runes: Falador Teleport (magic_spells.dbrow: 1 law, 1 water, 3 air)
const TRIP_RUNES: [(u16, u32); 3] = [(LAW, 1), (WATER, 1), (AIR, 3)];
/// laws a courier carries (the rest wait in its bank: runes in small batches, user 2026-11-18)
const LAWS_CARRIED: u32 = 3;
/// leave the pickup once no note has come in for this long (the Diggers walk over from their rocks)
const PICKUP_QUIET: Duration = Duration::from_secs(120);
/// boat fares for the empty leg to the hub (Port Sarim → Karamja → Brimhaven → Ardougne, 30 each, with a margin)
const FARE_COINS: u32 = 100;

/// a hub Digger's banked iron, as it last saw its bank (fleet.rs reports it): who still has ore for the pickup
static HUB_IRON: LazyLock<Mutex<HashMap<String, (u32, Instant)>>> = LazyLock::new(Default::default);
pub fn report_hub_iron(name: &str, n: u32) { HUB_IRON.lock().insert(name.to_string(), (n, Instant::now())); }
fn hub_iron_total() -> u32 { HUB_IRON.lock().values().map(|(n, _)| *n).sum() }
/// the last note that came in at the pickup, per courier
static PICKUP_LAST: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// Steel → the courier collecting its laws (the Steel's side pauses for the trade when that courier is beside it)
static LAW_FROM: LazyLock<Mutex<HashMap<String, (String, Instant)>>> = LazyLock::new(Default::default);
/// a Steel's laws, carried + banked, as it last saw its bank (law_giver_tick reports): the Steels keep their 8 laws
/// (Monk's Friend) banked, so their inventories show none
static STEEL_LAWS: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
/// a courier that fled while carrying notes: bank them before anything else (gate 4: the escape banks the load)
static FLED_LOADED: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);

pub fn pickup_desk() -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "iron_pickup", flow: crate::desk::Flow::ToOwner, at: PICKUP, radius: 6, timeout: Duration::from_secs(15), requeue: crate::desk::Requeue::IfHolding }
}
fn law_desk(at: (i32, i32)) -> crate::desk::DeskSpec {
    crate::desk::DeskSpec { level: 0, name: "law_in", flow: crate::desk::Flow::ToOwner, at, radius: 8, timeout: Duration::from_secs(15), requeue: crate::desk::Requeue::Never }
}
/// the courier on the shipment: the first online Carrier by name (one at a time while it's proven)
pub fn shipper(s: &Shared) -> Option<String> {
    // none while the Quartermaster holds all the iron it wants: the shipper idled at the Falador bank ("waiting for the law-farm phase")
    // while two couriers served every ware, and was the one that started a bar run when it flickered offline (2026-11-22)
    if s.fleet.stock_of(crate::fleet::CERT_IRON) >= IRON_WANT { return None; }
    s.roster.iter().filter(|m| m.job == crate::army::Job::Carrier && !m.retired && !special(m) && s.live.get(&m.name).is_some_and(|l| l.online)).map(|m| m.name.clone()).min()
}
/// is a courier collecting at the pickup right now (standing there)? For the hub Diggers' side (fleet.rs)
pub fn collecting(s: &Shared) -> Option<String> {
    let c = shipper(s)?;
    let l = s.live.get(&c)?;
    l.pos.filter(|(x, z, lv)| *lv == 0 && (x - PICKUP.0).abs().max((z - PICKUP.1).abs()) <= 4).map(|_| c)
}
fn at_pickup(w: &World) -> bool { w.pos().is_some_and(|p| p.2 == 0) && w.dist(PICKUP.0, PICKUP.1) <= 4 }
fn qm_iron(sh: &Arc<Mutex<Shared>>) -> u32 { sh.lock().fleet.stock_of(crate::fleet::CERT_IRON) }
/// the Ardougne hub's Diggers' load (ToOwner: everything noted they hold)
pub fn pickup_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    s.live.get(partner).is_some_and(|l| l.inv.iter().any(|(o, _)| *o == crate::fleet::CERT_IRON)).then(|| vec![(crate::fleet::CERT_IRON, 0)])
}
pub fn law_load(s: &Shared, _: &crate::desk::DeskSpec, partner: &str) -> Option<crate::desk::Load> {
    s.live.get(partner).is_some_and(|l| l.inv.iter().any(|(o, _)| *o == LAW)).then(|| vec![(LAW, 0)])
}
/// The courier's desk duty this frame (fleet think, before the plan): the pickup desk at the hub bank, or the law desk
/// beside the Steel it's collecting from. Some(spec) = run owner_tick with it and skip the plan.
pub fn desk_now(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, window_recent: bool) -> Option<crate::desk::DeskSpec> {
    // notes coming in at the pickup keep the courier there (ship_plan: PICKUP_QUIET)
    {
        static SEEN: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(Default::default);
        let n = w.inv.count(crate::fleet::CERT_IRON);
        let mut seen = SEEN.lock();
        if seen.insert(name.to_string(), n).is_some_and(|was| n > was) { notes_in(name); }
    }
    // the armour courier stationed at the Varrock anvils: the Smiths' handover desk (supply.rs)
    {
        let ws = crate::supply::ware_desk();
        let here = w.pos().is_some_and(|(x, z, l)| l == 0 && (x - ws.at.0).abs().max((z - ws.at.1).abs()) <= ws.radius);
        // a called Steel standing in the law line wins over the anvil desks (Tia stood at the anvils waiting for laws, and the ware
        // desk closed every law window as a stranger's: "no line of ours holds", Bo/Cy/Gus Steel, 2026-11-25)
        let law_first = here && {
            let me = w.pos();
            let spec = me.map(|p| law_desk((p.0, p.1)));
            let called: Vec<String> = LAW_FROM.lock().iter().filter(|(_, (c, _))| c == name).map(|(s, _)| s.clone()).collect();
            let near = me.is_some_and(|me| { let s = sh.lock(); called.iter().any(|st| s.live.get(st).and_then(|l| l.pos).is_some_and(|sp| sp.2 == me.2 && (sp.0 - me.0).abs().max((sp.1 - me.1).abs()) <= 8)) });
            near && spec.as_ref().is_some_and(|sp| crate::desk::has_work(sh, sp))
        };
        if law_first { return Some(law_desk((w.pos()?.0, w.pos()?.1))); }
        if here && (window_recent || crate::desk::has_work(sh, &ws) || crate::desk::has_work(sh, &crate::supply::anvil_bar_desk())) && crate::supply::station_courier(&sh.lock()).as_deref() == Some(name) { return Some(ws); }
    }
    let at_pk = at_pickup(w) && (window_recent || crate::desk::has_work(sh, &pickup_desk()));
    // a Digger being served keeps the pickup desk; otherwise a called Steel in the law line wins even at the pickup (the courier
    // waits for laws standing there, and the pickup desk closed every law window as a stranger's: "no line of ours holds",
    // Bo/Cy/Fen Steel looped for good, 2026-11-22)
    let pickup_serving = crate::desk::current(sh, &pickup_desk()).is_some();
    if at_pk && pickup_serving { return Some(pickup_desk()); }
    let me = w.pos()?;
    let called: Vec<String> = LAW_FROM.lock().iter().filter(|(_, (c, _))| c == name).map(|(s, _)| s.clone()).collect();
    if called.is_empty() { return at_pk.then(pickup_desk); }
    let near = { let s = sh.lock(); called.iter().any(|st| s.live.get(st).and_then(|l| l.pos).is_some_and(|sp| sp.2 == me.2 && (sp.0 - me.0).abs().max((sp.1 - me.1).abs()) <= 8)) };
    let spec = law_desk((me.0, me.1));
    if near && (window_recent || crate::desk::has_work(sh, &spec)) && law_wins(at_pk, crate::desk::has_work(sh, &spec)) { return Some(spec); }
    at_pk.then(pickup_desk)
}
/// at the pickup with both desks live: the law line wins when it has anyone (the pickup has no current partner here)
fn law_wins(at_pickup_desk: bool, law_line: bool) -> bool { !at_pickup_desk || law_line }
pub fn heard_request(sh: &Arc<Mutex<Shared>>, name: &str, w: &World, who: &str) {
    // (bar_anvil too: without it the stationed courier never answered an anvil Smith's request, every turn timed out at 12 s)
    crate::desk::heard_request(sh, &[&pickup_desk(), &crate::supply::ware_desk(), &crate::supply::anvil_bar_desk(), &crate::supply::give_desk(name, crate::supply::HUB), &food::spec(0), &food::spec(1), &crate::questsupply::in_desk(), &crate::questsupply::out_desk()], who, w.frames);
    if let Some(p) = w.pos() { crate::desk::heard_request(sh, &[&law_desk((p.0, p.1))], who, w.frames); }
    // (the trout Fisher's feather meet: fleet::think drained the messages before meet_tick could read them, and the holder's
    // every request timed out at 20 s: Mae Steel at Draynor, 2026-11-26)
    if let Some(d) = crate::chatmarket::wanter_desk(name) { crate::desk::heard_request(sh, &[&d], who, w.frames); }
    // (the loot desks: without them a runner never answered a Steel's trade request; Cy Steel's first turn sat to the 30 s timeout)
    let loot: Vec<crate::desk::DeskSpec> = loot::PENS.iter().filter_map(|e| loot::desk(e.1)).collect();
    crate::desk::heard_request(sh, &loot.iter().collect::<Vec<_>>(), who, w.frames);
}
/// a note arrived at the pickup (fleet think sees the count rise)
pub fn notes_in(name: &str) { PICKUP_LAST.lock().insert(name.to_string(), Instant::now()); }

/// The shipment step, ahead of training and Plague City. None: nothing to ship now (or not our turn).
/// Bank to bank (user, 2026-11-21: "if we are travelling from one bank to another we can bank the valuables"): banks
/// are per account and shared, so the notes go into the bank at the pickup and come out at the Falador west bank beside
/// the Quartermaster. The courier never travels loaded: no load to lose, no teleport, no laws needed.
fn ship_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    use crate::exec::BankOp;
    let cert = crate::fleet::CERT_IRON;
    let notes = w.inv.count(cert);
    // a bank stores noted items unnoted: the collected notes sit there as raw iron ore (440), never as 441 notes, so
    // counting `cert` read 0 forever and the shipment never ran (~84k ore in Mira Tanner's bank, 2026-11-22)
    let banked = if w.bank_seen { w.bank.count(crate::fleet::IRON) } else { 0 };
    let qm = crate::fleet::sites().qm();
    let qm_booth = crate::fleet::sites().booth();
    let at_qm = w.pos().is_some_and(|p| p.2 == 0) && w.dist(qm.0, qm.1) <= 3;
    FLED_LOADED.lock().remove(&m.name);
    // holding notes
    if notes > 0 {
        // at the pickup: keep collecting while notes still come in, then into the bank here
        if at_pickup(w) {
            let last = *PICKUP_LAST.lock().entry(m.name.clone()).or_insert_with(Instant::now);
            // keep collecting only while our bank is short of a shipment: the 13 hub Diggers hand notes over every
            // minute or two, so PICKUP_QUIET alone never ran out and the courier never left (84k banked, 2026-11-22)
            if last.elapsed() < PICKUP_QUIET && hub_iron_total() > 0 && banked < IRON_WANT {
                note(m, w, &format!("collecting at the Ardougne south bank ({notes} notes, {} still banked at the hub)", hub_iron_total()), 0);
                return Some(vec![]);
            }
            note(m, w, &format!("banking {notes} collected notes at the pickup"), 0);
            return Some(vec![Action::BankOps { booth: PICKUP_BOOTH, ops: vec![BankOp::DepositAll(cert)], timeout: 60 }]);
        }
        // at the Quartermaster: the desk takes them (fleet think: wants_desk → desk::partner_tick at qm_in)
        if at_qm { note(m, w, &format!("handing {notes} iron notes to the Quartermaster"), 0); return Some(vec![]); }
        // anywhere else (a reload or an escape mid-errand): into the nearest bank, never carried on a trip
        note(m, w, &format!("banking {notes} notes before travelling"), 0);
        return match crate::fleet::nearest_bank(rt, w)? {
            Ok(b) => Some(vec![Action::BankOps { booth: b, ops: vec![BankOp::DepositAll(cert)], timeout: 60 }]),
            Err(_) => Some(vec![]), // no bank in reach without travelling: stand (a hold, not a loaded trip)
        };
    }
    // the delivery: notes in our bank and the Quartermaster wants iron → to its bank, out, hand over
    if banked > 0 && qm_iron(sh) < IRON_WANT {
        if w.pos().is_some_and(|p| p.2 == 0) && w.dist(qm_booth.1, qm_booth.2) <= 4 {
            note(m, w, &format!("withdrawing {banked} notes at the Falador west bank"), 0);
            return Some(vec![Action::BankOps { booth: qm_booth, ops: vec![BankOp::Withdraw { obj: crate::fleet::IRON, got: cert, noted: true, min: 1 }], timeout: 60 }]);
        }
        // Falador Teleport when we can (user: "much faster and more efficient"): its runes first, laws from the Steels;
        // none to be had (no Steel holds laws) → the boats (runes_plan returns None)
        if let Some(v) = runes_plan(m, w, rt, sh) { return Some(v); }
        if let Some(v) = trip_ready(m, w, rt, sh) { return Some(v); }
        note(m, w, &format!("to the Falador west bank ({banked} notes banked{})", if TRIP_RUNES.iter().all(|(o, n)| w.inv.count(*o) >= *n) { ", by teleport" } else { ", by boat: no laws" }), 0);
        return Some(vec![Action::Travel(Goal::near(0, qm_booth.1, qm_booth.2 + 1, 2))]);
    }
    let mine = shipper(&sh.lock()).as_deref() == Some(m.name.as_str());
    if !mine || qm_iron(sh) >= IRON_WANT { return None; }
    // our own bank may hold the notes we collected (banks are per account): a fresh session has never seen it, so
    // `banked` read 0 and the delivery above never ran, while ~84k notes sat in Mira Tanner's bank (2026-11-22). Look first.
    if !w.bank_seen {
        note(m, w, "checking our bank for collected notes", 0);
        return match crate::fleet::nearest_bank(rt, w)? {
            Ok(b) => Some(vec![Action::BankOps { booth: b, ops: vec![], timeout: 30 }]),
            Err(trip) => Some(trip),
        };
    }
    if hub_iron_total() == 0 && !HUB_IRON.lock().is_empty() { return None; } // the hub is dry (as last seen)
    // the collection: empty to the pickup
    if at_pickup(w) {
        PICKUP_LAST.lock().entry(m.name.clone()).or_insert_with(Instant::now);
        note(m, w, &format!("waiting at the Ardougne south bank for the hub Diggers ({} banked there)", hub_iron_total()), 0);
        return Some(vec![]);
    }
    if let Some(v) = trip_ready(m, w, rt, sh) { return Some(v); }
    note(m, w, "to the Ardougne south bank (iron pickup)", 0);
    PICKUP_LAST.lock().remove(&m.name);
    Some(vec![Action::Travel(Goal::near(0, PICKUP.0, PICKUP.1, 2))])
}

// ---------------------------------------------------------------- the armour courier (supply.rs)
/// wares held before the courier sets out (the Smiths make a few at a time, and the Steels are 150-240 tiles off)
const WARE_BATCH: u32 = 4;
/// ...or the oldest wares have waited this long
const WARE_WAIT: Duration = Duration::from_secs(150);
/// bars worth a carry: the furnace side holds at least this many of the bar an anvil Smith lacks
pub const BAR_MIN: u32 = 8;
/// a bar run not paid by now is over (no keeper came), and not tried again for as long
const CARRY_MAX: Duration = Duration::from_secs(5 * 60);
/// courier → when its bar run started; courier → no run until
static CARRY: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
static CARRY_SKIP: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
/// The think at the bar spot (fleet.rs): the run of `bar` is paid (the notes are in the pack): counted with the seconds since it registered
pub fn carry_paid(name: &str, bar: u16) { if let Some(t) = CARRY.lock().remove(name) { crate::barflow::run_paid(bar, t.elapsed().as_secs()); } }
/// The think's check at the bar spot (fleet.rs): this run has waited CARRY_MAX unpaid, it is over (skipped as long)
pub fn carry_over(name: &str) -> bool {
    let over = CARRY.lock().get(name).is_some_and(|t| t.elapsed() > CARRY_MAX);
    if over { crate::barflow::run_timeout(); CARRY.lock().remove(name); CARRY_SKIP.lock().insert(name.to_string(), Instant::now() + CARRY_MAX); }
    over
}
/// when each armour courier last took on wares (the batch timer), and how many it held then
static WARE_GAIN: LazyLock<Mutex<HashMap<String, (Instant, u32)>>> = LazyLock::new(Default::default);

/// The armour courier's plan (user 2026-11-22): stand beside the Varrock west anvils, where the Smiths hand finished book
/// wares over (supply.rs `ware_desk`; the think runs the desk), then carry a batch to the Steels that ordered them
/// (`deliver_plan`, with Varrock/Lumbridge/Falador teleports when the kit is in the pack) and come back. The iron shipper
/// (`shipper`) is not one. None: not ours.
fn ware_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if shipper(&sh.lock()).as_deref() == Some(m.name.as_str()) { return None; }
    crate::supply::report_held(&m.name, w);
    let (held, dead) = crate::supply::ware_split(w);
    // (the mithril axes out of the bank for the Cutler are no dead wares: stock.rs axe_plan)
    let dead: Vec<u16> = dead.into_iter().filter(|o| !(*o == crate::stock::MITHRIL_AXE && crate::stock::axe_run(&m.name))).collect();
    let (sx, sz) = crate::supply::STATION;
    let at_station = w.pos().is_some_and(|p| p.2 == 0) && w.dist(sx, sz) <= 6;
    // a pack over COURIER_FULL gets no wares from the Smiths (station_courier skips it, courier_room is 0): two couriers carried 12
    // food each, 25 and 21 slots, and the ware_in desk never ran (2026-11-22). Bank the surplus food, keep FOOD_CARRY.
    if let Some(v) = surplus_food_plan(m, w, rt) { return Some(v); }
    // wares no open order wants any more (dead weight: they kept `held` above 0, so no bar run ever started, and cost the Smiths their room)
    if let Some(v) = dead_wares_plan(m, w, rt, &dead) { return Some(v); }
    // the Smiths' stock notes into the Varrock west bank at once (stock.rs; they rode with a batch of book wares and took the room the
    // Smiths' hand-overs need: Mira Tanner at room 0, every Smith "handover blocked", 2026-11-25)
    if at_station && crate::stock::has_certs(w) && !crate::stock::on_run(&m.name) { if let Some(v) = stock_errand(m, w, rt, sh, at_station) { return Some(v); } }
    // a stock or axe run under way runs to its end: the bar notes it carries would walk it back to the anvils each step away
    // (Mira Tanner turned back with 235 bar notes 8 tiles short of the Cutler, 2026-11-25)
    if crate::stock::axe_run(&m.name) || crate::stock::on_run(&m.name) { if let Some(v) = stock_errand(m, w, rt, sh, at_station) { return Some(v); } }
    let waited = {
        let mut g = WARE_GAIN.lock();
        let e = g.entry(m.name.clone()).or_insert((Instant::now(), held));
        if held > e.1 || held == 0 { *e = (Instant::now(), held); }
        e.0.elapsed()
    };
    // (wares in the pack but no Steel ready for them: the courier stood at the anvils with 5-7 wares and no bar run ever started,
    // so the Smiths had no mithril and nothing was made or ferried for 70 min, 2026-11-24)
    let mut nothing_to_deliver = false;
    if held > 0 {
        let ready = held >= WARE_BATCH || waited >= WARE_WAIT;
        if ready {
            // food first (a Steel may stand anywhere on the surface), then the teleport kit; no laws to be had: walk
            if survive::food_count(w) < FOOD_MIN { note(m, w, "food before the delivery trip", 0); return shrimps(m, w, rt); }
            // (a pack too full for the kit's stacks goes without it: the shop refuses with "no inventory space" and the trip's walk is
            // the same, only slower; Tia Turner relogged on 17 of those, 2026-11-22)
            let missing = WARE_KIT.iter().filter(|(o, n)| w.inv.count(*o) < *n).count();
            if w.free_slots() > missing { if let Some(v) = kit_plan(m, w, rt, sh, &WARE_KIT) { if !v.is_empty() || !at_station { return Some(v); } } }
            if let Some(v) = crate::supply::deliver_plan(&m.name, w, sh) {
                let to = crate::supply::delivering_to(&m.name).unwrap_or_default();
                note(m, w, &format!("delivering {held} book wares (next: {to})"), 0);
                return Some(v);
            }
            nothing_to_deliver = true;
        } else if at_station {
            note(m, w, &format!("at the anvils with {held} wares, a batch is {WARE_BATCH}"), 0);
            return Some(vec![]);
        }
    }
    // the bar carry (user 2026-11-23: "sure lets use the carriers to move the bars"): the furnace keeper's bars as one noted stack
    // at the Falador bar spot (fleet.rs bar_note desk), walked to the anvil Smiths at the station (the think runs bar_anvil there)
    let carried: u32 = w.inv.slots.iter().flatten().filter(|(o, _)| crate::fleet::bar_type(*o).is_some()).map(|(_, n)| *n).sum();
    // (parked only while a Smith here would take them: three couriers stood at the anvils with ~300 steel notes each that no Smith
    // wanted, so no mithril run ever started, 2026-11-24. Unwanted notes ride along as one slot.)
    let holds = |b: u16| w.inv.count(b) + w.inv.count(crate::fleet::bar_cert(b)) > 0;
    let (wanted, on_run) = if carried == 0 { (false, false) } else {
        let s = sh.lock();
        // (a run for another bar, still unpaid: carry_plan keeps it going, not a walk back with the old notes)
        (crate::fleet::station_wants_bars(&s, &holds), s.fleet.bar_carry.get(&m.name).is_some_and(|b| !holds(*b)))
    };
    if carried > 0 && !on_run && (wanted || !at_station) {
        { let mut s = sh.lock(); s.fleet.bar_carry.remove(&m.name); }
        CARRY.lock().remove(&m.name);
        if !at_station { note(m, w, &format!("{carried} noted bars to the anvil Smiths"), 0); return Some(vec![Action::Travel(Goal::near(0, sx, sz, 3))]); }
        // (another courier parked here holds the station: this one may take a stock or axe run, or none ever starts while some anvil
        // Smith wants some bar: all three couriers stood here with bar notes, 0 runs in 20 min, 2026-11-25)
        let others = { let s = sh.lock(); let (sx, sz) = crate::supply::STATION;
            crate::supply::couriers(&s).iter().filter(|c| **c != m.name).any(|c| s.live.get(c).and_then(|l| l.pos).is_some_and(|(x, z, l)| l == 0 && (x - sx).abs().max((z - sz).abs()) <= 6)) };
        if others { if let Some(v) = stock_errand(m, w, rt, sh, at_station) { return Some(v); } }
        note(m, w, &format!("at the anvils with {carried} noted bars for the anvil Smiths"), 0);
        return Some(vec![]);
    }
    if held == 0 || nothing_to_deliver {
        // a stock run under way (or the Smiths' notes in the pack) comes first; a new one only when no bar run is due (stock.rs)
        if crate::stock::on_run(&m.name) || crate::stock::has_certs(w) || crate::stock::axe_run(&m.name) { if let Some(v) = stock_errand(m, w, rt, sh, at_station) { return Some(v); } }
        if let Some(v) = carry_plan(m, w, sh) { return Some(v); }
        if let Some(v) = stock_errand(m, w, rt, sh, at_station) { return Some(v); }
    }
    if !at_station {
        note(m, w, "back to the Varrock anvils", 0);
        return Some(vec![Action::Travel(Goal::near(0, sx, sz, 3))]);
    }
    note(m, w, "stationed at the Varrock anvils for the Smiths' wares", 0);
    Some(vec![])
}

/// The stock errands (stock.rs courier_plan): the Smiths' notes into the Varrock west bank, the run to the Quartermaster's bank
fn stock_errand(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>, at_station: bool) -> Option<Vec<Action>> {
    let bank = |ops: Vec<crate::exec::BankOp>| match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => Some(vec![Action::BankOps { booth: b, ops, timeout: 60 }]),
        Err(go) => Some(go),
    };
    let say = |t: &str| note(m, w, t, 0);
    // the Woodcutters' mithril axes first (tools beat armour for gatherers), then the run to the Quartermaster
    crate::stock::axe_plan(m, w, sh, at_station, &bank, &say).or_else(|| crate::stock::courier_plan(m, w, at_station, &bank, &say))
}
/// A bar run: while an anvil Smith is short of a bar the furnace side holds BAR_MIN of, and no other courier is on a run,
/// register for it (`fleet.bar_carry`) and wait at the Falador bar spot for the keeper's noted stack. None: no run.
fn carry_plan(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    let skip = CARRY_SKIP.lock().get(&m.name).is_some_and(|t| Instant::now() < *t);
    let (list, out, n_couriers, mine, keepers) = { let s = sh.lock();
        let couriers = crate::supply::couriers(&s);
        let list = crate::fleet::anvil_short_list(&s);
        let out: Vec<u16> = s.fleet.bar_carry.iter().filter(|(c, _)| **c != m.name && couriers.contains(c)).map(|(_, b)| *b).collect();
        let keepers: HashMap<u16, usize> = list.iter().map(|(b, _)| (*b, crate::fleet::keepers_with(&s, *b, BAR_MIN))).collect();
        (list, out, couriers.len(), s.fleet.bar_carry.contains_key(&m.name), keepers) };
    let pick = if out.is_empty() { first_run_pick(&list) } else { second_run_pick(&list, &out, &|b| keepers.get(&b).copied().unwrap_or(0), n_couriers, BAR_RUNS) };
    let why = match (pick, out.is_empty(), skip) {
        (None, _, _) if list.is_empty() => "no anvil Smith is short of bars".to_string(),
        (None, false, _) => "another courier is on a bar run".to_string(),
        (Some((bar, f)), _, _) if f < BAR_MIN => format!("the furnace side holds {f} of bar {bar} (a run needs {BAR_MIN})"),
        (_, _, true) => "skipped after a run that timed out".to_string(),
        _ => String::new(),
    };
    if !why.is_empty() {
        if mine { sh.lock().fleet.bar_carry.remove(&m.name); }
        CARRY.lock().remove(&m.name);
        if pick.is_none() && !out.is_empty() { crate::barflow::run_blocked(&m.name); } else { crate::barflow::run_unblocked(&m.name); }
        crate::fleet::bar_event(&mut sh.lock(), &m.name, format!("bar run waits: {why}"));
        return None;
    }
    let (bar, furnace) = pick?;
    // (holding that bar's notes already: a run would be "paid" on arrival by the notes it brought, a walk there and back for nothing)
    if w.inv.count(bar) + w.inv.count(crate::fleet::bar_cert(bar)) > 0 { return None; }
    if w.free_slots() == 0 { note(m, w, "bar run: no free slot for the notes", 0); return None; }
    let fresh = { let mut c = CARRY.lock(); if c.contains_key(&m.name) { false } else { c.insert(m.name.clone(), Instant::now()); true } };
    if fresh { crate::barflow::run_start(&m.name, bar, out.len() as u64 + 1); }
    { let mut s = sh.lock(); s.fleet.bar_carry.insert(m.name.clone(), bar);
      let k = crate::fleet::note_keeper(&s, bar);
      crate::fleet::bar_event(&mut s, &m.name, format!("bar run: {furnace} of bar {bar} at the furnace side, as notes from {}", k.as_deref().unwrap_or("nobody"))); }
    let spot = crate::fleet::BAR_SPOT;
    note(m, w, &format!("bar run: {furnace} bars at the furnace side, to the Falador bar spot"), 0);
    if !(w.pos().is_some_and(|p| p.2 == 0) && w.dist(spot.0, spot.1) <= 2) { return Some(vec![Action::Travel(Goal::near(0, spot.0, spot.1, 1))]); }
    Some(vec![])
}
/// Bar runs out at once (BACKLOG 57): the first run is as before; a second takes another bar (or the same one with two keepers holding it)
/// while a third courier stays at the anvils for the wares and the hand-outs. Measured with the DIAG line's "bar runs" part.
pub const BAR_RUNS: usize = 1;
/// couriers online for a second run (one runs, one runs, one stays at the anvils)
const SECOND_RUN_COURIERS: usize = 3;
/// no run is out: the bar `anvil_short` picks (the first the furnace side can fill, else the first short)
pub fn first_run_pick(list: &[(u16, u32)]) -> Option<(u16, u32)> {
    list.iter().find(|(_, have)| *have >= BAR_MIN).or(list.first()).copied()
}
/// a run is out (the bars of the other couriers' runs): a second one only for a bar the furnace side can fill now (at least BAR_MIN at its
/// keeper), that is not out, or is out with two keepers that hold BAR_MIN each (the first keeper's stack is on its way, the second's is next)
pub fn second_run_pick(list: &[(u16, u32)], out: &[u16], keepers: &dyn Fn(u16) -> usize, couriers: usize, runs: usize) -> Option<(u16, u32)> {
    if out.len() >= runs || couriers < SECOND_RUN_COURIERS { return None; }
    list.iter().find(|(b, have)| *have >= BAR_MIN && (!out.contains(b) || keepers(*b) >= 2)).copied()
}
/// Dead wares at the anvils: bank them (bank non-essentials), at the nearest bank. None: none held, or not near the station.
fn dead_wares_plan(m: &Member, w: &World, rt: &Routes, dead: &[u16]) -> Option<Vec<Action>> {
    let (sx, sz) = crate::supply::STATION;
    if dead.is_empty() || !(w.pos().is_some_and(|p| p.2 == 0) && w.dist(sx, sz) <= 12) { return None; }
    note(m, w, &format!("banking {} kinds of wares no order wants", dead.len()), 0);
    match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => Some(vec![Action::BankOps { booth: b, ops: dead.iter().map(|o| crate::exec::BankOp::DepositAll(*o)).collect(), timeout: 60 }]),
        Err(go) => Some(go),
    }
}
/// The ware courier near the anvils with a pack too full to take wares and more food than FOOD_CARRY: bank the food, take
/// FOOD_CARRY back. None: nothing to do.
/// a pack of `slots` used, `food` pieces: too full for wares, with food beyond what a courier carries
fn food_surplus(slots: usize, food: u32) -> bool { slots > crate::supply::COURIER_FULL && food > FOOD_CARRY }
fn surplus_food_plan(m: &Member, w: &World, rt: &Routes) -> Option<Vec<Action>> {
    let (sx, sz) = crate::supply::STATION;
    if !(w.pos().is_some_and(|p| p.2 == 0) && w.dist(sx, sz) <= 12) { return None; }
    let slots = w.inv.slots.iter().flatten().count();
    if !food_surplus(slots, survive::food_count(w)) { return None; }
    let mut held: Vec<(u16, u32)> = survive::FOOD.iter().map(|(o, _)| (*o, w.inv.count(*o))).filter(|(_, n)| *n > 0).collect();
    held.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let keep = held.first()?.0;
    note(m, w, &format!("{slots} slots: banking surplus food (keeps {FOOD_CARRY})"), 0);
    match crate::fleet::nearest_bank(rt, w)? {
        Ok(b) => {
            let mut ops: Vec<crate::exec::BankOp> = held.iter().map(|(o, _)| crate::exec::BankOp::DepositAll(*o)).collect();
            ops.push(crate::exec::BankOp::WithdrawN { obj: keep, n: FOOD_CARRY });
            Some(vec![Action::BankOps { booth: b, ops, timeout: 60 }])
        }
        Err(go) => Some(go),
    }
}

/// Before an empty leg: food, and the boat fares (Port Sarim ↔ Karamja ↔ Ardougne). None: ready.
fn trip_ready(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    if survive::food_count(w) < FOOD_MIN { return shrimps(m, w, rt); }
    if w.inv.count(COINS) < FARE_COINS { note(m, w, "coins for the boat fares", 0); return crate::fleet::want_coins(m, w, rt, sh, FARE_COINS * 2); }
    None
}

/// The trip's runes: laws (our bank, else a Steel's), water and air (a shop). None: we hold them all.
fn runes_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> { kit_plan(m, w, rt, sh, &TRIP_RUNES) }
/// the armour courier's teleport kit: Varrock (law, fire, air), Lumbridge (law, earth, air) and Falador (law, water, air) with
/// a spare of each (small batches, user 2026-11-18)
const WARE_KIT: [(u16, u32); 5] = [(LAW, 3), (AIR, 9), (FIRE, 2), (EARTH, 2), (WATER, 2)];
/// shop slot of a rune (Betty's and Aubury's stock: fire, water, air, earth, mind)
fn rune_slot(o: u16) -> usize { match o { FIRE => 0, WATER => 1, AIR => AIR_SLOT, EARTH => 3, _ => 4 } }
/// The kit's runes: laws (our bank, else a Steel's), the rest from a rune shop. None: we hold the kit.
fn kit_plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>, kit: &[(u16, u32)]) -> Option<Vec<Action>> {
    let laws = w.inv.count(LAW);
    // too many laws carried: the rest to the bank when we pass one (small batches)
    if laws > LAWS_CARRIED {
        if let Some(Ok(b)) = crate::fleet::nearest_bank(rt, w).filter(|r| r.is_ok()) {
            note(m, w, "banking the spare laws", 0);
            return Some(vec![Action::BankOps { booth: b, ops: vec![crate::exec::BankOp::DepositAll(LAW), crate::exec::BankOp::WithdrawN { obj: LAW, n: LAWS_CARRIED }], timeout: 45 }]);
        }
    }
    if laws == 0 {
        if w.bank_seen && w.bank.count(LAW) > 0 {
            note(m, w, "laws from our bank", 0);
            return match crate::fleet::nearest_bank(rt, w)? {
                Ok(b) => Some(vec![Action::BankOps { booth: b, ops: vec![crate::exec::BankOp::WithdrawN { obj: LAW, n: LAWS_CARRIED }], timeout: 45 }]),
                Err(trip) => Some(trip),
            };
        }
        return law_plan(m, w, sh);
    }
    LAW_FROM.lock().retain(|_, (c, _)| c != &m.name);
    LAW_WAIT.lock().remove(&m.name);
    // water and air: a small batch at a rune shop (Betty, Aubury: slots 1 and 2)
    let short: Vec<(u16, u32)> = kit.iter().filter(|(o, _)| *o != LAW).filter(|(o, n)| w.inv.count(*o) < *n).copied().collect();
    if short.is_empty() { return None; }
    if w.inv.count(COINS) < 200 { note(m, w, "coins for the trip's runes", 0); return crate::fleet::want_coins(m, w, rt, sh, 500); }
    let shop = SHOPS.iter().min_by_key(|s| w.dist(s.at.0, s.at.1))?;
    note(m, w, "buying the trip's runes", 0);
    let v = crate::fleet::go(rt, w, shop.at, &[], 3)?;
    if !v.is_empty() { return Some(v); }
    Some(short.iter().map(|(o, n)| Action::Shop { npc: shop.npc, sell: vec![], buy: Some((*o, rune_slot(*o))),
        until: Cond::Any(vec![Cond::AtLeast(*o, n * 5), Cond::Msg("The shop has run out of stock")]), timeout: 60 }).collect())
}

/// Laws from the Steels (user, 2026-11-20: "feel free to move the fighters to get law runes"): up to LAW_STEELS Steels
/// with laws (their bank's, as they last reported it) are called; each fetches its laws from the nearest bank, walks to
/// the courier and hands them over (law_giver_tick). The courier waits where it stands (a bank, by the time it asks).
const LAW_STEELS: usize = 3;
/// a called Steel that hasn't delivered in this long is let go (dead, stuck, logged out)
const LAW_WAIT_MAX: Duration = Duration::from_secs(300);
const LAW_RETRY: Duration = Duration::from_secs(900);
/// courier → when it first waited on laws (cleared once it holds some)
static LAW_WAIT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
const LAW_CALL: Duration = Duration::from_secs(900);
fn law_plan(m: &Member, w: &World, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
    {
        let mut s = sh.lock();
        let laws = STEEL_LAWS.lock().clone();
        let picked: Vec<String> = {
            let mut lf = LAW_FROM.lock();
            lf.retain(|st, (c, t)| c != &m.name || (t.elapsed() < LAW_CALL && s.live.get(st).is_some_and(|l| l.online)));
            let have = lf.values().filter(|(c, _)| c == &m.name).count();
            let has = |n: &str| s.live.get(n).is_some_and(|l| l.online && l.pos.is_some_and(|(_, z, lv)| lv == 0 && z < 6400)
                && (l.inv.iter().any(|(o, _)| *o == LAW) || laws.get(n).is_some_and(|k| *k > 0)));
            let mut free: Vec<String> = s.roster.iter().filter(|x| x.job == crate::army::Job::Duelist && !x.retired && !lf.contains_key(&x.name) && has(&x.name)).map(|x| x.name.clone()).collect();
            free.sort();
            let picked: Vec<String> = free.into_iter().take(LAW_STEELS.saturating_sub(have)).collect();
            for st in &picked { lf.insert(st.clone(), (m.name.clone(), Instant::now())); }
            picked
        };
        for st in picked { s.event(format!("{st}: called to bring its laws to {} (courier)", m.name)); }
    }
    // no laws within LAW_WAIT of first asking: let them go and take the boats (retry after LAW_RETRY)
    {
        let mut lw = LAW_WAIT.lock();
        let t = *lw.entry(m.name.clone()).or_insert_with(Instant::now);
        if t.elapsed() > LAW_WAIT_MAX + LAW_RETRY { lw.insert(m.name.clone(), Instant::now()); }
        else if t.elapsed() > LAW_WAIT_MAX {
            LAW_FROM.lock().retain(|_, (c, _)| c != &m.name);
            note(m, w, "no laws in 5 min: by boat", 0);
            return None;
        }
    }
    let called: Vec<String> = LAW_FROM.lock().iter().filter(|(_, (c, _))| c == &m.name).map(|(st, _)| st.clone()).collect();
    if called.is_empty() { note(m, w, "no Steel holds laws", 0); return None; }
    note(m, w, &format!("waiting for laws from {}", called.join(", ")), 0);
    Some(vec![])
}

/// A Steel's side (rcarmy, every frame): called by a courier → laws out of the bank, walk to the courier, hand them over.
pub fn law_giver_tick(name: &str, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut crate::desk::DeskCtl) {
    if w.bank_seen { STEEL_LAWS.lock().insert(name.to_string(), w.bank.count(LAW) + w.inv.count(LAW)); }
    let Some((courier, _)) = LAW_FROM.lock().get(name).cloned() else { return };
    let trading = crate::army::in_trade(w);
    let near_window = trading || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_secs(3));
    let cpos = sh.lock().live.get(&courier).filter(|l| l.online).and_then(|l| l.pos);
    let Some((cx, cz, cl)) = cpos else { return };
    if !w.has(LAW) && !near_window {
        // nothing left to give (handed over, or none banked after all): back to our own plan
        if !(w.bank_seen && w.bank.count(LAW) > 0) { LAW_FROM.lock().remove(name); return; }
        if exec.label().starts_with("bank") { return; }
        if exec.busy() && !crate::supply::interruptible(exec) { return; }
        let rt = exec.routes.clone();
        match crate::fleet::nearest_bank(&rt, w) {
            Some(Ok(b)) => exec.set(vec![Action::BankOps { booth: b, ops: vec![crate::exec::BankOp::WithdrawN { obj: LAW, n: w.bank.count(LAW) }], timeout: 45 }]),
            Some(Err(trip)) => if !exec.traveling() { exec.set(trip) },
            None => {}
        }
        return;
    }
    let near = w.pos().is_some_and(|(x, z, l)| l == cl && (x - cx).abs().max((z - cz).abs()) <= 5);
    if !near && !near_window {
        // to the courier (a web walk; refreshed when idle)
        if !exec.traveling() && (!exec.busy() || crate::supply::interruptible(exec)) { exec.set(vec![Action::Travel(Goal::near(cl, cx, cz, 3))]); }
        return;
    }
    if !near_window && exec.busy() {
        if !crate::supply::interruptible(exec) { return; }
        exec.set(vec![]);
    }
    crate::desk::partner_tick(name, &courier, &law_desk((cx, cz)), &vec![(LAW, 0)], w, out, sh, ctl);
}
/// a Steel called for its laws runs that errand (law_giver_tick): its own plan waits
pub fn giving_laws(name: &str, _sh: &Arc<Mutex<Shared>>, w: &World) -> bool {
    if !LAW_FROM.lock().contains_key(name) { return false; }
    w.has(LAW) || (w.bank_seen && w.bank.count(LAW) > 0)
}

// ---------------------------------------------------------------- the food couriers (user, 2026-11-25: "start the lobster courier for the Steels"; 2026-11-26: two desks, the guild stock moved)
/// The food desks (user, 2026-11-26: "He should be getting better food than bananas (and not obtaining it himself)", "we also
/// probably need to move the food from the fishing guild"). The Fishing Guild pantry's cooked fish (swordfish, lobster, tuna as
/// note stacks) go by courier, bank to bank, to two desks where the Steels take it by trade:
/// - **edgeville** (`lobster_out`, the Edgeville booth): the farm pens' food (the hill giants, the Wilderness hobgoblins), target
///   20k fish. Its courier is the first guild Fisher drafted for it (roster tag `lobster`, pantry::COOKED_TAKER_SITE).
/// - **falador west** (`food_out`, the Falador west booth): the questing Steels', target 10k; the bank nearest Burthorpe, so
///   Troll Stronghold and Death Plateau walk to it. Its courier (tag `food_central`) also meets a far Steel at the Steel's
///   own nearest bank by PM (chatmarket.rs meet), while the Edgeville desk is open.
/// Each courier banks its note stacks at its desk (notes stay notes until the bank) and keeps BUFFER loose fish of one kind
/// in its pack: the best heal (edible.json) its stock has (`best_kind`), which is what the desk serves and the Steels ask for
/// (`wtb swordfish 8`, the answer `<name> trade me` or `<name> no swordfish`). The Steel's side is questsupply.rs (FOOD).
/// Under 3/4 of its target a courier goes back to the pantry, but only while the other desk is open (never both away);
/// the pantry keeps a reserve for the combat shifts (pantry::reserve). Logs: `FOOD DESK <desk> stock N` every STATUS_EVERY,
/// `FOOD served <steel> …` per trade, `FOOD pickup`, `FOOD answer`. Status: fleet → `food`.
pub mod food {
    use super::*;
    use crate::army::{in_trade, Job};
    use crate::chatmarket::{self, Heard, Msg, OnNo};
    use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
    use crate::exec::BankOp;
    use crate::fleet::Site;
    use crate::quest::survive::edible_heal;
    use crate::world::Region;
    use rs_proto::chat::norm_name;

    pub const SWORDFISH: u16 = 373;
    pub const LOBSTER: u16 = 379;
    pub const TUNA: u16 = 361;
    /// what a desk stocks: the pantry's cooked fish
    pub const KINDS: [u16; 3] = [SWORDFISH, LOBSTER, TUNA];
    pub fn note(o: u16) -> u16 { o + 1 }
    pub fn is_kind(o: u16) -> bool { KINDS.contains(&o) }

    pub struct FoodDesk { pub tag: &'static str, pub desk: &'static str, pub label: &'static str, pub bank: usize, pub target: u32 }
    pub const CENTRAL_TAG: &str = "food_central";
    /// (bank: chatmarket::BANK_NAMES / fleet::BANKS index)
    pub const DESKS: [FoodDesk; 2] = [
        FoodDesk { tag: crate::pantry::COOKED_TAKER_SITE, desk: "lobster_out", label: "edgeville", bank: 3, target: 20_000 },
        FoodDesk { tag: CENTRAL_TAG, desk: "food_out", label: "falador west", bank: 0, target: 10_000 },
    ];
    pub const EDGEVILLE: usize = 0;
    pub const CENTRAL: usize = 1;
    /// under this a courier goes to the pantry even while the other desk is away
    pub const EMPTY: u32 = 60;
    /// one pantry ask (one note stack, one slot)
    pub const PICK_MAX: u32 = 10_000;
    /// loose fish kept in the pack (one kind), topped up at the booth whenever it holds under STEEL_MAX
    pub const BUFFER: u32 = 20;
    /// the most one Steel gets per trade (the largest quest ration: squire 6, demon 3 = 15)
    pub const STEEL_MAX: u32 = 15;
    pub const STATUS_EVERY: Duration = Duration::from_secs(180);
    /// the pantry said no (or nothing): ask again this much later
    const NO_WAIT: Duration = Duration::from_secs(60);
    /// boat fares for the round trip west to the guild and back (2 each way), with a margin
    pub const FARES: u32 = 4 * crate::fleet::BOAT_FARE + 10;
    const TWO_FARES: u32 = 2 * crate::fleet::BOAT_FARE + 10;
    /// west of White Wolf Mountain (the guild side): fleet::WOLF_X (2970) would put the Falador west desk (2947) there too
    const WOLF_PASS_X: i32 = 2860;
    /// a desk counts as open while its courier stood at it this recently
    const OPEN_FRESH: Duration = Duration::from_secs(30);
    /// a desk is known (a Steel waits for it rather than falling back) while its courier's think ran this recently
    const KNOWN: Duration = Duration::from_secs(15 * 60);

    pub fn desk_of(m: &Member) -> Option<usize> {
        if m.job != Job::Carrier { return None; }
        DESKS.iter().position(|d| m.site.as_deref() == Some(d.tag))
    }
    pub fn is_courier(m: &Member) -> bool { desk_of(m).is_some() }
    /// a roster name is a food courier (the pantry's cooked-stock takers)
    pub fn is_courier_name(s: &Shared, name: &str) -> bool { s.roster.iter().any(|m| m.name == name && !m.retired && is_courier(m)) }
    pub fn booth(i: usize) -> (u16, i32, i32) { crate::fleet::BANKS[DESKS[i].bank] }
    pub fn spec(i: usize) -> DeskSpec {
        let b = booth(i);
        DeskSpec { name: DESKS[i].desk, flow: Flow::ToPartner, at: (b.1, b.2), level: 0, radius: 8, timeout: Duration::from_secs(20), requeue: Requeue::Always }
    }
    pub fn specs() -> [DeskSpec; 2] { [spec(0), spec(1)] }
    fn guild() -> Option<&'static Site> { crate::fleet::sites().sites.iter().find(|x| crate::pantry::is_pantry(x)) }
    fn on_ground(w: &World) -> bool { w.region() == Region::Surface && w.pos().is_some_and(|p| p.2 == 0) }
    /// standing at desk `i`'s booth
    pub fn by_desk(i: usize, w: &World) -> bool { let b = booth(i); on_ground(w) && w.dist(b.1, b.2) <= 4 }
    fn at_guild(w: &World, site: &Site) -> bool { let st = crate::pantry::stand(site); on_ground(w) && w.dist(st.0, st.1) <= 3 }
    /// everything but coins, fish notes and the buffer kind's loose fish goes into the bank (bank non-essentials)
    fn junk(w: &World, kind: Option<u16>) -> Vec<u16> {
        let mut v: Vec<u16> = w.inv.slots.iter().flatten().map(|(o, _)| *o)
            .filter(|o| *o != COINS && !KINDS.iter().any(|k| note(*k) == *o) && Some(*o) != kind).collect();
        v.sort(); v.dedup(); v
    }

    #[derive(Default, Clone)]
    struct Book {
        courier: Option<String>,
        /// per kind (KINDS order): loose in the pack, notes in the pack, banked
        loose: [u32; 3], notes: [u32; 3], bank: [u32; 3],
        /// the kind the desk serves now (the pack's buffer)
        kind: Option<u16>,
        /// at the desk and serving (Steels walk to it only then)
        open: bool,
        /// on a PM meet errand
        meeting: bool,
        seen: Option<Instant>,
        /// Steel → (kind, count) it asked for
        wants: HashMap<String, (u16, u32)>,
        /// desk trades booked (the desk's `done` as last seen), Steels and fish served (desk + meets), pickups
        done: u64, served: u64, fish: u64, meets: u64, pickups: u64, picked: u64,
        answers: u64, nos: u64,
        line: Option<(Instant, u32, u64, u64)>,
    }
    impl Book {
        fn stock(&self) -> u32 { (0..3).map(|k| self.loose[k] + self.notes[k] + self.bank[k]).sum() }
        fn by_kind(&self) -> [(u16, u32); 3] { [0, 1, 2].map(|k| (KINDS[k], self.loose[k] + self.notes[k] + self.bank[k])) }
    }
    static BOOKS: LazyLock<Mutex<[Book; 2]>> = LazyLock::new(Default::default);
    /// a courier's pantry ask: (kind, n, frame of the ask, its notes of that kind then)
    static PICK: LazyLock<Mutex<HashMap<String, (u16, u32, u64, u32)>>> = LazyLock::new(Default::default);
    static PICK_RETRY: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);
    /// couriers on a pantry visit: asking kind after kind until the desk's share is met
    static VISIT: LazyLock<Mutex<std::collections::HashSet<String>>> = LazyLock::new(Default::default);

    // ------------------------------------------------ pure decisions (unit tested)
    /// The best food in `stock` (obj, count) that still has `n`: the highest heal by content (edible.json), so swordfish
    /// (14) before lobster (12) before tuna (10). None: no kind has `n`. The desk serves this kind, and the Steel asks for it.
    pub fn best_kind(stock: &[(u16, u32)], n: u32) -> Option<u16> {
        stock.iter().filter(|(o, c)| *c >= n.max(1) && edible_heal(*o).is_some())
            .max_by_key(|(o, _)| (edible_heal(*o), std::cmp::Reverse(*o))).map(|(o, _)| *o)
    }
    /// the kind a desk serves: the best with a full trade's worth, else the best with any
    pub fn desk_kind(stock: &[(u16, u32)]) -> Option<u16> { best_kind(stock, STEEL_MAX).or_else(|| best_kind(stock, 1)) }
    /// The refill decision: back to the pantry under EMPTY, or under 3/4 of the target while the other desk is up (never both
    /// away); never with a note stack still to bank or a Steel in the desk's line.
    pub fn refill(stock: u32, target: u32, notes: u32, serving: bool, other_up: bool) -> bool {
        notes == 0 && !serving && (stock < EMPTY || (stock < target / 4 * 3 && other_up))
    }
    /// The courier's next pantry ask: the target split by kind in proportion to the pantry's surplus (over its reserve), and
    /// the kind furthest under its share, as much as closes that gap (at most PICK_MAX and the surplus). None: the desk is at
    /// its target, or no gap is worth a stack (pantry::CHEF_MIN).
    pub fn pick_ask(desk: &[(u16, u32)], surplus: &[(u16, u32)], target: u32) -> Option<(u16, u32)> {
        let have: u32 = desk.iter().map(|(_, c)| *c).sum();
        let total: u64 = surplus.iter().map(|(_, c)| *c as u64).sum();
        if have >= target || total == 0 { return None; }
        let min = crate::pantry::CHEF_MIN;
        surplus.iter().filter(|(_, s)| *s >= min).filter_map(|(o, s)| {
            let share = (target as u64 * *s as u64 / total) as u32;
            let d = desk.iter().find(|(k, _)| k == o).map_or(0, |(_, c)| *c);
            let gap = share.saturating_sub(d).min(target - have);
            (gap >= min).then_some((*o, gap.min(*s).min(PICK_MAX)))
        }).max_by_key(|(o, n)| (*n, std::cmp::Reverse(*o)))
    }
    /// The desk's answer to a heard ask: None = not ours (a Steel's `wtb <kind> <n>` only), or the pack is being topped up
    /// with that kind (the Steel asks again in 30 s); Some(true) = `trade me`; Some(false) = `no <kind>`.
    pub fn answer(steel: bool, buy: bool, obj: u16, n: u32, kind: Option<u16>, loose: u32, stock: u32) -> Option<bool> {
        if !steel || !buy || !is_kind(obj) || n == 0 { return None; }
        let m = n.min(STEEL_MAX);
        if Some(obj) == kind && loose >= m { return Some(true); }
        if Some(obj) == kind && stock >= m { return None; }
        Some(false)
    }
    /// What a trade with a Steel moves: its ask (at most STEEL_MAX) of the pack's loose `kind`. None until the pack holds it.
    pub fn serve_load(kind: u16, loose: u32, want: u32) -> Option<Load> { let n = want.clamp(1, STEEL_MAX); (loose >= n).then(|| vec![(kind, n)]) }
    /// The courier's booth visit at its desk (None: none needed): the junk and every carried note stack in, and the pack's
    /// loose `kind` topped up to BUFFER while it holds under STEEL_MAX.
    pub fn bank_step(kind: Option<u16>, loose: &[u32; 3], notes: &[u32; 3], bank: &[u32; 3], junk: &[u16]) -> Option<Vec<BankOp>> {
        let mut ops: Vec<BankOp> = junk.iter().map(|o| BankOp::DepositAll(*o)).collect();
        for k in 0..3 { if notes[k] > 0 { ops.push(BankOp::DepositAll(note(KINDS[k]))); } }
        if let Some(k) = kind.and_then(|o| KINDS.iter().position(|x| *x == o)) {
            if loose[k] < STEEL_MAX && bank[k] + notes[k] > 0 { ops.push(BankOp::WithdrawN { obj: KINDS[k], n: (loose[k] + bank[k] + notes[k]).min(BUFFER) }); }
        }
        (!ops.is_empty()).then_some(ops)
    }
    /// Which way a Steel at `steel_bank` (chatmarket::nearest_bank_to) gets food: the desk at that bank while open; else a PM
    /// meet while the central courier takes one; else the nearest open desk (`open`: desk, its bank, distance to it).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum Route { Desk(usize), Meet, None }
    /// (no meet west of White Wolf Mountain: the courier would cross it without fares, its desk closed the while; an
    /// Ardougne or Yanille Steel walks to the nearest open desk)
    pub fn route(steel_bank: usize, open: &[(usize, usize, i32)], meet_ok: bool) -> Route {
        if let Some(d) = open.iter().find(|o| o.1 == steel_bank) { return Route::Desk(d.0); }
        if meet_ok && crate::fleet::BANKS.get(steel_bank).is_some_and(|b| b.1 >= WOLF_PASS_X) { return Route::Meet; }
        open.iter().min_by_key(|o| o.2).map_or(Route::None, |o| Route::Desk(o.0))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn status_line(desk: &str, who: &str, by_kind: &[(u16, u32); 3], prev: Option<u32>, state: &str, served: (u64, u64), pickups: u64, mins: u64) -> String {
        let stock: u32 = by_kind.iter().map(|(_, c)| *c).sum();
        let kinds = by_kind.iter().map(|(o, c)| format!("{c} {}", chatmarket::item_name(*o).unwrap_or("?"))).collect::<Vec<_>>().join(", ");
        format!("FOOD DESK {desk} stock {stock} ({kinds}; {} in {mins} min) · {who} {state} · served {} Steels {} fish, {pickups} pickups in {mins} min",
            prev.map_or("?".into(), |p| format!("{:+}", stock as i64 - p as i64)), served.0, served.1)
    }

    // ------------------------------------------------ what the Steels read (questsupply.rs FOOD)
    /// a desk open to the Steels now: (desk, its courier, the kind it serves, its stock of that kind)
    #[derive(Debug, Clone)]
    pub struct Open { pub i: usize, pub courier: String, pub kind: u16, pub stock: u32 }
    fn fresh(b: &Book, d: Duration) -> bool { b.seen.is_some_and(|t| t.elapsed() < d) }
    fn is_open(b: &Book) -> bool { b.open && fresh(b, OPEN_FRESH) && b.kind.is_some() }
    pub fn open_desks() -> Vec<Open> {
        let b = BOOKS.lock();
        (0..2).filter(|i| is_open(&b[*i])).filter_map(|i| {
            let kind = b[i].kind?;
            let stock = b[i].by_kind().iter().find(|(o, _)| *o == kind).map_or(0, |(_, c)| *c);
            Some(Open { i, courier: b[i].courier.clone()?, kind, stock })
        }).collect()
    }
    /// desk `i`'s courier and the kind it serves (open or not: a trade under way finishes)
    pub fn server(i: usize) -> Option<(String, u16)> { let b = BOOKS.lock(); Some((b[i].courier.clone()?, b[i].kind?)) }
    /// some food courier's think ran lately: a Steel waits for the desks rather than falling back to its bank
    pub fn known() -> bool { BOOKS.lock().iter().any(|b| fresh(b, KNOWN)) }
    /// a known desk's book holds at least STEEL_MAX fish (a shift may start on the desks' word: no food, no shift)
    pub fn stocked() -> bool { BOOKS.lock().iter().any(|b| fresh(b, KNOWN) && b.stock() >= STEEL_MAX) }
    /// the courier `name`'s whole stock of `obj` (pack, notes, bank as the book last saw them: survives a reload's unseen bank)
    pub fn book_stock(name: &str, obj: u16) -> u32 {
        let Some(k) = KINDS.iter().position(|o| *o == obj) else { return 0 };
        BOOKS.lock().iter().find(|b| b.courier.as_deref() == Some(name)).map_or(0, |b| b.loose[k] + b.notes[k] + b.bank[k])
    }
    /// rises whenever a desk serves anyone (a Steel in a desk's line isn't waiting on a silent desk)
    pub fn progress() -> u64 { BOOKS.lock().iter().map(|b| b.served + b.answers).sum() }
    /// The central courier takes a PM meet now: at its desk, open, nobody in line, and the Edgeville desk open (one desk
    /// always up). (courier, the kind it serves, its stock of it)
    pub fn meet_holder() -> Option<(String, u16, u32)> {
        let b = BOOKS.lock();
        if !is_open(&b[EDGEVILLE]) || !is_open(&b[CENTRAL]) || b[CENTRAL].meeting || !b[CENTRAL].wants.is_empty() { return None; }
        let kind = b[CENTRAL].kind?;
        Some((b[CENTRAL].courier.clone()?, kind, b[CENTRAL].by_kind().iter().find(|(o, _)| *o == kind).map_or(0, |(_, c)| *c)))
    }
    /// the PM meet's holders for `obj` (chatmarket::meet_tick, a food want): the central courier while it takes meets
    pub fn meet_holders(obj: u16) -> Vec<(String, u32)> { meet_holder().filter(|(_, k, _)| *k == obj).map(|(c, _, n)| vec![(c, n)]).unwrap_or_default() }
    /// the central courier may answer a PM ask now (meet_tick's `safe`): at its desk, idle, and Edgeville open
    pub fn meet_safe(name: &str, w: &World, sh: &Arc<Mutex<Shared>>, exec_busy: bool) -> bool {
        !exec_busy && !in_trade(w) && by_desk(CENTRAL, w) && !crate::desk::has_work(sh, &spec(CENTRAL))
            && meet_holder().is_some_and(|(c, _, _)| c == name)
    }
    /// a meet trade done (chatmarket hold_session): one FOOD served line, counted with the desk's
    pub fn meet_served(name: &str, wanter: &str, item: &str, n: u32, bank: &str, sh: &Arc<Mutex<Shared>>) {
        { let mut b = BOOKS.lock(); b[CENTRAL].served += 1; b[CENTRAL].fish += n as u64; b[CENTRAL].meets += 1; }
        sh.lock().event(format!("{name}: FOOD served {wanter} {n} {item} by PM meet at {bank}"));
    }
    /// the desks for a bank-food log line: "edgeville open 15210 (lobster), falador west away 0"
    pub fn desks_line() -> String {
        let b = BOOKS.lock();
        (0..2).map(|i| format!("{} {} {}{}", DESKS[i].label, if is_open(&b[i]) { "open" } else if fresh(&b[i], KNOWN) { "away" } else { "no courier" }, b[i].stock(),
            b[i].kind.and_then(chatmarket::item_name).map(|k| format!(" ({k})")).unwrap_or_default())).collect::<Vec<_>>().join(", ")
    }

    // ------------------------------------------------ the couriers
    /// One guild Fisher (Fishing ≥ 68: the guild gate) per desk becomes its courier, once: the online one with the most
    /// coins (the boat fares).
    pub fn draft(s: &mut Shared, moves: &mut usize) {
        for d in DESKS.iter() {
            if *moves >= 4 || s.roster.iter().any(|m| !m.retired && m.job == Job::Carrier && m.site.as_deref() == Some(d.tag)) { continue; }
            let fish = |n: &str| s.fleet.stats.get(n).map_or(1, |x| x.0[1]);
            let coins = |n: &str| s.live.get(n).map_or(0, |l| l.inv.iter().filter(|(o, _)| *o == COINS).map(|(_, c)| *c).sum::<u32>());
            let pick = s.roster.iter()
                .filter(|m| m.job == Job::Fisher && !m.retired && m.site.as_deref().is_some_and(|x| x.starts_with("fish_guild")) && s.live.get(&m.name).is_some_and(|l| l.online)
                    && fish(&m.name) >= 68 && !crate::farm::on_shift(&m.name))
                .max_by_key(|m| (coins(&m.name), std::cmp::Reverse(m.name.clone()))).map(|m| (m.name.clone(), fish(&m.name), coins(&m.name)));
            let Some((n, f, c)) = pick else { return };
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = Job::Carrier; m.site = Some(d.tag.into()); }
            s.event(format!("{n}: guild Fisher → food courier for the {} desk (Fishing {f}, {c} coins): the pantry's cooked fish to the Steels", d.label));
            s.save_roster();
            *moves += 1;
        }
    }

    /// What the courier's think does at a desk (fleet::think): None = its plan runs
    pub enum Mode { Pickup { site: &'static Site, owner: String, kind: u16, n: u32 }, Serve(usize) }
    fn counts(w: &World) -> ([u32; 3], [u32; 3], [u32; 3]) {
        ([0, 1, 2].map(|k| w.inv.count(KINDS[k])), [0, 1, 2].map(|k| w.inv.count(note(KINDS[k]))),
         [0, 1, 2].map(|k| if w.bank_seen { w.bank.count(KINDS[k]) + w.bank.count(note(KINDS[k])) } else { 0 }))
    }
    fn total(a: &[u32; 3], b: &[u32; 3], c: &[u32; 3]) -> u32 { (0..3).map(|k| a[k] + b[k] + c[k]).sum() }
    fn by_kind(a: &[u32; 3], b: &[u32; 3], c: &[u32; 3]) -> [(u16, u32); 3] { [0, 1, 2].map(|k| (KINDS[k], a[k] + b[k] + c[k])) }
    /// the pantry's cooked fish over its reserve, by kind
    fn surplus(site: &Site) -> Vec<(u16, u32)> {
        let st = crate::pantry::cooked_stock(site);
        KINDS.iter().map(|o| (*o, st.get(o).copied().unwrap_or(0).saturating_sub(crate::pantry::reserve(*o)))).collect()
    }
    /// when this process's food desks started (a desk never seen since counts as away until KNOWN has passed)
    static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
    /// The other desk is up (pure): open, or no courier for it at all (nobody to stagger with): last seen KNOWN ago, or never
    /// seen in a process up longer than KNOWN. Never seen in a young process is away: at a deploy the central courier is
    /// drafted after Edgeville's first think, and both left at once.
    pub fn up(open: bool, seen: Option<Duration>, uptime: Duration) -> bool {
        open || match seen { Some(t) => t >= KNOWN, None => uptime >= KNOWN }
    }
    fn other_up(i: usize) -> bool { let b = BOOKS.lock(); let o = &b[1 - i]; up(is_open(o), o.seen.map(|t| t.elapsed()), STARTED.elapsed()) }
    fn refill_now(i: usize, name: &str, w: &World, sh: &Arc<Mutex<Shared>>) -> bool {
        let (l, n, b) = counts(w);
        let ntot: u32 = n.iter().sum();
        let serving = crate::desk::has_work(sh, &spec(i));
        let visiting = VISIT.lock().contains(name);
        let Some(g) = guild() else { return false };
        // (an unseen bank reads as empty: Jo's 4,704 banked lobsters would look like 20 in the pack)
        if !w.bank_seen { return false; }
        let ask = pick_ask(&by_kind(&l, &n, &b), &surplus(g), DESKS[i].target);
        ask.is_some() && (visiting && at_guild(w, g) || refill(total(&l, &n, &b), DESKS[i].target, ntot, serving, other_up(i)))
    }

    /// Every think of a food courier: publish its stock, book a pickup, the status line, and say which desk it works now.
    pub fn think(name: &str, i: usize, w: &World, sh: &Arc<Mutex<Shared>>, window_recent: bool) -> Option<Mode> {
        LazyLock::force(&STARTED);
        let (loose, notes, bank) = counts(w);
        let mut events: Vec<String> = vec![];
        let site = guild();
        let meeting = chatmarket::meeting(name);
        // a pickup done: the stack is in the pack and the window closed; the visit asks for the next kind (or ends)
        let pick = PICK.lock().get(name).copied();
        if let (Some((k, _, _, n0)), Some(g)) = (pick, site) {
            let kx = KINDS.iter().position(|o| *o == k).unwrap_or(0);
            if notes[kx] > n0 && !window_recent {
                crate::pantry::done(name, g, sh);
                crate::desk::leave(sh, &crate::pantry::out_desk(g), name);
                PICK.lock().remove(name);
                { let mut b = BOOKS.lock(); b[i].pickups += 1; b[i].picked += (notes[kx] - n0) as u64; }
                events.push(format!("{name}: FOOD pickup: {} {} notes from the pantry for the {} desk (stock {})", notes[kx] - n0,
                    chatmarket::item_name(k).unwrap_or("?"), DESKS[i].label, total(&loose, &notes, &bank)));
            }
        }
        let retry = PICK_RETRY.lock().get(name).is_some_and(|t| Instant::now() < *t);
        let mode = match site {
            _ if meeting => None,
            Some(g) if at_guild(w, g) => {
                let asking = PICK.lock().get(name).copied();
                let next = asking.map(|(k, n, _, _)| (k, n)).or_else(|| {
                    if retry || w.free_slots() == 0 || !junk(w, None).is_empty() || !w.bank_seen || !refill_now(i, name, w, sh) { return None; }
                    pick_ask(&by_kind(&loose, &notes, &bank), &surplus(g), DESKS[i].target)
                });
                if next.is_none() && asking.is_none() && VISIT.lock().remove(name) {
                    events.push(format!("{name}: FOOD pickup visit done: stock {} for the {} desk", total(&loose, &notes, &bank), DESKS[i].label));
                }
                next.and_then(|(kind, n)| {
                    VISIT.lock().insert(name.to_string());
                    let f = w.frames;
                    PICK.lock().entry(name.to_string()).or_insert((kind, n, f, notes[KINDS.iter().position(|o| *o == kind).unwrap_or(0)]));
                    crate::pantry::owner(&sh.lock(), g).map(|owner| Mode::Pickup { site: g, owner, kind, n })
                })
            }
            _ => {
                let ntot: u32 = notes.iter().sum();
                (by_desk(i, w) && ntot == 0 && (window_recent || crate::desk::has_work(sh, &spec(i)) || !refill_now(i, name, w, sh))).then_some(Mode::Serve(i))
            }
        };
        {
            let mut b = BOOKS.lock();
            let bk = &mut b[i];
            bk.courier = Some(name.to_string());
            if !window_recent { bk.loose = loose; bk.notes = notes; if w.bank_seen { bk.bank = bank; } }
            bk.kind = desk_kind(&bk.by_kind());
            bk.meeting = meeting;
            bk.open = matches!(mode, Some(Mode::Serve(_)));
            bk.seen = Some(Instant::now());
            if bk.line.is_none_or(|l| l.0.elapsed() >= STATUS_EVERY) {
                let prev = bk.line;
                let mins = prev.map_or(0, |p| p.0.elapsed().as_secs() / 60);
                let served = (bk.served - prev.map_or(0, |p| p.2), bk.fish - prev.map_or(0, |p| p.3));
                let state = if bk.open { "at the desk" } else if meeting { "on a PM meet" } else if site.is_some_and(|g| at_guild(w, g)) { "at the pantry" } else { "on the way" };
                events.push(format!("{name}: {}", status_line(DESKS[i].label, name, &bk.by_kind(), prev.map(|p| p.1), state, served, bk.pickups, mins)));
                bk.line = Some((Instant::now(), bk.stock(), bk.served, bk.fish));
            }
        }
        if !events.is_empty() { let mut s = sh.lock(); for e in events { s.event(e); } }
        mode
    }

    /// The courier's desk work this frame (fleet::think, at_desk): ask the pantry for a stack, or serve the Steels.
    pub fn tick(name: &str, mode: &Mode, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
        let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        match mode {
            Mode::Pickup { site, owner, kind, n } => {
                let spec = crate::pantry::out_desk(site);
                let (f0, n0) = PICK.lock().get(name).map_or((w.frames, u32::MAX), |p| (p.2, p.3));
                // the stack is in: out of pantry_out's line at once (Requeue::Always served Ada Chandl's 5956 three times
                // before think saw the window close: 17,868 notes)
                if !in_trade(w) && w.inv.count(note(*kind)) > n0 { crate::desk::leave(sh, &spec, name); return; }
                if window || crate::desk::in_line(sh, &spec, name) { crate::desk::partner_tick(name, owner, &spec, &vec![], w, out, sh, ctl); return; }
                if chatmarket::asker_tick(name, owner, spec.name, spec.at, true, *kind, *n, OnNo::Wait(NO_WAIT), w, out, sh) {
                    // only on the owner's `trade me`: chat's fallback (the asker queues itself after ASK_WAIT) would put us in
                    // pantry_out's line, whose default load is the Cooks' raw notes
                    let me = norm_name(name);
                    let answered = w.heard_from(owner, f0).any(|h| matches!(chatmarket::parse(&h.1), Some(Msg::Trade { who }) if norm_name(&who) == me));
                    if answered { crate::desk::partner_tick(name, owner, &spec, &vec![], w, out, sh, ctl); }
                    else {
                        chatmarket::clear(name);
                        crate::desk::leave(sh, &spec, name);
                        PICK.lock().remove(name);
                        PICK_RETRY.lock().insert(name.to_string(), Instant::now() + NO_WAIT);
                        let item = chatmarket::item_name(*kind).unwrap_or("?");
                        sh.lock().event(format!("{name}: FOOD pickup: {owner} didn't answer `wtb {item} {n}` in {} s; asking again in {} s", chatmarket::ASK_WAIT.as_secs(), NO_WAIT.as_secs()));
                    }
                }
            }
            Mode::Serve(i) => serve(name, *i, window, w, out, exec, sh, ctl),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn serve(name: &str, i: usize, window: bool, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
        let spec = spec(i);
        let (loose, notes, bank) = counts(w);
        let kind = { BOOKS.lock()[i].kind };
        let stock_of = |o: u16| KINDS.iter().position(|k| *k == o).map_or(0, |k| loose[k] + notes[k] + bank[k]);
        let loose_of = |o: u16| KINDS.iter().position(|k| *k == o).map_or(0, |k| loose[k]);
        let label = DESKS[i].label;
        // the asks heard (Shared held; BOOKS after it, never the other way)
        chatmarket::owner_listen(name, 0, &[spec.name], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
            let steel = s.roster.iter().any(|m| m.name == h.who && m.job == Job::Duelist && !m.retired);
            let yes = answer(steel, h.buy, h.obj, h.n, kind, loose_of(h.obj), stock_of(h.obj))?;
            let ask = chatmarket::render_ask(h.buy, h.item, h.n);
            let mut b = BOOKS.lock();
            if yes {
                crate::desk::enqueue(s, &spec, h.who);
                b[i].wants.insert(h.who.to_string(), (h.obj, h.n));
                b[i].answers += 1;
                Some((chatmarket::render_trade(h.who), format!("{name}: FOOD answer {} {ask}: trade me ({label} desk, {} {} in the pack)", h.who, loose_of(h.obj), h.item)))
            } else {
                b[i].nos += 1;
                Some((chatmarket::render_no(h.who, h.item), format!("{name}: FOOD answer {} {ask}: no {} ({label} desk serves {})", h.who, h.item, kind.and_then(chatmarket::item_name).unwrap_or("nothing"))))
            }
        });
        // a trade booked by the desk: one line per Steel served
        // (every trade booked since the last look: two can land between thinks, and the last alone undercounted)
        let (done, rates) = { let s = sh.lock(); s.desks.get(spec.name).map(|d| (d.done, d.rates.iter().cloned().collect::<Vec<_>>())).unwrap_or_default() };
        let served: Vec<String> = {
            let mut b = BOOKS.lock();
            let bk = &mut b[i];
            let fresh = (done.saturating_sub(bk.done) as usize).min(rates.len());
            bk.done = bk.done.max(done);
            rates[rates.len() - fresh..].iter().map(|(p, items, ticks)| {
                bk.served += 1; bk.fish += *items as u64;
                let k = bk.wants.remove(p).map(|w| w.0).or(kind).and_then(chatmarket::item_name).unwrap_or("fish");
                format!("{name}: FOOD served {p} {items} {k} at the {label} desk in {ticks} ticks (stock {})", bk.stock())
            }).collect()
        };
        if !served.is_empty() { let mut s = sh.lock(); for e in served { s.event(e); } }
        // (a Steel that walked off unserved leaves the book too: a stale want would hold the central courier off its meets)
        let line: Vec<String> = { let s = sh.lock(); s.desks.get(spec.name).map(|d| d.current.iter().chain(d.queue.iter()).cloned().collect()).unwrap_or_default() };
        BOOKS.lock()[i].wants.retain(|k, _| line.contains(k));
        let wants = BOOKS.lock()[i].wants.clone();
        let load_for = move |_: &Shared, _: &DeskSpec, p: &str| -> Option<Load> {
            let (k, n) = wants.get(p).copied().or(kind.map(|k| (k, 8)))?;
            serve_load(k, loose_of(k), n)
        };
        let current = crate::desk::current(sh, &spec).is_some();
        if window || current {
            if !exec.busy() { crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &load_for); }
            return;
        }
        if exec.busy() { return; }
        if !w.bank_seen { exec.set(vec![Action::BankOps { booth: booth(i), ops: vec![], timeout: 30 }]); return; }
        if let Some(ops) = bank_step(kind, &loose, &notes, &bank, &junk(w, kind)) {
            sh.lock().event(format!("{name}: FOOD bank at the {label} desk: topping the pack up to {BUFFER} {}", kind.and_then(chatmarket::item_name).unwrap_or("?")));
            exec.set(vec![Action::BankOps { booth: booth(i), ops, timeout: 45 }]);
            return;
        }
        crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &load_for);
    }

    /// The courier's plan (courier::plan, before everything but the escape): refill at the guild, else stand at its desk.
    pub fn plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
        let i = desk_of(m)?;
        if chatmarket::meeting(&m.name) { return Some(vec![]); }
        let (loose, notes, bank) = counts(w);
        let kind = desk_kind(&by_kind(&loose, &notes, &bank));
        let Some((x, _, _)) = w.pos() else { return Some(vec![]) };
        let west = x < WOLF_PASS_X;
        let coins = w.inv.count(COINS);
        let state = |s: &str| sh.lock().live.entry(m.name.clone()).or_default().state = s.into();
        let Some(g) = guild() else { return Some(vec![]) };
        // the stock is the bank's: look first (at the guild booth when drafted there)
        // (west of the mountain with an unseen bank: the guild booth, not the fare first: Ada Chandl, drafted 0 coins, went
        // to pickpocket at Yanille with the pantry beside her)
        if !w.bank_seen && west {
            if !at_guild(w, g) { let st = crate::pantry::stand(g); return Some(vec![Action::Travel(Goal::near(0, st.0, st.1, 2))]); }
            return Some(vec![Action::BankOps { booth: crate::pantry::booth(g), ops: vec![], timeout: 30 }]);
        }
        if refill_now(i, &m.name, w, sh) {
            // the boat fares for the round trip west and back, from the Treasurer (the guild Cooks' way); pickpocket only if it can't
            if !west && coins < FARES {
                if let Some(v) = crate::fleet::want_coins(m, w, rt, sh, FARES) { state("food courier: fares from the Treasurer"); return Some(v); }
                if coins < TWO_FARES { state("food courier: earning the boat fare"); return Some(crate::fleet::earn_fare(w, rt).unwrap_or_default()); }
            }
            if !at_guild(w, g) { let st = crate::pantry::stand(g); return Some(vec![Action::Travel(Goal::near(0, st.0, st.1, 2))]); }
            // (the fish notes ride along: a visit asks kind after kind)
            let junk = junk(w, None);
            if !junk.is_empty() || !w.bank_seen {
                return Some(vec![Action::BankOps { booth: crate::pantry::booth(g), ops: junk.into_iter().map(BankOp::DepositAll).collect(), timeout: 45 }]);
            }
            // think's pickup mode asks the pantry
            return Some(vec![]);
        }
        if west && coins < TWO_FARES { state("food courier: earning the boat fare"); return Some(crate::fleet::earn_fare(w, rt).unwrap_or_default()); }
        if !by_desk(i, w) { let b = booth(i); return Some(vec![Action::Travel(Goal::near(0, b.1, b.2, 3))]); }
        if let Some(ops) = bank_step(kind, &loose, &notes, &bank, &junk(w, kind)) {
            let nt: u32 = notes.iter().sum();
            if nt > 0 { sh.lock().event(format!("{}: FOOD bank: {nt} notes in at the {} desk (stock {})", m.name, DESKS[i].label, total(&loose, &notes, &bank))); }
            return Some(vec![Action::BankOps { booth: booth(i), ops, timeout: 60 }]);
        }
        if !w.bank_seen { return Some(vec![Action::BankOps { booth: booth(i), ops: vec![], timeout: 30 }]); }
        Some(vec![])
    }

    /// fleet status → "food"
    pub fn status() -> serde_json::Value {
        let b = BOOKS.lock();
        serde_json::Value::Array((0..2).map(|i| { let k = &b[i]; serde_json::json!({ "desk": DESKS[i].label, "courier": k.courier, "open": is_open(k), "meeting": k.meeting,
            "stock": k.stock(), "by_kind": k.by_kind().iter().map(|(o, c)| (chatmarket::item_name(*o).unwrap_or("?").to_string(), *c)).collect::<HashMap<_, _>>(),
            "serves": k.kind.and_then(chatmarket::item_name), "target": DESKS[i].target, "served": k.served, "fish": k.fish, "meets": k.meets,
            "answers": k.answers, "nos": k.nos, "pickups": k.pickups, "picked": k.picked, "in_line": k.wants.len() }) }).collect())
    }

    pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
        crate::held!(v, BOOKS);
        crate::held!(v, PICK);
        crate::held!(v, PICK_RETRY);
        crate::held!(v, VISIT);
    }
    #[cfg(test)]
    pub(crate) fn test_open(i: usize, courier: &str, stock: [u32; 3]) {
        let mut b = BOOKS.lock();
        b[i].courier = Some(courier.into()); b[i].bank = stock; b[i].loose = [0; 3]; b[i].notes = [0; 3];
        b[i].kind = desk_kind(&b[i].by_kind()); b[i].open = true; b[i].seen = Some(Instant::now()); b[i].wants.clear(); b[i].meeting = false;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// best heal first, by content's heal table: swordfish (14) > lobster (12) > tuna (10), among the kinds with `n`
        #[test]
        fn best_heal_choice() {
            assert_eq!(edible_heal(SWORDFISH), Some(14));
            assert_eq!(edible_heal(LOBSTER), Some(12));
            assert_eq!(edible_heal(TUNA), Some(10));
            assert_eq!(best_kind(&[(LOBSTER, 500), (SWORDFISH, 100), (TUNA, 900)], 8), Some(SWORDFISH));
            assert_eq!(best_kind(&[(LOBSTER, 500), (SWORDFISH, 3), (TUNA, 900)], 8), Some(LOBSTER), "swordfish is short of the ask");
            assert_eq!(best_kind(&[(LOBSTER, 0), (SWORDFISH, 0), (TUNA, 9)], 8), Some(TUNA));
            assert_eq!(best_kind(&[(LOBSTER, 2), (SWORDFISH, 0), (TUNA, 0)], 8), None);
            assert_eq!(best_kind(&[(1963, 900), (TUNA, 9)], 8), Some(TUNA), "a banana is not food (no eat trigger)");
            // the desk serves a full trade's worth of the best, else the best it has any of
            assert_eq!(desk_kind(&[(SWORDFISH, 14), (LOBSTER, 4000), (TUNA, 0)]), Some(LOBSTER));
            assert_eq!(desk_kind(&[(SWORDFISH, 14), (LOBSTER, 0), (TUNA, 0)]), Some(SWORDFISH));
            assert_eq!(desk_kind(&[(SWORDFISH, 0), (LOBSTER, 0), (TUNA, 0)]), None);
        }

        /// it refills under 3/4 of the target only while the other desk is up (never both away), under EMPTY regardless
        #[test]
        fn refill_staggers() {
            // a desk never seen counts as away in a young process (both left at once at a deploy), up after KNOWN
            assert!(!up(false, None, Duration::from_secs(5)));
            assert!(up(false, None, KNOWN));
            assert!(up(true, None, Duration::ZERO));
            assert!(!up(false, Some(Duration::from_secs(40)), Duration::from_secs(3600)), "away on a pickup");
            assert!(up(false, Some(KNOWN), Duration::from_secs(3600)), "its courier gone: nobody to stagger with");
            assert!(refill(4724, 20_000, 0, false, true), "Edgeville today: to the pantry while Falador is open");
            assert!(!refill(4724, 20_000, 0, false, false), "the other desk away: keep serving");
            assert!(refill(0, 10_000, 0, false, false), "empty: go regardless");
            assert!(!refill(16_000, 20_000, 0, false, true), "over 3/4: keep serving");
            assert!(!refill(0, 10_000, 500, false, true), "holding notes: bank them first");
            assert!(!refill(0, 10_000, 0, true, true), "a Steel in line: serve it first");
        }

        /// pantry asks: the target split by the pantry's surplus, the furthest-under kind first, capped by PICK_MAX and the surplus
        #[test]
        fn pickup_asks() {
            let pantry = [(SWORDFISH, 13_516 - 1000), (LOBSTER, 45_844 - 5000), (TUNA, 16_283 - 1000)];
            let (k, n) = pick_ask(&[(SWORDFISH, 0), (LOBSTER, 4724), (TUNA, 0)], &pantry, 20_000).unwrap();
            assert_eq!(k, LOBSTER);
            assert!(n >= 5000 && n <= PICK_MAX, "{n}");
            // after the lobsters: the tuna share next, then swordfish
            let (k2, _) = pick_ask(&[(SWORDFISH, 0), (LOBSTER, 4724 + n), (TUNA, 0)], &pantry, 20_000).unwrap();
            assert_eq!(k2, TUNA);
            assert_eq!(pick_ask(&[(SWORDFISH, 3000), (LOBSTER, 12_000), (TUNA, 5000)], &pantry, 20_000), None, "at target");
            assert_eq!(pick_ask(&[(LOBSTER, 0)], &[(LOBSTER, 50)], 10_000), None, "under a stack's surplus");
        }

        /// the request path: `wtb swordfish 8` from a Steel is answered `trade me` and served 8 loose swordfish
        #[test]
        fn request_path() {
            use rs_proto::chat::{pack, unpack};
            let heard = unpack(&pack(&chatmarket::render_ask(true, chatmarket::item_name(SWORDFISH).unwrap(), 8)));
            let Some(Msg::Ask { buy, item, n }) = chatmarket::parse(&heard) else { panic!("{heard}") };
            let obj = chatmarket::item_id(&item).unwrap();
            assert_eq!((buy, obj, n), (true, SWORDFISH, 8));
            assert_eq!(answer(true, buy, obj, n, Some(SWORDFISH), 20, 4000), Some(true));
            assert_eq!(answer(true, buy, obj, n, Some(SWORDFISH), 3, 4000), None, "topping the pack up: no answer yet");
            assert_eq!(answer(true, buy, obj, n, Some(LOBSTER), 20, 0), Some(false), "not the kind it serves");
            assert_eq!(answer(true, buy, obj, n, Some(SWORDFISH), 3, 3), Some(false), "under the ask");
            assert_eq!(answer(false, buy, obj, n, Some(SWORDFISH), 20, 4000), None, "only Steels");
            assert_eq!(answer(true, false, obj, n, Some(SWORDFISH), 20, 4000), None, "a wts is not ours");
            assert_eq!(answer(true, true, 377, n, Some(SWORDFISH), 20, 4000), None, "raw lobster is the pantry's");
            assert_eq!(serve_load(SWORDFISH, 20, n), Some(vec![(SWORDFISH, 8)]));
            assert_eq!(serve_load(SWORDFISH, 20, 50), Some(vec![(SWORDFISH, STEEL_MAX)]), "a big ask is capped");
            assert_eq!(serve_load(SWORDFISH, 5, n), None, "the pack first");
            assert_eq!(chatmarket::parse(&unpack(&pack(&chatmarket::render_no("Ivo Steel", "swordfish")))), Some(Msg::No { who: "ivo steel".into(), item: "swordfish".into() }));
            // the booth: junk and notes in, the buffer kind topped up to BUFFER
            let ops = bank_step(Some(SWORDFISH), &[3, 0, 0], &[0, 5000, 0], &[100, 0, 0], &[301]).unwrap();
            assert!(matches!(ops[0], BankOp::DepositAll(301)) && matches!(ops[1], BankOp::DepositAll(380)) && matches!(ops[2], BankOp::WithdrawN { obj: SWORDFISH, n: BUFFER }), "{ops:?}");
            assert!(bank_step(Some(LOBSTER), &[0, STEEL_MAX, 0], &[0; 3], &[0, 400, 0], &[]).is_none());
            assert!(bank_step(None, &[0; 3], &[0; 3], &[0; 3], &[]).is_none(), "nothing to draw");
        }

        /// a Steel by a desk's bank goes to that desk; far away, the central courier meets it; else the nearest open desk
        #[test]
        fn routes() {
            let open = [(EDGEVILLE, 3, 40), (CENTRAL, 0, 120)];
            assert_eq!(route(3, &open, true), Route::Desk(EDGEVILLE));
            assert_eq!(route(0, &open, true), Route::Desk(CENTRAL));
            assert_eq!(route(2, &open, true), Route::Meet, "Draynor: the courier comes");
            assert_eq!(route(2, &open, false), Route::Desk(EDGEVILLE), "no meet: the nearest open desk");
            assert_eq!(route(2, &[], false), Route::None);
            let ardougne = chatmarket::bank_index("ardougne").unwrap();
            assert_eq!(route(ardougne, &open, true), Route::Desk(EDGEVILLE), "Ardougne: no meet across White Wolf Mountain");
            // Burthorpe (Denulth, Troll Stronghold and Death Plateau) is nearest the central desk's bank
            let d = crate::quest::death::AT_DENULTH;
            assert_eq!(chatmarket::BANK_NAMES[chatmarket::nearest_bank_to(d.1, d.2)], DESKS[CENTRAL].label);
            assert_eq!(chatmarket::BANK_NAMES[DESKS[EDGEVILLE].bank], DESKS[EDGEVILLE].label);
        }

        #[test]
        fn status_line_reads() {
            let l = status_line("edgeville", "Jo Fisher", &[(SWORDFISH, 0), (LOBSTER, 4724), (TUNA, 0)], Some(4700), "at the desk", (3, 21), 1, 3);
            assert!(l.starts_with("FOOD DESK edgeville stock 4724 (0 swordfish, 4724 lobster, 0 tuna; +24 in 3 min) · Jo Fisher at the desk · served 3 Steels 21 fish"), "{l}");
        }
    }
}

/// A Carrier with a fixed duty outside the generic couriers' target (the food couriers, the loot runners): no law farm,
/// no deliveries, no weapon orders
pub fn special(m: &Member) -> bool { food::is_courier(m) || loot::is_runner(m) || crate::questsupply::is_producer(m) }

// ---------------------------------------------------------------- the loot runners (user, 2026-11-25: "We should have some runners to bank the loot")
/// One runner per Edgeville-side farm pen (the hill giants in the Edgeville dungeon, the Wilderness hobgoblin mine) takes
/// the Steels' loot near the pen and banks it at Edgeville, so a Steel never leaves its pen to bank (only for food).
/// One system: the chat market (chatmarket.rs) in front of a desk.rs desk, bank to bank, like the lobster courier.
/// - **The runner:** a guild Fisher (the biggest surplus; hp 15-16, the most of any fleet job) becomes a `Job::Carrier` tagged
///   with its pen's site tag (the roster keeps it). It carries nothing but the load: everything else is banked first.
/// - **The meet:** the runner stands at its pen's MEET spot with an empty pack and owns a ToOwner desk there. The spots were
///   rendered for the draftees' levels (webwalk route --hp 16 --combat 3): giants 3097,9872 by the trapdoor (risk 6 from
///   Edgeville; a Steel's walk 94 ticks vs 113 to the bank, and no bank visit. 3110,9907, just through the north door at risk
///   161, nearly killed Bo Chandl (16 hp, down to 7) on his first walk there, 2026-11-25); hobgoblins 3088,3722 (south
///   of the mine, risk 15; 18 ticks from the camp vs 133 to the bank). Deaths there are acceptable: it holds only a load.
/// - **The Steel:** with WTS_AT free slots or fewer and a load of LOAD_MIN slots (farm::runner_load: everything it doesn't
///   keep; coins stay, they fund its rune gear; a lone law/nature talisman it banks itself at once), it walks to the spot,
///   says `wts loot <slots>`, the runner answers `<name> trade me` (or `<name> no loot` without the room), and the Steel offers
///   the load (its published `offer`) in one trade, then walks back to its camp.
/// - **Bank to bank:** a runner holding anything walks to the Edgeville booth, deposits it all, and goes back.
/// - **Logs:** `LOOT RUNNER answer`, `LOOT RUNNER took`, `LOOT RUNNER banked` per load, the Steel's `LOOT due` / `LOOT gave`,
///   desk.rs's RATE line, and `LOOT RUNNER <pen> …` (loads per hour, items banked) every STATUS_EVERY.
pub mod loot {
    use super::*;
    use crate::army::{in_trade, Job};
    use crate::chatmarket::{self, Heard};
    use crate::desk::{DeskCtl, DeskSpec, Flow, Load, Requeue};
    use crate::exec::BankOp;
    use crate::world::Region;

    /// (roster site tag, pen name, desk name, meet spot for a runner of base hp ≥ STRONG_HP, else)
    pub const PENS: [(&str, &str, &str, (i32, i32), (i32, i32)); 2] = [
        ("loot_giants", "giants", "loot_giants", (3097, 9872), (3097, 9872)),
        ("loot_hobgoblins", "hobgoblins", "loot_hobgoblins", (3088, 3722), (3088, 3722)),
    ];
    /// a 16-hp bot renders to the giants' near spot; a weaker one has no path past the dungeon's north door
    pub const STRONG_HP: u8 = 16;
    /// the Edgeville bank booth (fleet::BANKS "edgeville")
    pub const BOOTH: (u16, i32, i32) = crate::fleet::BANKS[3];
    pub const STATUS_EVERY: Duration = Duration::from_secs(180);
    /// the desk counts as open to the Steels while the runner stood at it, empty, this recently
    const OPEN_FRESH: Duration = Duration::from_secs(30);
    /// a runner this close to its spot is at it
    const AT: i32 = 3;
    const TWO_FARES: u32 = 2 * crate::fleet::BOAT_FARE + 10;

    fn entry(tag: &str) -> Option<&'static (&'static str, &'static str, &'static str, (i32, i32), (i32, i32))> { PENS.iter().find(|p| p.0 == tag) }
    fn entry_of_pen(pen: &str) -> Option<&'static (&'static str, &'static str, &'static str, (i32, i32), (i32, i32))> { PENS.iter().find(|p| p.1 == pen) }
    pub fn is_runner(m: &Member) -> bool { m.job == Job::Carrier && m.site.as_deref().is_some_and(|s| entry(s).is_some()) }
    /// the meet spot for a runner of this base hp
    pub fn spot_for(pen: &str, hp: u8) -> Option<(i32, i32)> { entry_of_pen(pen).map(|e| if hp >= STRONG_HP { e.3 } else { e.4 }) }

    #[derive(Default, Clone)]
    struct Book {
        runner: Option<String>,
        spot: Option<(i32, i32)>,
        open: bool,
        seen: Option<Instant>,
        /// Steel → the slots it asked to hand in, and when the runner answered `trade me` (the reservation: it counts until
        /// the trade books or ASK_WAIT passes, when the Steel asks again)
        wants: HashMap<String, (u32, Instant)>,
        /// desk trades booked (the desk's `done` as last seen), and when each was
        done: u64, takes: Vec<Instant>, took_items: u64,
        /// what the runner held when its deposit began (plan), and the Steels' loads taken since the last deposit: the pack
        /// empty at the booth after that is a banked load (the first deposit of a drafted Fisher's leftovers is not one)
        carry: Vec<(u16, u32)>, pending: u32,
        banked: HashMap<u16, u64>, loads: u64, answers: u64, nos: u64,
        line: Option<Instant>,
        started: Option<Instant>,
    }
    /// pen → its runner's book
    static BOOK: LazyLock<Mutex<HashMap<&'static str, Book>>> = LazyLock::new(Default::default);
    /// Steel → the load it offers (farm::runner_load, published as it asks: the runner's load_for reads it, so both sides
    /// agree on the kinds; the desk books a trade only when every kind rose)
    static OFFERS: LazyLock<Mutex<HashMap<String, Load>>> = LazyLock::new(Default::default);

    // ------------------------------------------------ pure decisions (unit tested)
    /// The runner's answer to a heard ask: None = not ours (only `wts loot <n>` from a Steel of our pen), Some(true) = `trade
    /// me` (room for it), Some(false) = `no loot`.
    pub fn answer(steel_of_pen: bool, buy: bool, obj: u16, n: u32, free: usize) -> Option<bool> {
        if !steel_of_pen || buy || obj != chatmarket::LOOT || n == 0 { return None; }
        Some(free as u32 >= n)
    }
    /// Slots promised to answered Steels other than `who` whose answer is younger than ASK_WAIT (a re-asking Steel's old
    /// promise is its own, not extra).
    pub fn promised(wants: &HashMap<String, (u32, Instant)>, who: &str, now: Instant) -> u32 {
        wants.iter().filter(|(p, (_, at))| p.as_str() != who && now.saturating_duration_since(*at) < chatmarket::ASK_WAIT).map(|(_, (n, _))| *n).sum()
    }
    /// what the runner banks: everything it holds (it carries nothing but the load), except the boat fares while west
    pub fn bank_kinds(inv: &[(u16, u32)], west: bool) -> Vec<u16> {
        let mut v: Vec<u16> = inv.iter().map(|(o, _)| *o).filter(|o| !(west && *o == COINS)).collect();
        v.sort(); v.dedup(); v
    }
    /// The LOOT RUNNER status line.
    pub fn status_line(pen: &str, who: &str, open: bool, loads_hour: usize, loads: u64, items: u64, banked: &HashMap<u16, u64>, mins: u64) -> String {
        let mut b: Vec<(u16, u64)> = banked.iter().map(|(o, n)| (*o, *n)).collect();
        b.sort_by_key(|(o, n)| (std::cmp::Reverse(*n), *o));
        let top: Vec<String> = b.iter().take(8).map(|(o, n)| format!("{o}x{n}")).collect();
        format!("LOOT RUNNER {pen} · {who} {} · {loads_hour} loads in the last hour · {loads} banked, {items} items taken in {mins} min · banked [{}]",
            if open { "at the meet" } else { "away" }, top.join(" "))
    }

    #[cfg(test)]
    mod oath_tests {
        use super::*;
        fn h(n: &str, on: bool, f: Option<&str>, hp: u8) -> (String, bool, Option<String>, u8) { (n.into(), on, f.map(String::from), hp) }
        /// the giants' runner is an online Oath Hide Runner, and one Hide Runner always stays at the cows (audit F4)
        #[test]
        fn oath_runner_pick_and_swap() {
            assert_eq!(pen_house("giants"), Some(OATH));
            assert_eq!(pen_house("hobgoblins"), None);
            assert_eq!(oath_pick(&[h("Coral", true, Some(OATH), 12)], OATH), None, "the last Hide Runner keeps the cow desk");
            assert_eq!(oath_pick(&[h("Coral", true, Some(OATH), 32), h("Tuff", true, Some(OATH), 40)], OATH).as_deref(), Some("Tuff"), "most hp");
            assert_eq!(oath_pick(&[h("Coral", true, Some(OATH), 7), h("Tuff", true, Some(OATH), 14)], OATH), None, "too weak for the dungeon pens (MIN_TOLL_RUNNER_HP)");
            assert_eq!(oath_pick(&[h("Coral", false, Some(OATH), 12), h("Tuff", true, Some("ninth-altar"), 14)], OATH), None, "offline, or another house");
            assert_eq!(oath_pick(&[h("Coral", true, None, 12), h("Tuff", true, None, 14)], OATH), None, "no labels: no change");
            assert!(swap_ok(Some("falador-charter"), OATH, true, false, false));
            assert!(!swap_ok(Some(OATH), OATH, true, false, false), "already the house's");
            assert!(!swap_ok(None, OATH, true, false, false), "unknown label: keep it");
            assert!(!swap_ok(Some("falador-charter"), OATH, false, false, false), "holding a load");
            assert!(!swap_ok(Some("falador-charter"), OATH, true, true, false), "a Steel in line");
            assert!(!swap_ok(Some("falador-charter"), OATH, true, false, true), "on an errand");
        }
        /// only an army runner (drafted from hide running) goes back to it when weak; a guild Fisher (fleet account) stays
        #[test]
        fn weak_toll_runner_is_an_army_account() {
            assert!(weak_toll_runner(false, Some(7), Some(OATH)), "Coral, HP 7");
            assert!(!weak_toll_runner(true, Some(22), Some(OATH)), "a guild Fisher stays the giants' runner (Gwen Reeve)");
            assert!(!weak_toll_runner(false, Some(30), Some(OATH)), "strong enough");
            assert!(!weak_toll_runner(false, Some(7), None), "not a toll pen");
            assert!(!weak_toll_runner(false, None, Some(OATH)), "offline: no hp read");
            assert!(!weak_toll_runner(false, Some(0), Some(OATH)), "no levels yet");
        }
        fn world(runner: &str, hp: u8) -> Shared {
            let mut s = Shared::default();
            let mem = |n: &str, j: Job, site: Option<&str>| Member { name: n.into(), job: j, stage: 0, retired: false, site: site.map(String::from), anvil: None };
            s.roster = vec![mem(runner, Job::Carrier, Some("loot_giants")), mem("Tuff", Job::HideRunner, None), mem("Iris Mason", Job::Fisher, Some("fish_guild")), mem("Ada Mason", Job::Fisher, Some("fish_guild"))];
            for (n, h) in [(runner, hp), ("Tuff", 10), ("Iris Mason", 18), ("Ada Mason", 15)] { let l = s.live.entry(n.into()).or_default(); l.online = true; l.hp = (h, h); }
            if runner != "Coral" { s.roster.push(mem("Coral", Job::HideRunner, None)); s.live.entry("Coral".into()).or_default().online = true; }
            s
        }
        /// the giants keep their guild Fisher runner over two passes; Coral (army, HP 7) goes back to hide running, never a fleet
        /// Fisher drafted into the Hide Runners (12 fleet accounts ended as Miners, 2026-11-28)
        #[test]
        fn draft_keeps_a_fisher_runner_and_returns_a_weak_army_one() {
            let mut s = world("Gwen Reeve", 20);
            for _ in 0..2 { let mut moves = 0; draft(&mut s, &mut moves); }
            let job = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).map(|m| m.job);
            assert_eq!(job(&s, "Gwen Reeve"), Some(Job::Carrier), "the guild Fisher stays the runner");
            assert_eq!((job(&s, "Tuff"), job(&s, "Coral")), (Some(Job::HideRunner), Some(Job::HideRunner)));
            let at = |s: &Shared, n: &str| s.roster.iter().find(|m| m.name == n).and_then(|m| m.site.clone());
            assert_eq!(at(&s, "Iris Mason").as_deref(), Some("loot_hobgoblins"), "the other pen's runner");
            assert_eq!(job(&s, "Ada Mason"), Some(Job::Fisher), "no second draft for the giants");
            let mut s = world("Coral", 7);
            let mut moves = 0; draft(&mut s, &mut moves);
            assert_eq!(job(&s, "Coral"), Some(Job::HideRunner), "a weak army runner goes back to hide running");
            let mut moves = 0; draft(&mut s, &mut moves);
            assert_eq!((job(&s, "Ada Mason"), at(&s, "Ada Mason").as_deref()), (Some(Job::Carrier), Some("loot_giants")), "then a guild Fisher, as before");
            assert_eq!(job(&s, "Tuff"), Some(Job::HideRunner));
        }
    }

    // ------------------------------------------------ the Steel's side (farm.rs)
    /// the runner of this pen stands at its spot, empty, and was seen lately
    pub fn open_to(_name: &str, pen: &str) -> bool {
        BOOK.lock().get(pen).is_some_and(|b| b.open && b.seen.is_some_and(|t| t.elapsed() < OPEN_FRESH))
    }
    pub fn spot_of(pen: &str) -> Option<(i32, i32)> { BOOK.lock().get(pen).and_then(|b| b.spot) }
    pub fn runner_of(pen: &str) -> Option<String> { BOOK.lock().get(pen).and_then(|b| b.runner.clone()) }
    pub fn desk(pen: &str) -> Option<DeskSpec> {
        let e = entry_of_pen(pen)?;
        let at = spot_of(pen).unwrap_or(e.3);
        Some(DeskSpec { name: e.2, flow: Flow::ToOwner, at, level: 0, radius: 8, timeout: Duration::from_secs(30), requeue: Requeue::IfHolding })
    }
    pub fn offer(name: &str, load: &Load) { OFFERS.lock().insert(name.to_string(), load.clone()); }
    pub fn forget(name: &str) { OFFERS.lock().remove(name); }

    // ------------------------------------------------ the runner
    /// the house whose toll a pen's loot is (works.py credits the goods a runner banks to the runner's `rsarmy.dev/faction`): the
    /// giants' big bones are the Iron Oath's (audit F4: Bo Chandl, a Charter Fisher, banked them)
    pub const OATH: &str = "iron-oath";
    pub fn pen_house(pen: &str) -> Option<&'static str> { (pen == "giants").then_some(OATH) }
    /// The Oath runner for an Oath pen, pure: an online iron-oath Hide Runner (most hp, then name), while at least one other Hide
    /// Runner keeps the cow field's desk. `hiders`: (name, online, house, hp).
    /// a toll runner works the dungeon pens (the giants: spiders, skeletons): below this base Hitpoints it can't survive the walk
    /// (Coral, HP 7, fled a spider at 3096,9872 for an hour, 0 food, and the Steels' loot trades kept aborting, user 2026-11-28)
    pub const MIN_TOLL_RUNNER_HP: u8 = 30;
    pub fn oath_pick(hiders: &[(String, bool, Option<String>, u8)], house: &str) -> Option<String> {
        if hiders.len() < 2 { return None; }
        hiders.iter().filter(|(_, on, f, hp)| *on && f.as_deref() == Some(house) && *hp >= MIN_TOLL_RUNNER_HP).max_by_key(|(n, _, _, hp)| (*hp, std::cmp::Reverse(n.clone()))).map(|(n, ..)| n.clone())
    }
    /// A runner of another house is swapped out (pure) only when its pack is empty, its desk has no partner and it runs no errand.
    /// A toll pen's runner goes back to hide running (pure) when it is too weak for the dungeon pens (MIN_TOLL_RUNNER_HP) and
    /// came from hide running (an army account). A guild Fisher (a fleet account, hp 15-22) stays the runner, as before
    /// MIN_TOLL_RUNNER_HP: made a Hide Runner, the balancer turned the extras into Miners, an RC job its session and password
    /// can't do (Gwen Reeve and 11 more relogged on "invalid username or password", 2026-11-28). `hp`: base Hitpoints, if online.
    pub fn weak_toll_runner(fleet_account: bool, hp: Option<u8>, house: Option<&str>) -> bool {
        !fleet_account && house.is_some() && hp.is_some_and(|h| h > 0 && h < MIN_TOLL_RUNNER_HP)
    }
    pub fn swap_ok(runner_house: Option<&str>, house: &str, empty: bool, desk_busy: bool, errand: bool) -> bool {
        runner_house.is_some_and(|f| f != house) && empty && !desk_busy && !errand
    }
    fn hiders(s: &Shared) -> Vec<(String, bool, Option<String>, u8)> {
        let fac = |n: &str| s.kube.as_ref().and_then(|k| k.faction.get(n).cloned());
        s.roster.iter().filter(|m| m.job == Job::HideRunner && !m.retired && !crate::fleet::fleet_account(&m.name, m.job))
            .map(|m| (m.name.clone(), s.live.get(&m.name).is_some_and(|l| l.online), fac(&m.name), s.live.get(&m.name).map_or(0, |l| l.hp.1))).collect()
    }
    /// One guild Fisher per pen becomes its loot runner, once: the online one with the most hitpoints (the meet spots'
    /// danger), not on a combat shift. A pen whose loot is a house's toll (pen_house) takes an online Hide Runner of that house
    /// instead, and a runner of another house hands the pen to it once empty (it goes back to site work). Without the Bot
    /// labels (no kube view) nothing changes.
    pub fn draft(s: &mut Shared, moves: &mut usize) {
        for (tag, pen, desk_name, ..) in PENS {
            if *moves >= 4 { return; }
            let house = pen_house(pen);
            let oath = house.and_then(|h| oath_pick(&hiders(s), h));
            if let Some(r) = s.roster.iter().find(|m| !m.retired && m.job == Job::Carrier && m.site.as_deref() == Some(tag)).map(|m| m.name.clone()) {
                // a too-weak toll runner (drafted before MIN_TOLL_RUNNER_HP) goes back to hide running once it's empty and idle;
                // the next pass drafts the strongest guild Fisher as before
                let hp = s.live.get(&r).filter(|l| l.online).map(|l| l.hp.1);
                if weak_toll_runner(crate::fleet::is_fleet_account(s, &r), hp, house) {
                    let empty = s.live.get(&r).is_some_and(|l| l.inv.is_empty());
                    let desk_busy = s.desks.get(desk_name).is_some_and(|d| d.current.is_some() || !d.queue.is_empty());
                    let errand = crate::deliver::busy(&r) || crate::handover::busy(&r);
                    if empty && !desk_busy && !errand {
                        if let Some(mm) = s.roster.iter_mut().find(|m| m.name == r) { mm.job = Job::HideRunner; mm.site = None; }
                        s.event(format!("{r}: loot runner for the {pen} → Hide Runner (base Hitpoints below {MIN_TOLL_RUNNER_HP})"));
                        s.save_roster();
                        *moves += 1;
                    }
                    continue;
                }
                let (Some(h), Some(o)) = (house, oath.clone()) else { continue };
                let rh = s.kube.as_ref().and_then(|k| k.faction.get(&r).cloned());
                let empty = s.live.get(&r).is_some_and(|l| l.online && l.inv.is_empty());
                let desk_busy = s.desks.get(desk_name).is_some_and(|d| d.current.is_some() || !d.queue.is_empty());
                let errand = crate::deliver::busy(&r) || crate::handover::busy(&r);
                if !swap_ok(rh.as_deref(), h, empty, desk_busy, errand) { continue; }
                if let Some(mm) = s.roster.iter_mut().find(|m| m.name == o) { mm.job = Job::Carrier; mm.site = Some(tag.to_string()); }
                s.event(format!("{o}: Hide Runner → loot runner for the {pen} ({h}: its loot is the house's toll); {r} ({}) back to site work", rh.as_deref().unwrap_or("?")));
                // back to its own work: a fleet Fisher to a site, an army account to hide running (never a fleet job: its password)
                if crate::fleet::is_fleet_account(s, &r) { crate::fleet::assign_job(s, &r); }
                else if let Some(mm) = s.roster.iter_mut().find(|m| m.name == r) { mm.job = Job::HideRunner; mm.site = None; }
                s.save_roster();
                *moves += 1;
                continue;
            }
            if let Some(o) = oath {
                if let Some(mm) = s.roster.iter_mut().find(|m| m.name == o) { mm.job = Job::Carrier; mm.site = Some(tag.to_string()); }
                s.event(format!("{o}: Hide Runner → loot runner for the {pen} ({}: its loot is the house's toll)", house.unwrap_or("?")));
                s.save_roster();
                *moves += 1;
                continue;
            }
            let hp = |n: &str| s.live.get(n).map_or(0, |l| l.hp.1);
            let pick = s.roster.iter()
                .filter(|m| m.job == Job::Fisher && !m.retired && m.site.as_deref().is_some_and(|x| x.starts_with("fish_guild")) && s.live.get(&m.name).is_some_and(|l| l.online)
                    && !crate::farm::on_shift(&m.name))
                .max_by_key(|m| (hp(&m.name), std::cmp::Reverse(m.name.clone()))).map(|m| (m.name.clone(), hp(&m.name)));
            let Some((n, h)) = pick else { return };
            if let Some(m) = s.roster.iter_mut().find(|m| m.name == n) { m.job = Job::Carrier; m.site = Some(tag.into()); }
            s.event(format!("{n}: guild Fisher → loot runner for the {pen} (hp {h}, meet {:?}): the Steels' loot to the Edgeville bank", spot_for(pen, h)));
            s.save_roster();
            *moves += 1;
        }
    }
    fn pen_of_member(m: &Member) -> Option<&'static str> { m.site.as_deref().and_then(entry).map(|e| e.1) }
    fn my_spot(m: &Member, w: &World) -> Option<(i32, i32)> { spot_for(pen_of_member(m)?, w.base_level(super::STAT_HP)) }
    fn at_spot(m: &Member, w: &World) -> bool { my_spot(m, w).is_some_and(|s| w.pos().is_some_and(|p| p.2 == 0) && w.dist(s.0, s.1) <= AT) }
    fn by_booth(w: &World) -> bool { w.region() == Region::Surface && w.pos().is_some_and(|p| p.2 == 0) && w.dist(BOOTH.1, BOOTH.2) <= 4 }

    /// Every think of a runner: publish its book (spot, open), log a banked load and the status line. Returns whether it
    /// works its desk now (at the spot with an empty pack, or a Steel in line / a trade window).
    pub fn think(name: &str, m: &Member, w: &World, sh: &Arc<Mutex<Shared>>, window_recent: bool) -> bool {
        let Some(pen) = pen_of_member(m) else { return false };
        let Some(spec) = desk(pen) else { return false };
        // no food errands (it carries nothing but the load): a drafted shift pilot stood at the cooks' food desk (Bo Chandl)
        if super::food_errand(name) { super::food_errand_end(name); }
        let serving = crate::desk::has_work(sh, &spec);
        let held: Vec<(u16, u32)> = w.inv.slots.iter().flatten().copied().collect();
        let here = at_spot(m, w);
        let mut events = vec![];
        {
            let mut all = BOOK.lock();
            let b = all.entry(pen).or_default();
            b.runner = Some(name.to_string());
            b.spot = my_spot(m, w);
            b.open = here && held.is_empty() && !in_trade(w);
            b.seen = Some(Instant::now());
            b.started.get_or_insert_with(Instant::now);
            // banked: the pack went empty at the Edgeville booth after a deposit of Steels' loads
            if held.is_empty() && !b.carry.is_empty() && by_booth(w) {
                let carry = std::mem::take(&mut b.carry);
                let n: u32 = carry.iter().map(|(_, c)| *c).sum();
                let mut kinds: HashMap<u16, u32> = HashMap::new();
                for (o, c) in &carry { *kinds.entry(*o).or_default() += *c; }
                let mut k: Vec<(u16, u32)> = kinds.into_iter().collect(); k.sort();
                if b.pending > 0 {
                    for (o, c) in &k { *b.banked.entry(*o).or_default() += *c as u64; }
                    b.loads += 1;
                    events.push(format!("{name}: LOOT RUNNER banked load #{} at Edgeville ({} Steels' loads): {n} items {:?}", b.loads, b.pending, k));
                } else {
                    events.push(format!("{name}: LOOT RUNNER banked its own leftovers at Edgeville: {n} items {:?}", k));
                }
                b.pending = 0;
            }
            if b.line.is_none_or(|t| t.elapsed() >= STATUS_EVERY) {
                b.takes.retain(|t| t.elapsed() < Duration::from_secs(3600));
                let mins = b.started.map_or(0, |t| t.elapsed().as_secs() / 60);
                events.push(format!("{name}: {}", status_line(pen, name, b.open, b.takes.len(), b.loads, b.took_items, &b.banked, mins)));
                b.line = Some(Instant::now());
            }
        }
        if !events.is_empty() { let mut s = sh.lock(); for e in events { s.event(e); } }
        here && (held.is_empty() || window_recent || serving)
    }

    /// The runner's desk work this frame (fleet::think, at_desk): answer `wts loot <n>`, take the trades, log them.
    pub fn tick(name: &str, m: &Member, w: &World, out: &mut Out, exec: &mut Exec, sh: &Arc<Mutex<Shared>>, ctl: &mut DeskCtl) {
        let Some(pen) = pen_of_member(m) else { return };
        let Some(spec) = desk(pen) else { return };
        let free = w.free_slots();
        let window = in_trade(w) || ctl.seen().is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        chatmarket::owner_listen(name, 0, &[spec.name], w, out, sh, &mut |s: &mut Shared, h: &Heard| {
            let ours = s.roster.iter().any(|x| x.name == h.who && x.job == Job::Duelist && !x.retired) && crate::farm::pen_of(h.who).is_some_and(|p| p.runner == pen);
            let mut all = BOOK.lock();
            let b = all.entry(pen).or_default();
            let reserved = promised(&b.wants, h.who, Instant::now()) as usize;
            let yes = answer(ours, h.buy, h.obj, h.n, free.saturating_sub(reserved))?;
            let ask = chatmarket::render_ask(h.buy, h.item, h.n);
            if yes {
                crate::desk::enqueue(s, &spec, h.who);
                b.wants.insert(h.who.to_string(), (h.n, Instant::now()));
                b.answers += 1;
                Some((chatmarket::render_trade(h.who), format!("{name}: LOOT RUNNER answer {} {ask}: trade me ({free} free, {reserved} reserved)", h.who)))
            } else {
                b.nos += 1;
                Some((chatmarket::render_no(h.who, "loot"), format!("{name}: LOOT RUNNER answer {} {ask}: no loot ({free} free, {reserved} reserved)", h.who)))
            }
        });
        // every trade booked since the last look: one line per Steel
        let (done, rates) = { let s = sh.lock(); s.desks.get(spec.name).map(|d| (d.done, d.rates.iter().cloned().collect::<Vec<_>>())).unwrap_or_default() };
        let took: Vec<(String, String)> = {
            let mut all = BOOK.lock();
            let b = all.entry(pen).or_default();
            let fresh = (done.saturating_sub(b.done) as usize).min(rates.len());
            b.done = b.done.max(done);
            rates[rates.len() - fresh..].iter().map(|(p, items, ticks)| {
                b.takes.push(Instant::now()); b.took_items += *items as u64; b.wants.remove(p); b.pending += 1;
                (p.clone(), format!("{name}: LOOT RUNNER took {p}'s load: {items} items in {ticks} ticks ({} free now); to the Edgeville bank", w.free_slots()))
            }).collect()
        };
        for (p, _) in &took { forget(p); }
        if !took.is_empty() { let mut s = sh.lock(); for (_, e) in took { s.event(e); } }
        if exec.busy() && !window { return; }
        crate::desk::owner_tick(name, &[&spec], w, out, sh, ctl, &|_: &Shared, _: &DeskSpec, p: &str| OFFERS.lock().get(p).cloned().filter(|l| !l.is_empty()));
    }

    /// The runner's plan (courier::plan, after the escape): east if drafted west (boat fares), bank anything held at
    /// Edgeville, else to the meet spot and stand there (think/tick run the desk).
    pub fn plan(m: &Member, w: &World, rt: &Routes, sh: &Arc<Mutex<Shared>>) -> Option<Vec<Action>> {
        if !is_runner(m) { return None; }
        let pen = pen_of_member(m)?;
        let spot = my_spot(m, w)?;
        let Some((x, _, _)) = w.pos() else { return Some(vec![]) };
        let west = crate::fleet::west_side(x);
        let state = |s: &str| sh.lock().live.entry(m.name.clone()).or_default().state = s.into();
        if west && w.inv.count(COINS) < TWO_FARES {
            if let Some(v) = crate::fleet::want_coins(m, w, rt, sh, TWO_FARES) { state("loot runner: fares from the Treasurer"); return Some(v); }
            state("loot runner: earning the boat fare"); return Some(crate::fleet::earn_fare(w, rt).unwrap_or_default());
        }
        // a queued Steel whose load doesn't fit the free slots is not served: bank first (Gwen kept 15 free after Fen's load
        // and sat serving Ada's 20-slot load, "doesn't have enough inventory space", for 2 h, 2026-11-25)
        let need = BOOK.lock().get(pen).and_then(|b| b.wants.values().map(|(n, _)| *n).max()).unwrap_or(0) as usize;
        let serving = desk(pen).is_some_and(|d| crate::desk::has_work(sh, &d)) && w.free_slots() >= need;
        let held: Vec<(u16, u32)> = w.inv.slots.iter().flatten().copied().collect();
        let kinds = bank_kinds(&held, west);
        if !kinds.is_empty() && !serving && !in_trade(w) {
            if !by_booth(w) { return Some(vec![Action::Travel(Goal::near(0, BOOTH.1, BOOTH.2, 3))]); }
            { let mut all = BOOK.lock(); let b = all.entry(pen).or_default(); if b.carry.is_empty() { b.carry = held.clone(); } }
            sh.lock().event(format!("{}: LOOT RUNNER bank: depositing {} kinds ({} items) at Edgeville", m.name, kinds.len(), held.iter().map(|(_, c)| *c).sum::<u32>()));
            return Some(vec![Action::BankOps { booth: BOOTH, ops: kinds.into_iter().map(BankOp::DepositAll).collect(), timeout: 60 }]);
        }
        if !at_spot(m, w) { return Some(vec![Action::Travel(Goal::near(0, spot.0, spot.1, 1))]); }
        Some(vec![])
    }

    /// fleet status → "loot_runners"
    pub fn status() -> serde_json::Value {
        let mut all = BOOK.lock();
        let v: serde_json::Map<String, serde_json::Value> = all.iter_mut().map(|(pen, b)| {
            b.takes.retain(|t| t.elapsed() < Duration::from_secs(3600));
            (pen.to_string(), serde_json::json!({ "runner": b.runner, "open": b.open, "spot": b.spot, "loads_60m": b.takes.len(), "loads_banked": b.loads,
                "items_taken": b.took_items, "answers": b.answers, "nos": b.nos, "banked": b.banked.iter().map(|(o, n)| (o.to_string(), *n)).collect::<HashMap<_, _>>() }))
        }).collect();
        serde_json::Value::Object(v)
    }

    /// tests: a pen's runner open (or closed) at its spot
    #[cfg(test)]
    pub(crate) fn test_open(pen: &'static str, open: bool) {
        let spot = spot_for(pen, STRONG_HP);
        BOOK.lock().insert(pen, Book { runner: Some("Lo Runner".into()), spot, open, seen: Some(Instant::now()), ..Default::default() });
    }

    pub(crate) fn lock_probe(v: &mut Vec<(&'static str, bool)>) {
        crate::held!(v, BOOK);
        crate::held!(v, OFFERS);
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// `wts loot 18` from a Steel of the pen is answered `trade me` with the room, `no loot` without; nothing else is ours
        #[test]
        fn reservation_counts_other_steels_until_timeout() {
            let now = Instant::now();
            let mut w: HashMap<String, (u32, Instant)> = HashMap::new();
            w.insert("Ada".into(), (20, now));
            w.insert("Fen".into(), (5, now));
            assert_eq!(promised(&w, "Gus", now), 25);
            assert_eq!(promised(&w, "Ada", now), 5, "own old promise is not extra");
            // 28 free, 25 promised: a 10-slot ask is refused, a 3-slot one fits
            assert_eq!(answer(true, false, chatmarket::LOOT, 10, 28usize.saturating_sub(25)), Some(false));
            assert_eq!(answer(true, false, chatmarket::LOOT, 3, 28usize.saturating_sub(25)), Some(true));
            // after ASK_WAIT the promises lapse
            let later = now + chatmarket::ASK_WAIT + Duration::from_secs(1);
            assert_eq!(promised(&w, "Gus", later), 0);
        }

        #[test]
        fn answers_wts_loot() {
            use rs_proto::chat::{pack, unpack};
            let heard = unpack(&pack(&chatmarket::render_ask(false, "loot", 18)));
            let Some(chatmarket::Msg::Ask { buy, item, n }) = chatmarket::parse(&heard) else { panic!("{heard}") };
            assert_eq!((buy, item.as_str(), n), (false, "loot", 18));
            let obj = chatmarket::item_id(&item).unwrap();
            assert_eq!(obj, chatmarket::LOOT);
            assert_eq!(chatmarket::item_name(chatmarket::LOOT), Some("loot"), "the asker names it (asker_tick skips an unnamed obj)");
            assert_eq!(answer(true, buy, obj, n, 28), Some(true));
            assert_eq!(answer(true, buy, obj, n, 10), Some(false), "no room: no loot");
            assert_eq!(answer(false, buy, obj, n, 28), None, "another pen's Steel (or not a Steel)");
            assert_eq!(answer(true, true, obj, n, 28), None, "a wtb is not ours");
            assert_eq!(answer(true, false, crate::ids::COINS, n, 28), None, "coins are the treasury's");
            assert_eq!(chatmarket::parse(&unpack(&pack(&chatmarket::render_no("Ivo Steel", "loot")))), Some(chatmarket::Msg::No { who: "ivo steel".into(), item: "loot".into() }));
            assert_eq!(chatmarket::parse(&unpack(&pack(&chatmarket::render_trade("Ivo Steel")))), Some(chatmarket::Msg::Trade { who: "ivo steel".into() }));
        }

        /// the runner banks everything (coins too) once east; west it keeps the boat fares
        #[test]
        fn banks_everything() {
            let inv = vec![(532, 1), (532, 1), (995, 4000), (207, 1)];
            assert_eq!(bank_kinds(&inv, false), vec![207, 532, 995]);
            assert_eq!(bank_kinds(&inv, true), vec![207, 532]);
            assert!(bank_kinds(&[], false).is_empty());
        }

        /// the meet: giants by hp (a 10-hp bot has no path past the north door), hobgoblins one spot
        #[test]
        fn meet_spots() {
            assert_eq!(spot_for("giants", 16), Some((3097, 9872)));
            assert_eq!(spot_for("giants", 10), Some((3097, 9872)));
            assert_eq!(spot_for("hobgoblins", 10), Some((3088, 3722)));
            assert_eq!(spot_for("cows", 16), None);
        }

        /// the desk is a ToOwner desk at the meet; the Steel's offer is what load_for gives (open_to: farm.rs steel_wts_loot_trigger)
        #[test]
        fn open_and_offer() {
            assert!(!open_to("Ada Steel", "warriors"), "no runner there");
            assert!(desk("warriors").is_none());
            assert_eq!(desk("hobgoblins").unwrap().at, (3088, 3722));
            assert_eq!(desk("hobgoblins").unwrap().flow, Flow::ToOwner);
            offer("Ada Steel", &vec![(225, 0), (995, 2000)]);
            assert_eq!(OFFERS.lock().get("Ada Steel").cloned(), Some(vec![(225, 0), (995, 2000)]));
            forget("Ada Steel");
            assert!(!OFFERS.lock().contains_key("Ada Steel"));
        }

        #[test]
        fn status_line_reads() {
            let mut b = HashMap::new(); b.insert(532u16, 40u64); b.insert(995, 3000);
            let l = status_line("giants", "Hugo Fletch", true, 3, 5, 120, &b, 60);
            assert!(l.starts_with("LOOT RUNNER giants · Hugo Fletch at the meet · 3 loads in the last hour · 5 banked, 120 items taken in 60 min · banked [995x3000 532x40]"), "{l}");
        }
    }
}
