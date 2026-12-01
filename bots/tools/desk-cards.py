#!/usr/bin/env python3
"""Desk cards on the Muster Board: a "Desks" board with one sticky thread per trade desk; the thread's pinned card shows
the current operator and live performance. Generated from data (desk-stats.py), no LLM. The board is a VIEW: bots never
read it.

  bots/tools/desk-cards.py [--dry-run] [--state PATH] [--stats-file PATH]

Per run: desk-stats.py --json in every swarm pod (podrun), ensure the board `desks` exists, ensure the sticky thread
`desk-<pod>-<desk>` per desk, write each card (POST /board/api/card), and when a desk's operator changed since the last
run append a post "<new> takes over from <old>". State: ~/.local/state/rsarmy/desk-cards.json (in-cluster the ops-state
PVC): {"operators": {thread: operator}, "cards": {thread: sha1 of the last card written}}.

Keys (bots/tools/board.py): the poster key makes threads, posts and cards. Creating the BOARD goes through the `import`
route, which is architect-key only (~/.config/rsarmy/architect-token, in the Secret ops-keys); it runs once, only when
the board is missing. --dry-run only GETs the board state and prints the cards.
"""
import argparse, hashlib, json, os, subprocess, sys, re
from datetime import datetime, timezone

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import board  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))
STATE = os.path.join(board.STATE_DIR, "desk-cards.json")
BOARD_ID = "desks"
BOARD_DOC = {"order": 6, "name": "The Desks", "blurb": "One thread per trade desk. The pinned card is the desk's live record: who runs it and how it is doing."}
AUTHOR = "The Chronicler"


def pod_short(header):
    """swarm-rc-0 -> rc; swarm-0 -> swarm"""
    p = re.sub(r"-0$", "", header.strip())
    return re.sub(r"^swarm-", "", p) or p


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:40] or "x"


def thread_id(pod, desk):
    return f"desk-{slug(pod)}-{slug(desk)}"


def parse_stats(text):
    """desk-stats --json output, one `===== <pod>` section per pod (podrun) or a bare document -> {pod: {desk: stats}}"""
    out, cur = {}, None
    for l in text.splitlines():
        if l.startswith("====="):
            m = re.fullmatch(r"=+ (\S+)", l.strip())  # "===== swarm-rc-0"; the trailer "===== swarm-rc-0: 3 s" is skipped
            if m: cur = m.group(1)
        elif l.startswith("{"):
            try: doc = json.loads(l)
            except ValueError: continue
            out[pod_short(cur or doc.get("pod") or "pod")] = doc.get("desks", {})
    return out


def fmt(w):
    """`212 trades · 99.1% ok · median 7t (confirm slowest) · queue 3`"""
    if not w or not w.get("n"): return "no trades"
    s = f"{w['n']} trades · {w['ok_pct']:g}% ok"
    if w.get("total_median") is not None:
        s += f" · median {w['total_median']:g}t" + (f" ({w['slowest_phase']} slowest)" if w.get("slowest_phase") else "")
    if w.get("queue_median") is not None: s += f" · queue {w['queue_median']:g}"
    return s


def fails(w):
    return " · ".join(f"{k} {v}" for k, v in (w or {}).get("failures", {}).items()) or "none"


def card_text(pod, desk, d):
    op = d.get("operator", "?")
    mine = d.get("operators", {}).get(op, {})
    lines = [f"[b]{desk}[/b] · pod {pod}", f"Operator: [b]{op}[/b]",
             f"1 h: {fmt(d['1h'])}", f"24 h: {fmt(d['24h'])}",
             f"Rate: {d['1h']['trades_per_h']:g}/h now ({d['1h']['items_per_h']:g} items/h), {d['24h']['trades_per_h']:g}/h over 24 h"
             + (f" · p90 {d['24h']['total_p90']:g}t" if d["24h"].get("total_p90") is not None else ""),
             f"Failures: 1 h {fails(d['1h'])}; 24 h {fails(d['24h'])}"]
    if len(d.get("operators", {})) > 1 and mine:
        lines.append(f"[i]{op} alone, 24 h: {fmt(mine.get('24h'))}[/i]")
        others = [f"{o}: {fmt(x['24h'])}" for o, x in d["operators"].items() if o != op]
        lines.append("[i]Earlier operators, 24 h: " + " | ".join(others) + "[/i]")
    return "\n".join(lines)


