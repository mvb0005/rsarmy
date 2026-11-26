//! Render a trip and print it (the same renderer the bots use).
//!   webwalk route <level,x,z> <level,x,z[,r]> [--coins N] [--sturdy | --hp N [--combat N] [--food HEAL]] [--item OBJ:N] [--worn OBJ] [--level STAT:N] [--varp ID:V]
use std::collections::HashMap;
use swarm::webwalk::{eta, graph::{Caps, STATS}, render::{Avoid, Goal, Search}};

fn p3(s: &str) -> anyhow::Result<(u8, i32, i32, i32)> {
    let v: Vec<i32> = s.split(',').map(|x| x.trim().parse()).collect::<Result<_, _>>()?;
    anyhow::ensure!(v.len() >= 3, "want level,x,z[,r]: {s}");
    Ok((v[0] as u8, v[1], v[2], *v.get(3).unwrap_or(&0)))
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(a.len() >= 3 && a[0] == "route", "usage: webwalk route <level,x,z> <level,x,z[,r]> [--coins N] [--sturdy | --hp N [--combat N] [--food HEAL]] [--item OBJ:N] [--level STAT:N] [--varp ID:V]");
    let (fl, fx, fz, _) = p3(&a[1])?;
    let (tl, tx, tz, r) = p3(&a[2])?;
    let mut caps = Caps { fragile: true, ..Default::default() };
    let mut i = 3;
    while i < a.len() {
        let kv = |s: &str| -> (String, i64) { let (k, v) = s.split_once(':').unwrap_or((s, "1")); (k.to_string(), v.parse().unwrap_or(1)) };
        match a[i].as_str() {
            "--coins" => { caps.coins = a[i + 1].parse()?; caps.items.insert(995, caps.coins); i += 2; }
            "--sturdy" => { caps.fragile = false; caps.hp = 0; i += 1; }
            // a bot with these base levels: fragile under FRAGILE_HP, else level-relative danger
            "--hp" => { caps.hp = a[i + 1].parse()?; caps.fragile = caps.hp < swarm::webwalk::graph::FRAGILE_HP; i += 2; }
            "--combat" => { caps.combat = a[i + 1].parse()?; i += 2; }
            // hitpoints its food heals in all (a sturdy bot's risk budget grows with it)
            "--food" => { caps.food = a[i + 1].parse()?; i += 2; }
            "--item" => { let (k, v) = kv(&a[i + 1]); caps.items.insert(k.parse()?, v as u32); i += 2; }
            "--worn" => { caps.worn.push(a[i + 1].parse()?); i += 2; }
            "--level" => { let (k, v) = kv(&a[i + 1]); let s = STATS.iter().position(|x| *x == k).ok_or_else(|| anyhow::anyhow!("stat {k}"))? as u8; caps.levels.insert(s, v as u8); i += 2; }
            "--varp" => { let (k, v) = kv(&a[i + 1]); caps.varps.insert(k.parse()?, v as i32); i += 2; }
            x => anyhow::bail!("unknown arg {x}"),
        }
    }
    let g = swarm::webwalk::graph().ok_or_else(|| anyhow::anyhow!("no graph"))?;
    let t0 = std::time::Instant::now();
    let mut s = Search::new(g);
    eprintln!("search state {:.0} MB in {} ms", g.map.nodes() as f64 * 12.0 / 1e6, t0.elapsed().as_millis());
    let goal = Goal::near(tl, tx, tz, r);
    match s.render(g, (fl, fx, fz), &goal, &caps, &Avoid::default()) {
        Ok(rd) => {
            let mut m = eta::Mover { energy: 10000, agility: 1, weight_kg: 0, running: true };
            let (per, total) = eta::eta(&rd.steps, &mut m);
            for (st, t) in rd.steps.iter().zip(&per) { println!("  {:>4}t  {}", t, st.label()); }
            println!("{} tiles, {} doors, {} steps, risk {}, coins {}, cost {:.0} ticks-equiv; ETA {} ticks ({:.0} s) from full energy; rendered in {} ms",
                rd.tiles, rd.doors, rd.steps.len(), rd.risk, rd.coins, rd.cost as f64 / 1000.0, total, total as f64 * 0.6, rd.ms);
        }
        Err(e) => println!("FAIL: {e}"),
    }
    let _ = HashMap::<u8, u8>::new();
    Ok(())
}
