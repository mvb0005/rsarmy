#!/usr/bin/env python3
"""Query rcarmy history with SQL.

rcarmy appends `.tui/metrics/{events,snap}-YYYYMMDD.jsonl` (bots/crates/swarm/src/metrics.rs). This tool ingests new
lines incrementally into `.tui/metrics/metrics.db` (SQLite) and runs a canned query or raw SQL.

  scripts/q                      list canned queries
  scripts/q sites [min=30]       per job/site: bots, nodes, xp/h per bot, idle bots, fails/h
  scripts/q jobs [min=30]        per job: bots, xp/h
  scripts/q idle [min=30]        bots that gained no xp in the window (fleet) / delivered nothing (army), not counting
                                 desk owners or bots waiting in a trade line ("at the desk") / trading
  scripts/q deaths [min=60]      deaths by site and nearest npc
  scripts/q events [min=60]      event counts by kind
  scripts/q bot <name> [min=60]  one bot's snapshots and events
  scripts/q runelord [min=60]    crafter xp/h, trade cycle, queue, essence flow
  scripts/q sql "<SELECT ...>"   anything else

Tables
  snap(t, src, name, job, site, region, state, online, x, y, wc, fish, mine, xp_wc, xp_fish, xp_mine, fails, err,
       ess_delivered, trips, inv, raw, cook, thieve, xp_cook, xp_thieve, smith, xp_smith)        src = 'army' | 'fleet'; one row per bot per minute
       (raw is the whole status row: json_extract(raw, '$.hp') = [current, max], '$.poisoned', '$.poison_due' since 2026-11-22)
  main(t, xp, runes, crafts, mined_total, used_total, queue, raw)    one row per minute
  events(t, bot, kind, msg)                    every rcarmy event line; kind is derived (see KINDS)
  sites(name, kind, nodes, cap)                from bots/data/fleet-sites.json
Views
  rate(t, src, name, job, site, dt, dxp, dxp_cook, dxp_thieve, dxp_smith, dxp_fish, dfails, dess)   per-bot deltas between consecutive snapshots
"""
import glob, json, os, re, sqlite3, sys, time

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DIR = os.path.join(ROOT, ".tui", "metrics")
DB = os.path.join(DIR, "metrics.db")

KINDS = [  # (kind, regex on the message) — first match wins
    ("death", r"DIED"), ("job", r"job →|→ (Woodcutter|Fisher|Digger|Miner|BankFerry|Runner)"),
    ("relog", r"relog"), ("retire", r"retir"), ("stuck", r"stuck|stranded"), ("kit", r"desk:|kit"),
    ("quest", r"quest stage|Doric"), ("control", r"^control:"), ("trade", r"trade"), ("talisman", r"talisman"),
    ("event_npc", r"random event|event npc"), ("reload", r"hot reload|army up"), ("retool", r"retool|buy"),
    ("fail", r"fail|timed out|can't|cannot"),
]
NAME = re.compile(r"^([A-Z][\w']*(?: [A-Z][\w']*)?): ")

SCHEMA = """
CREATE TABLE IF NOT EXISTS ingest(file TEXT PRIMARY KEY, pos INTEGER);
CREATE TABLE IF NOT EXISTS snap(t INT, src TEXT, name TEXT, job TEXT, site TEXT, region TEXT, state TEXT, online INT,
  x INT, y INT, wc INT, fish INT, mine INT, xp_wc INT, xp_fish INT, xp_mine INT, fails INT, err TEXT,
  ess_delivered INT, trips INT, inv TEXT, raw TEXT, cook INT, thieve INT, xp_cook INT, xp_thieve INT, smith INT, xp_smith INT);
CREATE INDEX IF NOT EXISTS snap_t ON snap(t); CREATE INDEX IF NOT EXISTS snap_n ON snap(name, t);
CREATE TABLE IF NOT EXISTS main(t INT, xp INT, runes INT, crafts INT, mined_total INT, used_total INT, queue INT, raw TEXT);
CREATE TABLE IF NOT EXISTS events(t INT, bot TEXT, kind TEXT, msg TEXT);
CREATE INDEX IF NOT EXISTS ev_t ON events(t);
CREATE TABLE IF NOT EXISTS sites(name TEXT PRIMARY KEY, kind TEXT, nodes INT, cap INT);
CREATE VIEW IF NOT EXISTS rate AS
  SELECT t, src, name, job, site, t - LAG(t) OVER w AS dt,
    (xp_wc + xp_fish + xp_mine + COALESCE(xp_cook, 0) + COALESCE(xp_thieve, 0)) - LAG(xp_wc + xp_fish + xp_mine + COALESCE(xp_cook, 0) + COALESCE(xp_thieve, 0)) OVER w AS dxp,
    xp_cook - LAG(xp_cook) OVER w AS dxp_cook, xp_thieve - LAG(xp_thieve) OVER w AS dxp_thieve, xp_smith - LAG(xp_smith) OVER w AS dxp_smith, xp_fish - LAG(xp_fish) OVER w AS dxp_fish,
    CASE WHEN fails < LAG(fails) OVER w THEN fails ELSE fails - LAG(fails) OVER w END AS dfails, CASE WHEN ess_delivered < LAG(ess_delivered) OVER w THEN ess_delivered ELSE ess_delivered - LAG(ess_delivered) OVER w END AS dess
  FROM snap WINDOW w AS (PARTITION BY name ORDER BY t);
"""


