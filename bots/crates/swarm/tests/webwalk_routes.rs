//! Regression: the web walker against every named route the bots use today (bots/data/routes.json and
//! fleet-routes.json, precomputed by gen-routes.mts with the same engine collision). Each route's (from, target) must
//! render for a fragile bot without fares, and the nav.rs boat rules must hold: with no fare there is no way west
//! (White Wolf Mountain is over MAX_RISK), with the fares the trip takes the boats.
use swarm::webwalk::{graph::Caps, render::{Avoid, Goal, Search, Step}};

fn routes() -> Vec<(String, (i32, i32), (i32, i32), usize)> {
    let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/");
    let mut v = vec![];
    for f in ["routes.json", "fleet-routes.json"] {
        let Ok(t) = std::fs::read_to_string(format!("{d}{f}")) else { continue };
        let j: serde_json::Value = serde_json::from_str(&t).unwrap();
        for (name, r) in j.as_object().unwrap() {
            if name.starts_with('_') || name.starts_with("maze") || !r["ok"].as_bool().unwrap_or(false) || r["level"].as_u64() != Some(0) { continue; }
            let p = |k: &str| (r[k][0].as_i64().unwrap() as i32, r[k][1].as_i64().unwrap() as i32);
            v.push((name.clone(), p("from"), p("target"), r["tiles"].as_u64().unwrap_or(0) as usize));
        }
    }
    v.sort();
    v
}

#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn every_named_route_renders() {
    let Some(g) = swarm::webwalk::graph() else { eprintln!("SKIPPED: no webwalk data (scripts/gen-webwalk.sh)"); return };
    let mut s = Search::new(g);
    let caps = Caps { fragile: true, ..Default::default() };
    let (mut n, mut longer, mut ms) = (0, vec![], 0u64);
    let mut fails = vec![];
    let mut unsafe_n = 0;
    for (name, from, to, old) in routes() {
        match s.render(g, (0, from.0, from.1), &Goal::near(0, to.0, to.1, 0), &caps, &Avoid::default()) {
            Ok(r) => {
                n += 1;
                ms += r.ms as u64;
                // old `tiles` counts the start tile too
                let old = old.saturating_sub(1);
                if r.tiles as usize > old + old / 10 + 3 { longer.push(format!("{name}: {} tiles vs {old} (risk {})", r.tiles, r.risk)); }
            }
            // over White Wolf Mountain without a fare: nav.rs refused these too (route_safe: risk > MAX_RISK)
            Err(e) if e.starts_with("no safe path") => unsafe_n += 1,
            Err(e) => fails.push(format!("{name}: {e}")),
        }
    }
    eprintln!("{n} routes rendered ({} ms total), {unsafe_n} refused as unsafe; {} longer than the old route by > 10% (danger detours):", ms, longer.len());
    for l in &longer { eprintln!("  {l}"); }
    for f in &fails { eprintln!("  FAIL {f}"); }
    assert!(fails.is_empty(), "{} named routes don't render", fails.len());
}

fn trip(s: &mut Search, from: (i32, i32), to: (i32, i32), coins: u32) -> Result<swarm::webwalk::render::Render, String> {
    let g = swarm::webwalk::graph().unwrap();
    let mut caps = Caps { fragile: true, coins, ..Default::default() };
    caps.items.insert(995, coins);
    s.render(g, (0, from.0, from.1), &Goal::near(0, to.0, to.1, 3), &caps, &Avoid::default())
}

