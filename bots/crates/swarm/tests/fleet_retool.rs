// A site worker without its tool (fleet.rs retool, want_coins, the coin desk in think), from the states the live fleet
// was stuck in on 2026-11-17, no server needed:
// - 14 woodcutters/fishers stood "thinking" at the Draynor booth holding 1-12 coins: Action::Bank's `until: Has(COINS)`
//   was already met, so it ended before the bank opened (2 more at the general store, the same way);
// - 9 with no coins and nothing to sell clicked trees and spots with no tool;
// - Eli Potter (421 coins, 25 raw fish) timed out at Bob's counter: no free slot for the pickaxe;
// - Juno Baker (28 iron ore, 0 coins) sat at the coin desk: a trade can't put coins in a full pack holding none.
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use swarm::army::{Job, Live, Member, Shared};
use swarm::exec::{Action, BankOp, Cond, Exec};
use swarm::routes::Route;
use swarm::world::World;

const COINS: u16 = 995;
/// thieve_lumbridge's center: the Treasurer's spot (the coin desks)
const TREASURY: (i32, i32) = (3226, 3222);
const DRAYNOR: (i32, i32) = (3092, 3243);
const BOB: (i32, i32) = (3231, 3205);
const GERRANT: (i32, i32) = (3014, 3225);

/// the RC routes plus the fleet's, as rcarmy loads them
fn routes() -> HashMap<String, Route> {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    swarm::fleet::load_sites(&format!("{data}/fleet-sites.json")).unwrap();
    let mut rt = swarm::routes::load(&format!("{data}/routes.json")).unwrap();
    rt.extend(swarm::routes::load(&format!("{data}/fleet-routes.json")).unwrap());
    rt
}

fn member(name: &str, job: Job, site: &str) -> Member { Member { name: name.into(), job, stage: 0, retired: false, site: Some(site.into()), doric: true } }

/// the Treasurer at its spot holding `coins` (online or not), and the worker, on the roster
fn shared(coins: u32, online: bool, worker: &Member) -> Arc<Mutex<Shared>> {
    let mut s = Shared::default();
    s.roster.push(member("Hal Forger", Job::Treasurer, "thieve_lumbridge"));
    s.roster.push(worker.clone());
    s.live.insert("Hal Forger".into(), Live { online, pos: Some((TREASURY.0, TREASURY.1, 0)), pid: Some(1), inv: vec![(COINS, coins)], ..Default::default() });
    Arc::new(Mutex::new(s))
}

fn bot(at: (i32, i32), inv: &[(u16, u32)]) -> World {
    let mut w = World::default();
    w.me.pos = Some((at.0, at.1, 0));
    w.inv.slots = vec![None; 28];
    for (i, it) in inv.iter().enumerate() { w.inv.slots[i] = Some(*it); }
    // the login burst's stats (retool judges nothing before them); 10 hitpoints, not "in danger"
    for st in 0..21u8 { w.stats.insert(st, (0, 1)); }
    // woodcutting, fishing, mining at the sites' levels (oaks, iron: 15): fleet.rs under_level reassigns a worker under them
    for st in [8u8, 10, 14] { w.stats.insert(st, (0, 40)); }
    w.stats.insert(3, (1154, 10));
    w
}

fn plan(m: &Member, w: &World, rt: &HashMap<String, Route>, sh: &Arc<Mutex<Shared>>) -> Vec<Action> { swarm::fleet::plan(m, w, rt, &mut Default::default(), sh) }
fn labels(v: &[Action]) -> Vec<String> { v.iter().map(|a| a.label()).collect() }
fn need(sh: &Arc<Mutex<Shared>>, name: &str) -> Option<u32> { sh.lock().unwrap().fleet.coin_need.get(name).copied() }
fn banks(v: &[Action]) -> bool { v.iter().any(|a| matches!(a, Action::BankOps { .. } | Action::Bank { .. })) }
fn withdraws_coins(v: &[Action]) -> bool { v.iter().any(|a| matches!(a, Action::BankOps { ops, .. } if ops.iter().any(|o| matches!(o, BankOp::Withdraw { obj: COINS, .. })))) }

/// one think, as rcarmy's session runs it
fn think(name: &str, w: &mut World, sh: &Arc<Mutex<Shared>>, exec: &mut Exec) {
    let mut out = swarm::net::Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
    let (mut ss, mut ev) = (swarm::fleet::Sess::default(), Default::default());
    swarm::fleet::think(name, w, &mut out, exec, sh, &mut ss, &mut ev);
}
fn exec(rt: &HashMap<String, Route>) -> Exec { Exec::new(Arc::new(rt.clone()), Arc::new(HashMap::new())) }