def kind(msg):
    for k, rx in KINDS:
        if re.search(rx, msg):
            return k
    return "other"


def ingest(db):
    cur = db.cursor()
    for path in sorted(glob.glob(os.path.join(DIR, "*.jsonl"))):
        f = os.path.basename(path)
        row = cur.execute("SELECT pos FROM ingest WHERE file=?", (f,)).fetchone()
        pos = row[0] if row else 0
        with open(path, "rb") as fh:
            fh.seek(pos)
            data = fh.read()
        end = data.rfind(b"\n") + 1  # only whole lines; a partial last line is read next time
        if end == 0:
            continue
        for line in data[:end].decode("utf-8", "replace").splitlines():
            try:
                r = json.loads(line)
            except ValueError:
                continue
            if f.startswith("events"):
                m = r.get("msg", "")
                b = NAME.match(m)
                cur.execute("INSERT INTO events VALUES(?,?,?,?)", (r["t"], b.group(1) if b else None, kind(m), m))
            elif r.get("src") == "_main":
                cur.execute("INSERT INTO main VALUES(?,?,?,?,?,?,?,?)", (r["t"], r.get("xp"), r.get("runes"), r.get("crafts"),
                            r.get("mined_total"), r.get("used_total"), r.get("queue"), line))
            else:
                lv = (r.get("levels") or []) + [None] * 6
                xp = (r.get("xp") if isinstance(r.get("xp"), list) else []) + [None] * 6
                pos_ = r.get("pos") or [None, None]
                if r.get("src") == "army":
                    lv = [None, None, r.get("mining")] + [None] * 5
                cur.execute("INSERT INTO snap VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)", (
                    r["t"], r.get("src"), r.get("name"), r.get("job"), r.get("site"), r.get("region"), r.get("state"),
                    1 if r.get("online") else 0, pos_[0], pos_[1], lv[0], lv[1], lv[2], xp[0], xp[1], xp[2],
                    r.get("fails"), r.get("last_error"), r.get("ess_delivered"), r.get("trips"),
                    json.dumps(r.get("inv")), line, lv[3], lv[4], xp[3], xp[4], lv[5], xp[5]))
        cur.execute("INSERT OR REPLACE INTO ingest VALUES(?,?)", (f, pos + end))
    sp = os.path.join(ROOT, "bots", "data", "fleet-sites.json")
    if os.path.exists(sp):
        s = json.load(open(sp))
        cur.execute("DELETE FROM sites")
        for x in s.get("sites", []):
            cur.execute("INSERT INTO sites VALUES(?,?,?,?)", (x["name"], x["kind"], len(x.get("locs", [])) or None, x.get("cap")))
    db.commit()


def since(args, i, default):
    return int(time.time()) - 60 * int(args[i] if len(args) > i else default)