/// nav.rs boats_reach_ardougne: with the fare, Falador ↔ Ardougne goes by boat, never over the mountain; without it
/// there is no trip at all
#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn boats_reach_ardougne() {
    let Some(g) = swarm::webwalk::graph() else { return };
    let mut s = Search::new(g);
    for (from, to, what) in [((2946, 3370), (2595, 3234), "qm → iron zoo"), ((2655, 3284), (2946, 3370), "ardougne bank → qm"), ((3222, 3222), (2629, 3144), "spawn → fight arena iron")] {
        let r = trip(&mut s, from, to, 100).unwrap_or_else(|e| panic!("{what}: {e}"));
        let boats = r.steps.iter().filter(|s| matches!(s, Step::Boat { .. })).count();
        assert_eq!(boats, 2, "{what}: {boats} boats");
        assert!(r.risk <= 330, "{what}: risk {}", r.risk);
        assert!(trip(&mut s, from, to, 0).is_err(), "{what}: a trip without the fare (over the mountain?)");
    }
    // one fare is not enough from Ardougne: it would strand the bot on Karamja (Jo Miller held at Brimhaven with 41)
    assert!(trip(&mut s, (2655, 3284), (2946, 3370), 41).is_err(), "ardougne with 41 coins: planned a trip it can't pay for");
}

/// nav.rs plans_on_real_routes: places the fleet travels between
#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn plans_fleet_trips() {
    let Some(g) = swarm::webwalk::graph() else { return };
    let mut s = Search::new(g);
    for (from, to, what) in [((3095, 3336), (3092, 3243), "draynor manor → draynor bank"), ((3276, 3449), (2991, 3168), "varrock → rimmington fish"),
                             ((3222, 3222), (3307, 3432), "spawn → oak dig site"), ((2843, 3432), (3092, 3243), "catherby → draynor bank"),
                             ((3222, 3222), (2991, 3168), "spawn → rimmington fish"), ((3222, 3222), (3095, 3336), "spawn → draynor manor wc"),
                             ((3095, 3336), (3231, 3205), "draynor manor → bob"), ((3252, 3420), (2946, 3370), "varrock e bank → qm"),
                             ((3011, 3355), (2946, 3370), "falador e bank → qm")] {
        let r = trip(&mut s, from, to, 0);
        let r = match (what, r) {
            // Catherby is behind White Wolf Mountain: no safe trip without the boats
            (w, Err(_)) if w.starts_with("catherby") => continue,
            (_, r) => r.unwrap_or_else(|e| panic!("{what}: {e}")),
        };
        eprintln!("{what}: {} tiles, {} doors, risk {}, {} ms", r.tiles, r.doors, r.risk, r.ms);
    }
}

/// Biohazard, Mourner HQ (Rex Steel, 2026-11-21: 408 relogs on "leg (2547, 3325) → (2547, 3324) on level 0: the server
/// can't take that step"). From the upstairs west room, down the spiral stairs and east through door 1530 (2546,3325):
/// its open variant (1531) lands on 2547,3325's south edge and walls off the one-tile vestibule, so the trip closes it
/// behind it. And back up the same way (from the east side the open door doesn't block).
#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn mourner_hq_closes_the_door_behind_it() {
    let Some(g) = swarm::webwalk::graph() else { return };
    let mut s = Search::new(g);
    let caps = Caps { fragile: false, hp: 43, combat: 40, ..Default::default() };
    let r = s.render(g, (1, 2546, 3325), &Goal::near(0, 2551, 3322, 1), &caps, &Avoid::default()).unwrap_or_else(|e| panic!("down: {e}"));
    let doors: Vec<(u16, i32, i32)> = r.steps.iter().filter_map(|s| if let Step::Door { id, x, z, .. } = s { Some((*id, *x, *z)) } else { None }).collect();
    assert_eq!(doors, vec![(1530, 2546, 3325), (1531, 2547, 3325)], "down: open 1530, then close it (1531) from the vestibule: {:?}", r.steps);
    let r = s.render(g, (0, 2551, 3322), &Goal::near(1, 2545, 3325, 1), &caps, &Avoid::default()).unwrap_or_else(|e| panic!("up: {e}"));
    assert!(r.steps.iter().any(|s| matches!(s, Step::Door { id: 1530, .. })), "up: through door 1530: {:?}", r.steps);
}

