#!/usr/bin/env python3
"""The lore engine's council (docs/LORE-ENGINE.md): the Chronicler (a local LLM in the cluster, infra/k8s/base/
chronicler.yaml) writes a council meeting of the faction leaders, this validates it against the canon, and the swarm
acts it out in game (bots/crates/swarm/src/scene.rs): the leaders walk to the Edgeville bank and speak the lines in
public chat on a shared clock, then go back to work.

  bots/tools/council.py [--tension N] [--dry-run]       generate, validate, stage (writes the scene into every pod)
  bots/tools/council.py --script scene.json [--dry-run] stage a hand-written script (no LLM): {"title", "lines": [{who, say}]}
  bots/tools/council.py --status                         the scene each pod holds, and its SCENE event lines
  bots/tools/council.py --clear                          drop the scene from every pod (the cast goes back to work)

Canon: docs/factions/LORE.md (read from the `factions` branch when this checkout lacks it) and each Faction's
spec.backstory. Chapters may add to the canon but must not contradict it, and every proper noun a line uses must
already be in it (the validator rejects, the model regenerates). Accepted scenes are appended to bots/data/chronicle.jsonl.
Always --context rsarmy.
"""
import argparse, json, os, re, socket, subprocess, sys, time, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
PODS = {"swarm": "swarm-0", "swarm-rc": "swarm-rc-0", "swarm-wood": "swarm-wood-0"}
# the cast: each Faction's spec.leader that has a Bot (Oathbreaker has no account yet, FACTIONS.md slice D). Set in main.
CAST = []
# leaders who stay at their work and speak from where they stand (scene.rs `remote`); set in main
REMOTE = []
# a leader sworn to his work names voices who attend in his stead: the Faction's spec.representatives (user, 2026-11-26:
# Runelord keeps crafting). He weighs in at most once a council, briefly, and only when it matters; a voice repeats his
# word at the council (the RELAY prefix), so his line is short enough for the relay to fit in 80.
RELAY = {"Runelord": "From the altar, Runelord says: "}
REMOTE_MAX_LINES = 1
MIN_LINES = [8]  # a full council; a small ceremony (--only) needs 4
VOICES = {}  # voice -> the leader it speaks for; set in main
# the council stands outside the Edgeville bank, where the Muster was held (LORE.md). Marks checked walkable by webwalk.
VENUE = (3094, 3496)
MARKS = [(3092, 3497), (3094, 3498), (3096, 3497), (3094, 3495), (3092, 3495), (3096, 3495)]
CHRONICLE = os.environ.get("RSARMY_CHRONICLE") or os.path.join(ROOT, "bots", "data", "chronicle.jsonl")  # site_push.py: merge-only push
# WordPack (bots/crates/rs-proto/src/chat.rs CHAR_LOOKUP): anything else becomes a space in game
CHARSET = set(" etaoihnsrdlumwcyfgpbvkxjqz0123456789!?.,:;()-&*\\'@#+=£$%\"[]")
MAX_LEN = 80
# Season 1 (user, 2026-11-26): the existing map only, no augments. The houses push their members to do their content in
# droves, and every house keeps everyone who needs resources supplied. The Wilderness houses are plans, spoken of only.
SEASON = ("SEASON 1. The world is the existing map, with nothing new built. The houses in the Wilderness are still plans "
          "and promises: nobody lives there yet, and no new place may be described as existing. The season is about work "
          "in volume: each house drives its members to do its content in droves (quests, crafting, smithing, cutting, "
          "fighting), and no house lets another go without the resources it needs. The Architect's first edict, which "
          "the council meets under, reads: no one goes without. Every council ends with what each house "
          "will do more of, or what it will supply to whom.")
TENSIONS = [
    "the season's race: which house does the most of its own work before the next council",
    "who goes without: which house is short of what it needs, and who will supply it",
    "the Iron Oath's debt to the Charter",
    "the Greenwardens' refusal to pay the Charter's tithe",
    "the secret of the ninth altar",
    "the Iron Oath's blood feud with Oathbreaker",
    "the Unbanked raiding the Ninth Altar's runners",
]


