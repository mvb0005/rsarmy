//! Varps a bot knows but the server never transmits, kept per account in `.tui/known-varps.json` (survives relogs,
//! reloads and restarts). rcarmy writes them into the World every think, so web walking's `Caps::meets` sees them like a
//! transmitted varp. Today: `elenaquest` (165) = 30 once a courier has read Plague City's scroll, the gate on Ardougne
//! Teleport (teleport.rs2: `%elenaquest < ^elena_complete_read_scroll`).

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use crate::world::World;

const FILE: &str = ".tui/known-varps.json";

static K: LazyLock<Mutex<HashMap<String, HashMap<u16, i32>>>> = LazyLock::new(|| {
    Mutex::new(std::fs::read_to_string(FILE).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
});

/// `name` now knows `varp` = `value` (saved at once)
pub fn set(name: &str, varp: u16, value: i32) {
    let mut k = K.lock().unwrap();
    if k.get(name).and_then(|m| m.get(&varp)) == Some(&value) { return; }
    k.entry(name.to_string()).or_default().insert(varp, value);
    if let Ok(s) = serde_json::to_string(&*k) { let _ = std::fs::write(FILE, s); }
}

pub fn get(name: &str, varp: u16) -> Option<i32> { K.lock().unwrap().get(name).and_then(|m| m.get(&varp)).copied() }

/// into this bot's World (every think: a cheap lookup)
pub fn apply(name: &str, w: &mut World) {
    if let Some(m) = K.lock().unwrap().get(name) { for (v, x) in m { w.varps.insert(*v, *x); } }
}