#[test]
fn broke_worker_asks_the_treasury() {
    let rt = routes();
    let kai = member("Kai Tanner", Job::Woodcutter, "wc_cooks_guild");
    let sh = shared(10_000, true, &kai);
    // 12 coins at the Draynor booth. Before: "bank: withdraw 995", done before the bank opened, every think for 30+ min
    let p = plan(&kai, &bot(DRAYNOR, &[(COINS, 12)]), &rt, &sh);
    assert!(!p.is_empty() && !p.iter().any(|a| matches!(a, Action::Bank { .. })) && !withdraws_coins(&p), "{:?}", labels(&p));
    assert_eq!(need(&sh, "Kai Tanner"), Some(18), "the axe's top price (Bob's last one) registered with the treasury");
    // nothing to bank first: the walk to the Treasurer
    let p = plan(&kai, &bot(DRAYNOR, &[]), &rt, &sh);
    assert!(!p.is_empty() && !banks(&p), "{:?}", labels(&p));
    // at its spot: nothing to plan (think's coin desk pays)
    assert!(plan(&kai, &bot(TREASURY, &[]), &rt, &sh).is_empty());
    assert_eq!(need(&sh, "Kai Tanner"), Some(18));
}

#[test]
fn paid_worker_walks_to_the_shop_with_its_coins() {
    let rt = routes();
    // paid at Lumbridge, bound for Port Sarim past Draynor: go() banked coins before a risky road, and the net money
    // went back into the bank (the fisher then asked the treasury again, forever)
    let pip = member("Pip Delver", Job::Fisher, "fish_rimmington");
    let sh = shared(10_000, true, &pip);
    sh.lock().unwrap().fleet.coin_need.insert("Pip Delver".into(), 5);
    let p = plan(&pip, &bot(TREASURY, &[(COINS, 5), (1623, 1)]), &rt, &sh);
    assert!(!p.is_empty() && !banks(&p), "Lumbridge → Gerrant's: {:?}", labels(&p));
    assert_eq!(need(&sh, "Pip Delver"), None, "off the treasury's book once paid");
    // withdrew its price at Draynor: straight to Bob's with it
    let ned = member("Ned Mason", Job::Woodcutter, "wc_draynor_manor_2");
    let sh = shared(10_000, true, &ned);
    let p = plan(&ned, &bot(DRAYNOR, &[(COINS, 18), (1511, 1)]), &rt, &sh);
    assert!(!p.is_empty() && !banks(&p), "Draynor → Bob's: {:?}", labels(&p));
    assert_eq!(labels(&plan(&ned, &bot(BOB, &[(COINS, 18)]), &rt, &sh)), ["shop at npc 519"]);
}

#[test]
fn full_pack_makes_room_first() {
    let rt = routes();
    let no_drop = |p: &[Action]| !p.iter().any(|a| matches!(a, Action::Drop { .. }));
    // Eli Potter, a fisher made a Digger: the pickaxe needs a free slot. To the nearest bank (nothing dropped)...
    let eli = member("Eli Potter", Job::Digger, "iron_rimmington");
    let sh = shared(10_000, true, &eli);
    let mut inv = vec![(1351, 1), (303, 1), (COINS, 421)];
    inv.extend(std::iter::repeat_n((317, 1), 25));
    let p = plan(&eli, &bot((3229, 3205), &inv), &rt, &sh);
    assert!(!p.is_empty() && no_drop(&p) && !p.iter().any(|a| matches!(a, Action::Shop { .. })), "{:?}", labels(&p));
    // ...where the fish go in, and the coins and tools stay (with webwalk data the booth's arrival area is the walkable
    // one within 3 of it: from 3092,3243 that can still be a Travel there first)
    let p = plan(&eli, &bot(DRAYNOR, &inv), &rt, &sh);
    match p.first() {
        Some(Action::BankOps { ops, .. }) => assert_eq!(ops.iter().map(|o| format!("{o:?}")).collect::<Vec<_>>(), ["DepositAll(317)"]),
        Some(Action::Travel(_)) => assert!(no_drop(&p)),
        _ => panic!("{:?}", labels(&p)),
    }
    assert_eq!(labels(&plan(&eli, &bot(BOB, &inv[..3]), &rt, &sh)), ["shop at npc 519"]);
    // a full pack holding no coins can't be paid either: room first (banked), then the treasury
    let rex = member("Rex Smith", Job::Woodcutter, "willow_rimmington");
    let sh = shared(10_000, true, &rex);
    let logs: Vec<(u16, u32)> = std::iter::repeat_n((1519, 1), 28).collect();
    let p = plan(&rex, &bot(TREASURY, &logs), &rt, &sh);
    assert!(!p.is_empty() && no_drop(&p), "{:?}", labels(&p));
    assert_eq!(need(&sh, "Rex Smith"), None);
}