/// The Witch's House garden is a pocket behind quest doors (quest_ball.rs2). Its way out is the back door (garden side
/// only: a bot in the garden came through it, so %ballquest is past the mouse door), the porch, door 1530 and the front
/// door from inside. Mae Steel sat in the upper lane (2920,3466): "no path … (100 tiles searched)" ×1326, 2026-11-21.
/// Outside → in stays shut: the back door is locked from the porch side until the quest opens it, and only the quester
/// (quest/ball.rs) takes it inwards.
#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn witch_garden_leaves_through_the_house() {
    let Some(g) = swarm::webwalk::graph() else { return };
    let mut s = Search::new(g);
    let caps = Caps { fragile: false, hp: 48, combat: 40, ..Default::default() };
    let r = s.render(g, (0, 2920, 3466), &Goal::near(0, 2899, 3465, 0), &caps, &Avoid::default()).unwrap_or_else(|e| panic!("out: {e}"));
    let locs: Vec<u16> = r.steps.iter().filter_map(|s| if let Step::Loc { id, .. } = s { Some(*id) } else { None }).collect();
    assert_eq!(locs, vec![2862, 2861], "back door, then the front door: {:?}", r.steps);
    assert!(s.render(g, (0, 2899, 3465), &Goal::near(0, 2920, 3466, 0), &caps, &Avoid::default()).is_err(), "no way into the garden");
}

/// The Witch's shed is a 24-tile pocket behind its door (quest_ball.rs2 [oplocu,witchsheddoor]): the shed key opens it
/// from inside, always. Zed and Lux Steel fled the shapeshifter at 0 food, "no path from (0, 2934, 3463) (24 tiles
/// searched)", and died there (2026-11-22). With the key: out through the shed door, then the garden's way out; without
/// it (op1 needs the experiment dead, which the graph can't see) still shut.
#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn witch_shed_leaves_with_the_key() {
    let Some(g) = swarm::webwalk::graph() else { return };
    let mut s = Search::new(g);
    let mut caps = Caps { fragile: false, hp: 48, combat: 40, ..Default::default() };
    assert!(s.render(g, (0, 2934, 3463), &Goal::near(0, 2928, 3456, 3), &caps, &Avoid::default()).is_err(), "no key: shut");
    caps.items.insert(2411, 1);
    let r = s.render(g, (0, 2934, 3463), &Goal::near(0, 2928, 3456, 3), &caps, &Avoid::default()).unwrap_or_else(|e| panic!("out: {e}"));
    let locs: Vec<u16> = r.steps.iter().filter_map(|s| if let Step::Loc { id, .. } = s { Some(*id) } else { None }).collect();
    assert_eq!(locs.first(), Some(&2863), "the shed door first: {:?}", r.steps);
}

#[test]
#[ignore = "whole-map renders: slow in debug; run `cargo test --release -p swarm --test webwalk_routes -- --include-ignored`"]
fn legs_walk_round_the_dark_wizards_tower() {
    // Pip Chandl, 2026-11-23: the planned tiles went round the tower, but the server's BFS for the 48-tile leg to
    // 2928,3331 (same length) ran through 2908,3338 → 2911,3335 and the wizards killed him
    use swarm::webwalk::pathfinder::{walk_tiles, PathFinder};
    let Some(g) = swarm::webwalk::graph() else { eprintln!("SKIPPED: no webwalk data (scripts/gen-webwalk.sh)"); return };
    let mut s = Search::new(g);
    let caps = Caps { fragile: true, ..Default::default() };
    let dv = g.danger.view(&caps);
    let mut pf = PathFinder::new();
    for from in [(2903, 3364), (2902, 3365), (2917, 3357), (2896, 3350)] {
        let r = s.render(g, (0, from.0, from.1), &Goal::near(0, 2969, 3218, 3), &caps, &Avoid::default()).unwrap();
        let mut at = from;
        for st in &r.steps {
            if let Step::Walk { to, .. } = st {
                let wps = pf.move_click(&g.map, 0, at, *to);
                let hit: Vec<_> = walk_tiles(at, &wps).into_iter().filter(|t| dv.spawns(0, t.0, t.1) > 0).collect();
                assert!(hit.is_empty(), "from {from:?} the leg {at:?} → {to:?} walks through the wizards' reach: {hit:?}");
                at = *to;
            } else { break; }
        }
    }
}