CANNED = {
    "sites": ("""
      SELECT r.job, r.site, COUNT(DISTINCT r.name) bots, s.nodes, s.cap,
        ROUND(1.0 * COUNT(DISTINCT r.name) / s.nodes, 1) bots_per_node,
        CAST(SUM(r.dxp) * 3600.0 / SUM(r.dt) AS INT) xph_per_bot,
        CAST(SUM(r.dxp) * 3600.0 / MAX(1, MAX(r.t) - MIN(r.t) + 60) AS INT) xph_site,
        (SELECT COUNT(*) FROM (SELECT name, (SELECT state FROM snap s WHERE s.name = r2.name ORDER BY t DESC LIMIT 1) st
           FROM rate r2 WHERE r2.t >= :since AND r2.job = r.job AND r2.site IS r.site AND r2.job NOT IN ('Quartermaster', 'Treasurer')
           GROUP BY name HAVING SUM(dxp) = 0) WHERE COALESCE(st, '') NOT LIKE 'at the desk%' AND COALESCE(st, '') NOT LIKE 'trading%') idle,
        CAST(SUM(r.dfails) * 3600.0 / SUM(r.dt) AS INT) fails_per_bot_h
      FROM rate r LEFT JOIN sites s ON s.name = r.site
      WHERE r.t >= :since AND r.src = 'fleet' AND r.dt IS NOT NULL
      GROUP BY r.job, r.site ORDER BY r.job, xph_per_bot DESC""", 30),
    "jobs": ("""
      SELECT src, job, COUNT(DISTINCT name) bots, CAST(SUM(dxp) * 3600.0 / SUM(dt) AS INT) xph_per_bot,
        CAST(SUM(dess) * 3600.0 / SUM(dt) AS INT) ess_per_bot_h, CAST(SUM(dfails) * 3600.0 / SUM(dt) AS INT) fails_per_bot_h
      FROM rate WHERE t >= :since AND dt IS NOT NULL GROUP BY src, job ORDER BY src, bots DESC""", 30),
    # idle = no xp (fleet) / nothing delivered (army) in the window, except bots doing their job without xp (user,
    # 2026-11-17: "if they are idle waiting for trade we should not mark them idle"): desk owners (Quartermaster,
    # Treasurer, the crafter) and anyone whose latest state is a trade line or a trade ("at the desk", "trading")
    "idle": ("""
      SELECT * FROM (
        SELECT r.src, r.name, r.job, r.site, SUM(r.dxp) dxp, SUM(r.dess) dess, SUM(r.dfails) dfails,
          (SELECT state FROM snap s WHERE s.name = r.name ORDER BY t DESC LIMIT 1) state,
          (SELECT err FROM snap s WHERE s.name = r.name ORDER BY t DESC LIMIT 1) last_error
        FROM rate r WHERE r.t >= :since AND r.dt IS NOT NULL
        GROUP BY r.name HAVING (r.src = 'fleet' AND SUM(r.dxp) = 0) OR (r.src = 'army' AND r.job != 'Crafter' AND COALESCE(SUM(r.dess), 0) = 0 AND SUM(r.dxp) = 0)
      ) WHERE job NOT IN ('Quartermaster', 'Treasurer', 'Crafter')
        AND COALESCE(state, '') NOT LIKE 'at the desk%' AND COALESCE(state, '') NOT LIKE 'trading%'
      ORDER BY src, job, site""", 30),
    "deaths": ("""
      SELECT replace(replace(substr(msg, instr(msg, ')) (') + 4), 'Some(', ''), ')', '') job_site_npc, COUNT(*) n,
        group_concat(DISTINCT CAST(json_extract('[' || replace(replace(substr(msg, instr(msg, 'Some((') + 6, 11), ')', ''), ' ', '') || ']', '$[0]') / 16 * 16 AS TEXT)
          || ',' || CAST(json_extract('[' || replace(replace(substr(msg, instr(msg, 'Some((') + 6, 11), ')', ''), ' ', '') || ']', '$[1]') / 16 * 16 AS TEXT)) areas
      FROM events WHERE kind = 'death' AND t >= :since GROUP BY job_site_npc ORDER BY n DESC""", 60),
    "events": ("SELECT kind, COUNT(*) n, MAX(msg) example FROM events WHERE t >= :since GROUP BY kind ORDER BY n DESC", 60),
    "runelord": ("""
      SELECT datetime(t, 'unixepoch') at, xp, runes, queue,
        CAST((xp - LAG(xp) OVER (ORDER BY t)) * 3600.0 / (t - LAG(t) OVER (ORDER BY t)) AS INT) xph,
        mined_total - LAG(mined_total) OVER (ORDER BY t) mined, used_total - LAG(used_total) OVER (ORDER BY t) used,
        json_extract(raw, '$.trades.cycle') cycle, json_extract(raw, '$.trades.open') open
      FROM main WHERE t >= :since ORDER BY t""", 60),
}


def show(cur):
    rows = cur.fetchall()
    cols = [d[0] for d in cur.description or []]
    if not cols:
        return
    cells = [cols] + [["" if v is None else str(v) for v in r] for r in rows]
    w = [min(60, max(len(r[i]) for r in cells)) for i in range(len(cols))]
    for k, r in enumerate(cells):
        print("  ".join(v[:60].ljust(w[i]) for i, v in enumerate(r)).rstrip())
        if k == 0:
            print("  ".join("-" * x for x in w))
    print(f"({len(rows)} rows)")


def main(args):
    os.makedirs(DIR, exist_ok=True)
    db = sqlite3.connect(DB)
    db.executescript(SCHEMA)
    ingest(db)
    if not args:
        print(__doc__)
        return
    cmd = args[0]
    if cmd == "sql":
        show(db.execute(args[1]))
    elif cmd == "bot":
        s = since(args, 2, 60)
        show(db.execute("SELECT datetime(t,'unixepoch') at, job, site, region, state, x, y, wc, fish, mine, xp_wc+xp_fish+xp_mine xp, "
                        "json_extract(raw,'$.hp[0]') hp, json_extract(raw,'$.hp[1]') hp_max, json_extract(raw,'$.poison_due') poison, fails, err "
                        "FROM snap WHERE name = ? AND t >= ? ORDER BY t", (args[1], s)))
        show(db.execute("SELECT datetime(t,'unixepoch') at, kind, msg FROM events WHERE bot = ? AND t >= ? ORDER BY t", (args[1], s)))
    elif cmd in CANNED:
        sql, d = CANNED[cmd]
        show(db.execute(sql, {"since": since(args, 1, d)}))
    elif cmd == "ingest":
        pass
    else:
        sys.exit(f"unknown query {cmd!r}; run without arguments for the list")


if __name__ == "__main__":
    main(sys.argv[1:])
