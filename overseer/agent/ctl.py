#!/usr/bin/env python3
"""Constrained control tool for the overseer agent: the only way it changes the bot army.

Writes .tui/rcarmy-control.json atomically (the swarm polls it). Only these actions exist:
  pause <bot name>          log a bot out and keep it out
  resume <bot name>         undo pause
  relog <bot name>          pause, wait 15 s, resume (frees a stuck session, e.g. a frozen duel)
  runners <n>               active runner count
  duel_mode duel|guards     what the combat family does
  duelists <n>              combat family size (max 20)
  show                      print the control file
Hot reload is `scripts/rcarmy.sh reload` (never stop/start).
"""
import json, os, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
CTL = os.path.join(ROOT, ".tui", "rcarmy-control.json")
STATUS = os.path.join(ROOT, ".tui", "rcarmy.json")


def load():
    try:
        with open(CTL) as f:
            return json.load(f)
    except (OSError, ValueError):
        return {}


def save(d):
    tmp = CTL + ".tmp"
    with open(tmp, "w") as f:
        json.dump(d, f, indent=2)
    os.replace(tmp, CTL)


def known_bot(name):
    try:
        with open(STATUS) as f:
            bots = json.load(f).get("bots", [])
        return any(b.get("name") == name for b in bots)
    except (OSError, ValueError):
        return False


def main(argv):
    if len(argv) < 1:
        print(__doc__); return 2
    cmd, args = argv[0], argv[1:]
    d = load()
    paused = set(d.get("paused") or [])
    if cmd == "show":
        print(json.dumps(d, indent=2)); return 0
    if cmd in ("pause", "resume", "relog"):
        name = " ".join(args)
        if not known_bot(name):
            print(f"unknown bot: {name!r}"); return 2
        if name == "Runelord":
            print("refused: never pause or relog the crafter (Runelord) from here; ask the user"); return 2
        if cmd == "pause": paused.add(name)
        elif cmd == "resume": paused.discard(name)
        else:
            paused.add(name); d["paused"] = sorted(paused); save(d)
            print(f"relog {name}: paused; waiting 15 s"); time.sleep(15)
            d = load(); paused = set(d.get("paused") or []); paused.discard(name)
        d["paused"] = sorted(paused)
        if not d["paused"]: d.pop("paused")
        save(d); print(f"{cmd} {name}: ok"); return 0
    if cmd == "runners" and args and args[0].isdigit():
        n = int(args[0])
        if not 0 <= n <= 200: print("runners must be 0..200"); return 2
        d["runners"] = n; save(d); print(f"runners → {n}"); return 0
    if cmd == "duelists" and args and args[0].isdigit():
        d["duelists"] = min(int(args[0]), 20); save(d); print(f"duelists → {d['duelists']}"); return 0
    if cmd == "duel_mode" and args and args[0] in ("duel", "guards"):
        d["duel_mode"] = args[0]; save(d); print(f"duel_mode → {args[0]}"); return 0
    print(__doc__); return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