def sh(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def lore_text():
    p = os.path.join(ROOT, "docs", "factions", "LORE.md")
    if os.path.exists(p):
        t = open(p).read()
    else:
        for ref in ("main", "factions"):
            r = sh(["git", "-C", ROOT, "show", f"{ref}:docs/factions/LORE.md"])
            if r.returncode == 0: t = r.stdout; break
        else: sys.exit("no canon: docs/factions/LORE.md is neither here nor on main or factions")
    # the story parts only: the outfits and the automation plan are plans, not lore
    # (Season 1 sits before "The world so far" in the canon: keep it)
    head = t.split("## Outfits")[0]
    return head[head.index("## Season 1"):].strip() if "## Season 1" in head else head.split("## The world so far", 1)[-1].strip()


def factions():
    r = sh(K + ["get", "factions", "-o", "json"])
    if r.returncode != 0: sys.exit(f"kubectl get factions: {r.stderr.strip()}")
    return json.loads(r.stdout)["items"]


def works():
    """each house's Season 1 Work (the Work CRs): {owner faction: (title, stage words)}. Deliveries are roleplayed as
    construction, with the same crossings as the Architect's threads and docs/factions/WORKS.md: materials arriving,
    foundations at a quarter, the frame at half, fittings at three quarters; at 100% the phase says where it is
    (Paid: being finished, Built: built, Unlocked: open)"""
    r = sh(K + ["get", "works", "-o", "json"])
    if r.returncode != 0: return {}
    out = {}
    for w in json.loads(r.stdout)["items"]:
        st = w.get("status", {})
        try: paid = float(str(st.get("paid", "0")).rstrip("%"))
        except ValueError: paid = 0.0
        phase = st.get("phase", "")
        if paid >= 100:
            stage = {"Unlocked": "built and open", "Built": "built, about to open"}.get(phase, "fully delivered; the builders are finishing it")
        else:
            stage = ("under construction: fittings" if paid >= 75 else "under construction: the frame is up" if paid >= 50
                     else "under construction: foundations laid" if paid >= 25 else "materials arriving" if paid > 0
                     else "open for deliveries, nothing built yet")
        out[w["spec"]["owner"]] = (w["spec"]["title"], f"{stage} ({paid:.0f}% delivered, phase {st.get('phase', '?')})")
    return out


def leader_state(names):
    r = sh(K + ["get", "bots", "-o", "json"])
    out = {}
    for b in json.loads(r.stdout)["items"]:
        a = b["spec"].get("account")
        if a in names:
            st = b.get("status", {})
            out[a] = {"job": st.get("job") or b["spec"].get("job"), "hp": st.get("hp"), "position": st.get("position"),
                      "owner": st.get("owner"), "state": st.get("state")}
    return out


def known_words(lore, facs):
    text = lore + " " + json.dumps([f["spec"] for f in facs])
    words = set(re.findall(r"[A-Z][a-zA-Z']+", text))
    # plain words that open sentences or are capitalised in ordinary speech
    words |= {"I", "I'm", "I'll", "I've", "I'd", "We", "You", "He", "She", "It", "They", "The", "A", "An", "No", "Yes",
              "And", "But", "Or", "If", "So", "Then", "Our", "My", "Your", "His", "Her", "Their", "This", "That", "What",
              "Who", "Why", "How", "When", "Where", "Let", "Not", "Every", "Each", "All", "One", "Two", "Three", "Here",
              "There", "Now", "Then", "Enough", "Agreed", "Aye", "Well", "Good", "Very", "Still", "Even", "Ask", "Tell",
              "Bring", "Take", "Give", "Hear", "Hold", "Swear", "Sworn", "None", "Nothing", "Never", "Always", "Fine",
              "Speak", "Done", "Until", "Lady", "Sir", "Council", "Chronicler", "Edgeville", "Wilderness", "North", "South"}
    return words


def norm(s):
    s = s.replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    return s.replace("—", " - ").replace("–", "-").replace("…", "...").strip()


def validate(scene, known):
    """errors for a candidate scene (empty: accepted). Never trims: a bad script is regenerated."""
    errs = []
    lines = scene.get("lines")
    if not isinstance(lines, list) or not (MIN_LINES[0] <= len(lines) <= 16): return [f"need {MIN_LINES[0]}-16 lines, got {len(lines) if isinstance(lines, list) else 'none'}"]
    for who in CAST:
        n = sum(1 for l in lines if l.get("who") == who)
        need = 1 if who in VOICES else 2
        if n < need: errs.append(f"{who} speaks {n} times; " + ("each voice speaks at least once" if who in VOICES else "every leader speaks at least twice"))
    for who in REMOTE:
        said = [norm(l.get("say", "")) for l in lines if l.get("who") == who]
        if len(said) > REMOTE_MAX_LINES: errs.append(f"{who} weighs in {len(said)} times; at most {REMOTE_MAX_LINES}, and only when it really matters")
        lim = MAX_LEN - len(RELAY.get(who, ""))
        for t in said:
            if len(t) > lim: errs.append(f"{who}'s word is {len(t)} chars; at most {lim}, so his voice can repeat it at the council: {t!r}")
    for i, l in enumerate(lines):
        who, say = l.get("who"), norm(l.get("say", ""))
        if who not in CAST and who not in REMOTE: errs.append(f"line {i}: speaker {who!r} is not at the council ({', '.join(CAST + REMOTE)})")
        if not say: errs.append(f"line {i}: empty"); continue
        # a whole sentence per line: the 80-character cap made the model split one across lines and speakers
        if say[-1] not in ".!?": errs.append(f"line {i}: ends mid-sentence (end each line with . ! or ?): {say!r}")
        if not (say[0].isupper() or say[0].isdigit()): errs.append(f"line {i}: starts mid-sentence (each line is a whole thought): {say!r}")
        if len(say) > MAX_LEN: errs.append(f"line {i}: {len(say)} chars, the limit is {MAX_LEN}: {say!r}")
        bad = sorted({c for c in say.lower() if c not in CHARSET})
        if bad: errs.append(f"line {i}: characters chat can't show {bad}: {say!r}")
        # proper nouns: capitalised words not at a sentence start must be in the canon
        for m in re.finditer(r"(?<![.!?]\s)(?<!^)\b([A-Z][a-zA-Z']+)", say):
            if m.start() == 0: continue
            w = m.group(1).rstrip("'s") if m.group(1).endswith("'s") else m.group(1)
            if w not in known and m.group(1) not in known: errs.append(f"line {i}: unknown name {m.group(1)!r} (not in the canon)")
    return errs


def schema():
    return {
        "type": "object",
        "properties": {
            "title": {"type": "string", "maxLength": 60},
            "prose": {"type": "string", "maxLength": 600},
            "lines": {"type": "array", "minItems": 8, "maxItems": 16, "items": {
                "type": "object",
                "properties": {"who": {"type": "string", "enum": list(CAST) + list(REMOTE)}, "say": {"type": "string", "maxLength": MAX_LEN}},
                "required": ["who", "say"]}},
        },
        "required": ["title", "prose", "lines"],
    }


def prompt(lore, facs, state, tension, absent):
    houses = []
    wk = works()
    for f in facs:
        s, st = f["spec"], f.get("status", {})
        houses.append(f"- {s.get('title')} (leader {s.get('leader')}, seat {s.get('seat')}, planned Season 2 house {s.get('house')}): "
                      f"creed \"{s.get('creed')}\", motto \"{s.get('motto')}\"; members {st.get('members', 0)}, online {st.get('online', 0)}, "
                      # its Season 1 work, as far as the deliveries have built it (the Work CR); never promise a date
                      + (f"Season 1 work: {wk[f['metadata']['name']][0]}, {wk[f['metadata']['name']][1]}; " if f["metadata"]["name"] in wk
                         else f"Season 1 work won in the world's vote (coming, not built): {s['season1'].replace('-', ' ')}; "
                         if s.get("season1") and s["season1"] != "pending" else "")
                      + f"by job {json.dumps(st.get('byJob', {}))}")
    now = "\n".join(f"- {n}: job {v['job']}, hp {v['hp']}, doing {v['state']}" for n, v in state.items() if n in CAST)
    sys_msg = (SEASON + "\n\nYou are the Chronicler of a RuneScape world. You write short council scenes that the faction leaders act "
               "out in public chat. Stay inside the canon below: add to it, never contradict it, and use no person, place "
               "or thing it doesn't name. Plain spoken lines, in character. Each line is ONE complete short sentence or two, "
               "under 80 characters, ending in . ! or ?, never continued on the next line. No emoji, no stage directions, "
               "no quotation marks inside a line. Speak like people at a table, not like a press release: concrete "
               "things (logs, runes, bars, kits, food, quests, the dead), not words like productive or efficiency.\n\nCANON\n" + lore)
    user = (f"The Architect has called the first council since the Muster, outside the Edgeville bank where the Muster was "
            f"held. Present: {', '.join(CAST)}. Not there: {', '.join(absent)} (their names may be spoken, they say nothing). Use only the present leaders as speakers; what the canon says of a house's leader applies to whoever leads it now.\n\n"
            + "".join(f"{l} is sworn to his work and does not attend: {', '.join(r for r, ll in VOICES.items() if ll == l)} speak for him as his voices. "
                      f"{l} may weigh in ONCE at most, in under {MAX_LEN - len(RELAY.get(l, ''))} characters, from where he works, and only if it really "
                      f"matters (a decision only he can make, or a word that changes the council). Most councils he says nothing.\n\n" for l in REMOTE)
            + "The houses today:\n" + "\n".join(houses) + f"\n\nThe leaders right now:\n{now}\n\n"
            f"The council's matter: {tension}. Write 10 to 14 lines. Every leader speaks at least twice, each in their own "
            f"voice from the canon. Open with why they are here, argue, and end on a decision or a threat that can become "
            f"the next chapter. Also give a title and 2-3 sentences of prose for the chronicle. Reply with JSON only.")
    return [{"role": "system", "content": sys_msg}, {"role": "user", "content": user}]


class PortForward:
    def __enter__(self):
        s = socket.socket(); s.bind(("127.0.0.1", 0)); self.port = s.getsockname()[1]; s.close()
        self.p = subprocess.Popen(K + ["port-forward", "svc/chronicler", f"{self.port}:8080"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(50):
            try: socket.create_connection(("127.0.0.1", self.port), 0.2).close(); return self
            except OSError: time.sleep(0.2)
        sys.exit("port-forward to svc/chronicler failed (is the chronicler pod ready?)")
    def __exit__(self, *a): self.p.terminate()


def generate(msgs, port):
    body = {"messages": msgs, "temperature": 0.8, "max_tokens": 1200,
            "response_format": {"type": "json_schema", "json_schema": {"name": "scene", "schema": schema()}}}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/v1/chat/completions", json.dumps(body).encode(), {"Content-Type": "application/json"})
    t0 = time.time()
    r = json.load(urllib.request.urlopen(req, timeout=900))
    dt = time.time() - t0
    txt = r["choices"][0]["message"]["content"]
    u = r.get("usage", {})
    print(f"  chronicler: {dt:.0f} s, {u.get('prompt_tokens')} prompt + {u.get('completion_tokens')} completion tokens", flush=True)
    return json.loads(txt), dt, u


def eta_ticks(pos):
    """webwalk's ETA (ticks) from a Bot status position to the venue; None when it can't render"""
    if not pos: return None
    base = ROOT.split("/.claude/worktrees/")[0]
    ww = os.path.join(base, "bots", "target", "release", "webwalk")
    if not os.path.exists(ww): return None
    x, z, lvl = pos
    # webwalk renders from the real tile (upstairs and the dungeons it knows); no path → that leader is away
    r = sh([ww, "route", f"{lvl},{x},{z}", f"0,{VENUE[0]},{VENUE[1]},2"], cwd=base, timeout=120)
    m = re.search(r"ETA (\d+) ticks", r.stdout)
    return int(m.group(1)) if m else None


def timeline(lines):
    """offsets in seconds from start_at: a pause for reading, longer for longer lines. A remote leader's word is said where
    he stands, then a voice repeats it at the council 5 s later (the voices take turns)."""
    at, out, turn = 0, [], {}
    for l in lines:
        say = norm(l["say"])
        out.append({"who": l["who"], "at": at, "say": say})
        if l["who"] in REMOTE:
            voices = [v for v, ll in VOICES.items() if ll == l["who"] and v in CAST]
            if voices:
                v = voices[turn.get(l["who"], 0) % len(voices)]; turn[l["who"]] = turn.get(l["who"], 0) + 1
                at += 5
                out.append({"who": v, "at": at, "say": RELAY.get(l["who"], f"{l['who']} says: ") + say})
        at += max(5, 3 + len(say) // 14)
    return out, at


def pods_set(scene):
    for sts, pod in PODS.items():
        r = sh(["bash", os.path.join(ROOT, "scripts", "swarm.sh"), "ctl", json.dumps({"scene": None})], env={**os.environ, "SWARM": sts})
        if r.returncode != 0: sys.exit(f"{sts}: ctl failed: {r.stderr.strip()}")
        if scene is not None:
            r = sh(["bash", os.path.join(ROOT, "scripts", "swarm.sh"), "ctl", json.dumps({"scene": scene})], env={**os.environ, "SWARM": sts})
            if r.returncode != 0: sys.exit(f"{sts}: ctl failed: {r.stderr.strip()}")
        print(f"  {sts}: {'scene ' + scene['id'] if scene else 'scene cleared'}")


def status():
    for sts, pod in PODS.items():
        r = sh(K + ["exec", pod, "-c", "rcarmy", "--", "python3", "-c",
                    "import json; d=json.load(open('/app/.tui/rcarmy-control.json')); s=d.get('scene'); print(json.dumps({'id': s['id'], 'start_at': s['start_at'], 'end_at': s['end_at']}) if s else 'none')"])
        print(f"{sts}: {r.stdout.strip() or r.stderr.strip()}")
        r = sh(K + ["logs", pod, "-c", "rcarmy", "--since=30m"])
        for l in [l for l in r.stdout.splitlines() if "SCENE" in l][-12:]: print("   ", l[-220:])


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--tension", type=int, help="1-7: which standing tension the council argues (default: next in turn)")
    ap.add_argument("--script", help="a hand-written scene JSON instead of the LLM")
    ap.add_argument("--dry-run", action="store_true", help="print the staged scene, don't write it to the pods")
    ap.add_argument("--tries", type=int, default=4)
    ap.add_argument("--lead", type=int, default=0, help="seconds from now to the first line (default: slowest ETA + 90 s)")
    ap.add_argument("--only", help="comma-separated: stage only these of the cast (a small ceremony; remote voices stay remote)")
    ap.add_argument("--status", action="store_true"); ap.add_argument("--clear", action="store_true")
    a = ap.parse_args()
    if a.status: return status()
    if a.clear: return pods_set(None)

    lore, facs = lore_text(), factions()
    known = known_words(lore, facs)
    leaders = [f["spec"].get("leader") for f in facs if f["spec"].get("leader")]
    reps = {f["spec"]["leader"]: f["spec"].get("representatives") or []
            for f in facs if f["spec"].get("leader")}
    state = leader_state(leaders + [v for vs in reps.values() for v in vs])
    absent = [n for n in leaders if n not in state]
    REMOTE[:] = [n for n in leaders if n in state and reps.get(n) and any(v in state for v in reps[n])]
    VOICES.clear(); VOICES.update({v: l for l in REMOTE for v in reps[l] if v in state})
    CAST[:] = [n for n in leaders if n in state and n not in REMOTE] + list(VOICES)
    if REMOTE: print(f"remote (keep working, may weigh in once): {', '.join(REMOTE)}; their voices: {', '.join(VOICES)}")
    print(f"cast: {', '.join(CAST)}" + (f" (no Bot, not present: {', '.join(absent)})" if absent else ""))
    etas = {n: eta_ticks(state[n]["position"]) for n in CAST}
    away = [n for n in CAST if etas[n] is None]
    if away:
        print(f"away (no way to the bank from where they are now, e.g. a dungeon): " + ", ".join(f"{n} at {state[n]['position']}" for n in away))
        CAST[:] = [n for n in CAST if n not in away]
    absent += away
    if a.only:
        MIN_LINES[0] = 4
        keep =[n.strip() for n in a.only.split(",")]
        CAST[:] = [n for n in CAST if n in keep]
        REMOTE[:] = [n for n in REMOTE if n in keep or any(v in keep for v, l in VOICES.items() if l == n)]
    # the people present are canon by being there: their names may be spoken
    known |= {w for n in CAST + REMOTE + absent for w in n.split()}
    if len(CAST) < 2: sys.exit("fewer than two leaders can attend")
    if len(CAST) > len(MARKS): sys.exit("more leaders than marks")
    chapter = sum(1 for _ in open(CHRONICLE)) + 1 if os.path.exists(CHRONICLE) else 1
    tension = TENSIONS[(a.tension - 1) if a.tension else (chapter - 1) % len(TENSIONS)]
    gen = {"model": "script", "seconds": 0, "tries": 0}
    if a.script:
        scene = json.load(open(a.script))
        errs = validate(scene, known)
        if errs: sys.exit("script rejected:\n  " + "\n  ".join(errs))
    else:
        print(f"chapter {chapter}: the council on {tension}", flush=True)
        msgs = prompt(lore, facs, state, tension, absent)
        with PortForward() as pf:
            for t in range(1, a.tries + 1):
                scene, dt, usage = generate(msgs, pf.port)
                gen = {"model": "qwen2.5-7b-instruct-q4_k_m", "seconds": round(dt), "tries": t, "usage": usage}
                errs = validate(scene, known)
                if not errs: break
                print(f"  try {t} rejected: " + "; ".join(errs[:6]), flush=True)
                msgs = msgs[:2] + [{"role": "assistant", "content": json.dumps(scene)},
                                   {"role": "user", "content": "Rejected by the validator:\n- " + "\n- ".join(errs) + "\nWrite the whole scene again, fixed. JSON only."}]
            else:
                sys.exit(f"no valid scene in {a.tries} tries")

    slowest = max((e for e in etas.values() if e is not None), default=300) * 0.6
    lead = a.lead or int(slowest + 90)
    lines, span = timeline(scene["lines"])
    now = int(time.time())
    staged = {"id": f"council-{chapter}-{now}", "gather_at": now, "start_at": now + lead, "end_at": now + lead + span + 25,
              "cast": {n: list(MARKS[i]) for i, n in enumerate(CAST)}, "lines": lines, "remote": list(REMOTE)}
    print(f"\n== {scene.get('title', 'Council')} ==\n{scene.get('prose', '')}\n")
    for l in lines: print(f"  +{l['at']:>3}s  {l['who']:>10}: {l['say']}")
    print(f"\nETA to the bank (ticks): {etas}; first line in {lead} s "
          f"({time.strftime('%H:%M:%S', time.localtime(staged['start_at']))}), over at {time.strftime('%H:%M:%S', time.localtime(staged['end_at']))}")
    if a.dry_run: return
    pods_set(staged)
    with open(CHRONICLE, "a") as f:
        f.write(json.dumps({"chapter": chapter, "id": staged["id"], "at": time.strftime("%Y-%m-%dT%H:%M:%S%z"), "tension": tension,
                            "title": scene.get("title"), "prose": scene.get("prose"), "lines": lines, "gen": gen}) + "\n")
    print(f"appended chapter {chapter} to {os.path.relpath(CHRONICLE, ROOT)}; watch: bots/tools/council.py --status")
    try:   # the site's Chronicle (bots/tools/site_push.py); the cron push catches up if this fails
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import site_push
        site_push.push_chronicle()
    except BaseException as e:
        print(f"chronicle push to the site failed ({e}); bots/tools/site_push.py chronicle retries", file=sys.stderr)


if __name__ == "__main__":
    main()