def operator_change(state, tid, op):
    """(old, new) when this desk's operator differs from the last run's; None on the first sight of a desk"""
    old = state.get("operators", {}).get(tid)
    return (old, op) if old and old != op else None


def plan(stats, state):
    """[{thread, pod, desk, title, card, change}] for every desk with trades in the window"""
    out = []
    for pod, desks in sorted(stats.items()):
        for desk, d in sorted(desks.items()):
            tid = thread_id(pod, desk)
            out.append({"thread": tid, "pod": pod, "desk": desk, "title": f"{desk} ({pod})", "card": card_text(pod, desk, d),
                        "operator": d.get("operator", "?"), "change": operator_change(state, tid, d.get("operator", "?"))})
    return out


def load_state(path):
    try: return json.load(open(path))
    except (OSError, ValueError): return {}


def save_state(path, st):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    json.dump(st, open(tmp, "w"), indent=1); os.replace(tmp, path)


def collect(stats_file=None):
    if stats_file: return parse_stats(open(stats_file).read())
    r = subprocess.run([sys.executable, os.path.join(HERE, "desk-stats.py"), "--json"], capture_output=True, text=True, timeout=600)
    if r.returncode != 0 and not r.stdout: sys.exit(f"desk-stats failed: {r.stderr.strip()[:300]}")
    return parse_stats(r.stdout)


def apply(items, bstate, state, api=None):
    """write the plan to the board; returns the new state. `api` is board.api (swapped in tests)."""
    api = api or board.api
    if BOARD_ID not in {b["id"] for b in bstate["boards"]}:
        api("import", {"docs": [{"col": "boards", "id": BOARD_ID, "data": BOARD_DOC}]})  # architect key
    have = {t["id"] for t in bstate["threads"]}
    st = {"operators": dict(state.get("operators", {})), "cards": dict(state.get("cards", {}))}
    for it in items:
        tid = it["thread"]
        if tid not in have:
            api("thread", {"id": tid, "board": BOARD_ID, "title": it["title"], "author": AUTHOR, "sticky": True, "tag": "Desk",
                           "body": f"The record of the {it['desk']} desk on pod {it['pod']}. The card above is rewritten every ten minutes."})
            have.add(tid)
        if it["change"]:
            api("post", {"thread": tid, "author": AUTHOR, "body": f"{it['change'][1]} takes over from {it['change'][0]}."})
        sha = hashlib.sha1(it["card"].encode()).hexdigest()
        if st["cards"].get(tid) != sha or it["change"]:
            api("card", {"thread": tid, "body": it["card"]}); st["cards"][tid] = sha
        st["operators"][tid] = it["operator"]
    return st


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dry-run", action="store_true"); ap.add_argument("--state", default=STATE); ap.add_argument("--stats-file", help="a saved desk-stats --json output")
    a = ap.parse_args()
    items = plan(collect(a.stats_file), load_state(a.state))
    if a.dry_run:
        try: bs = board.state()
        except Exception as e: bs = None; print(f"(board state unavailable: {e})")
        if bs is not None:
            print(f"board: {'has' if BOARD_ID in {b['id'] for b in bs['boards']} else 'LACKS'} '{BOARD_ID}'; "
                  f"{sum(1 for i in items if i['thread'] not in {t['id'] for t in bs['threads']})} new threads")
        for it in items:
            print(f"--- {it['thread']}" + (f"  [post: {it['change'][1]} takes over from {it['change'][0]}]" if it["change"] else ""))
            print(it["card"])
        return
    if not items: print("no desk trades in any pod"); return
    st = apply(items, board.state(), load_state(a.state))
    save_state(a.state, st)
    print(f"{datetime.now(timezone.utc):%Y-%m-%dT%H:%MZ}: {len(items)} desk cards, {sum(1 for i in items if i['change'])} operator changes")


if __name__ == "__main__":
    main()