#[test]
fn no_treasury_coins_falls_back_and_never_idles() {
    let rt = routes();
    for (name, treasury, online) in [("Wyn Dyer", 0, true), ("Nia Dyer", 10_000, false)] {
        let m = member(name, Job::Woodcutter, "oak_dig_site");
        let sh = shared(treasury, online, &m);
        // empty treasury or Treasurer offline: our bank, opened for real (done once the coins are out or it shows none)
        let p = plan(&m, &bot(DRAYNOR, &[(COINS, 8)]), &rt, &sh);
        assert!(withdraws_coins(&p), "{name}: {:?}", labels(&p));
        assert_eq!(need(&sh, name), None, "{name}: nothing registered");
        // the bank seen and short: off to pickpocket at Lumbridge, not the bank again
        let mut w = bot(DRAYNOR, &[(COINS, 8)]); w.bank_seen = true;
        let p = plan(&m, &w, &rt, &sh);
        assert!(!p.is_empty() && !withdraws_coins(&p), "{name}: {:?}", labels(&p));
        // at the thieving spot with a man in sight: a pick (3 coins)
        let mut w = bot(TREASURY, &[(COINS, 8)]); w.bank_seen = true;
        w.npcs.list.push(rs_proto::npc::Npc { nid: 77, ntype: 1, x: TREASURY.0 + 2, z: TREASURY.1, anim: 0, anim_n: 0, face: 0xffff });
        let p = plan(&m, &w, &rt, &sh);
        assert!(matches!(p.as_slice(), [Action::OpNpcId { op: 3, nid: 77, .. }]), "{name}: {:?}", labels(&p));
    }
}

#[test]
fn coin_desk_lets_go_of_an_unpayable_worker() {
    let rt = routes();
    // Juno Baker at the coin desk: 28 iron ore, no coins, 3,700 registered for an adamant pickaxe
    let juno = member("Juno Baker", Job::Digger, "iron_rimmington");
    let sh = shared(3958, true, &juno);
    sh.lock().unwrap().fleet.coin_need.insert("Juno Baker".into(), 3700);
    let mut w = bot((3225, 3222), &std::iter::repeat_n((440, 1), 28).collect::<Vec<_>>());
    w.worn.slots = vec![Some((1265, 1))];
    w.stats.insert(14, (0, 32));
    let mut ex = exec(&rt);
    think("Juno Baker", &mut w, &sh, &mut ex);
    { let s = sh.lock().unwrap(); assert_eq!(s.fleet.coin_need.get("Juno Baker"), None); assert_ne!(s.live["Juno Baker"].state, "at the desk"); }
    assert!(ex.busy(), "plan() ran again (it banks the ore)");
    // a worker the treasury can pay stays in line
    let vic = member("Vic Cooper", Job::Woodcutter, "willow_market");
    let sh = shared(10_000, true, &vic);
    sh.lock().unwrap().fleet.coin_need.insert("Vic Cooper".into(), 18);
    let mut w = bot((3225, 3222), &[(COINS, 3)]);
    think("Vic Cooper", &mut w, &sh, &mut exec(&rt));
    let s = sh.lock().unwrap();
    assert_eq!(s.fleet.coin_need.get("Vic Cooper"), Some(&18));
    assert_eq!(s.live["Vic Cooper"].state, "at the desk");
    assert!(s.desks.get("coin_out").is_some_and(|d| d.queue.iter().any(|n| n == "Vic Cooper")));
}

#[test]
fn sold_out_shop_sends_the_worker_pickpocketing() {
    let rt = routes();
    // "The shop has run out of stock." mid-buy: the buy ends now (not at its 60 s timeout), and the next plan picks
    // pockets at Lumbridge for a while instead of asking the empty shop again
    let iris = member("Iris Reeve", Job::Fisher, "fish_rimmington");
    let sh = shared(10_000, true, &iris);
    let mut w = bot(GERRANT, &[(COINS, 5)]);
    let mut ex = exec(&rt);
    let mut out = swarm::net::Out::new(rs_proto::isaac::Isaac::new(&[0, 0, 0, 0]));
    ex.set(vec![Action::Shop { npc: 558, sell: vec![], buy: Some((303, 0)), until: Cond::Has(303), timeout: 60 }]);
    ex.tick(&w, &mut out);
    assert_eq!(ex.label(), "shop at npc 558");
    w.messages.push("The shop has run out of stock.".into());
    think("Iris Reeve", &mut w, &sh, &mut ex);
    assert!(ex.busy() && !ex.label().starts_with("shop"), "{}", ex.label());
    let p = plan(&iris, &bot(GERRANT, &[(COINS, 5)]), &rt, &sh);
    assert!(!p.is_empty() && !p.iter().any(|a| matches!(a, Action::Shop { .. })), "{:?}", labels(&p));
}
