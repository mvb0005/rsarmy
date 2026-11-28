#!/usr/bin/env python3
"""Push host files to the army's site (overseer/web/media.mjs, http://mvb-desktop:8899): the pod never reads the host.

  bots/tools/site_push.py videos [FILE.mp4 ...]   scene videos and their sidecars (default: every ~/rsarmy-videos/*.mp4;
                                                  a file already on the site at the same size is skipped)
  bots/tools/site_push.py stewards                each house's latest record, ~/.local/state/rsarmy/steward-<house>.json
  bots/tools/site_push.py chronicle               the chronicle (cron-able; skipped when unchanged): $RSARMY_CHRONICLE, else
                                                  bots/data/chronicle.jsonl. Merge-only: the site's chapters this copy lacks
                                                  are added to it first, so no push ever drops a chapter
  bots/tools/site_push.py all                     the three, in that order

record.py uploads each video after a shoot, and steward.py pushes the records after each applied run; this CLI is the
backfill and the cron path. Key: ~/.config/rsarmy/media-token, else the old ~/.config/rsarmy/board-token.
SITE_URL (else BOARD_URL) overrides http://127.0.0.1:8899 (in-cluster: http://spectate-web.rsarmy.svc:8899);
SITE_TOKEN overrides the key (tests); RSARMY_VIDEOS overrides ~/rsarmy-videos. Stdlib only, so record.py's venv can import it too.
"""
import glob, hashlib, json, os, sys, urllib.error, urllib.parse, urllib.request

URL = (os.environ.get("SITE_URL") or os.environ.get("BOARD_URL") or "http://127.0.0.1:8899").rstrip("/")
KEY_FILE = os.path.expanduser("~/.config/rsarmy/board-token")
VIDEOS = os.environ.get("RSARMY_VIDEOS") or os.path.expanduser("~/rsarmy-videos")
STATE = os.path.expanduser("~/.local/state/rsarmy")
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
# The chronicle's source of truth is the site's copy (spectate-web-media PVC). Every writer merges before it pushes, so
# two writers (council.py on the host, the in-cluster site-chronicle CronJob on the ops-state PVC) never drop each
# other's chapters; the repo's bots/data/chronicle.jsonl is the seed of a fresh $RSARMY_CHRONICLE.
SEED_CHRONICLE = os.path.join(ROOT, "bots", "data", "chronicle.jsonl")
CHRONICLE = os.environ.get("RSARMY_CHRONICLE") or SEED_CHRONICLE


def key():
    """SITE_TOKEN, else the uploads key (~/.config/rsarmy/media-token), else the old board key"""
    if os.environ.get("SITE_TOKEN"):
        return os.environ["SITE_TOKEN"].strip()
    for f in (os.path.expanduser("~/.config/rsarmy/media-token"), KEY_FILE):
        try:
            return open(f).read().strip()
        except OSError:
            pass
    raise SystemExit(f"site_push: no key (media-token or {KEY_FILE})")


def _req(method, route, body=None, length=None, ctype="application/octet-stream", timeout=60):
    hdr = {"authorization": "Bearer " + key()} if method == "PUT" else {}
    if body is not None:
        hdr["content-type"] = ctype
        if length is not None:
            hdr["content-length"] = str(length)
    req = urllib.request.Request(f"{URL}/media/api/{route}", data=body, method=method, headers=hdr)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.headers, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read()


def put_file(route, path, ctype):
    size = os.path.getsize(path)
    with open(path, "rb") as f:
        st, _, body = _req("PUT", route, f, size, ctype, timeout=max(60, size // 2_000_000))
    if st != 200:
        raise RuntimeError(f"PUT {route}: HTTP {st} {body[:200]!r}")
    return json.loads(body)


def put_bytes(route, data, ctype="application/json"):
    st, _, body = _req("PUT", route, data, len(data), ctype)
    if st != 200:
        raise RuntimeError(f"PUT {route}: HTTP {st} {body[:200]!r}")
    return json.loads(body)


def remote_size(name):
    st, hdr, _ = _req("HEAD", "videos/" + urllib.parse.quote(name))
    return int(hdr.get("x-size", -1)) if st == 200 else None


def push_video(mp4, force=False):
    """the sidecar, then the mp4 (skipped when the site has it at this size). Returns a one-line summary."""
    name = os.path.basename(mp4)
    if not name.endswith(".mp4"):
        raise ValueError(f"{mp4}: not an .mp4")
    side = mp4[:-4] + ".json"
    out = []
    # the sidecar first: the site orders videos for retention by its recording time
    if os.path.exists(side):
        put_file("videos/" + urllib.parse.quote(os.path.basename(side)), side, "application/json")
        out.append("sidecar")
    if force or remote_size(name) != os.path.getsize(mp4):
        r = put_file("videos/" + urllib.parse.quote(name), mp4, "video/mp4")
        out.append(f"{name} {r['bytes'] / 1e6:.1f} MB" + ("" if r.get("kept", True) else " NOT KEPT (older than the site's newest MEDIA_KEEP_GB)")
                   + (f" (retention removed {', '.join(r['removed'])})" if r.get("removed") else ""))
    else:
        out.append(f"{name} already there")
    return " + ".join(out)


def push_videos(paths=None, force=False):
    paths = paths or sorted(glob.glob(os.path.join(VIDEOS, "*.mp4")))
    for p in paths:
        try:
            print("video:", push_video(p, force))
        except Exception as e:
            print(f"video: {p}: {e}", file=sys.stderr)


def push_stewards(houses=None):
    for f in sorted(glob.glob(os.path.join(STATE, "steward-*.json"))):
        house = os.path.basename(f)[len("steward-"):-len(".json")]
        if houses and house not in houses:
            continue
        try:
            r = put_file(f"stewards/{house}.json", f, "application/json")
            print(f"steward: {house} {r['bytes']} bytes")
        except Exception as e:
            print(f"steward: {house}: {e}", file=sys.stderr)


def _chapters(text):
    out = []
    for l in text.splitlines():
        try:
            out.append(json.loads(l))
        except ValueError:
            pass
    return out


def push_chronicle(force=False):
    """the whole file, after merging in the site's chapters this copy lacks (by id); skipped when the site already holds
    the same bytes (its GET answers their sha256). Asking the site, not a local stamp, so a fresh site or another
    SITE_URL always gets it."""
    if not os.path.exists(CHRONICLE) and CHRONICLE != SEED_CHRONICLE and os.path.exists(SEED_CHRONICLE):
        os.makedirs(os.path.dirname(CHRONICLE), exist_ok=True)
        open(CHRONICLE, "wb").write(open(SEED_CHRONICLE, "rb").read())
        print(f"chronicle: seeded {CHRONICLE} from the repo")
    if not os.path.exists(CHRONICLE):
        print("chronicle: no file"); return
    data = open(CHRONICLE, "rb").read()
    st, _, body = _req("GET", "chronicle")
    if st != 200:
        raise RuntimeError(f"GET chronicle: HTTP {st} {body[:200]!r}")
    site = json.loads(body)
    mine = _chapters(data.decode())
    ids = {c.get("id") for c in mine}
    extra = [c for c in site.get("chapters") or [] if c.get("id") not in ids]
    if extra:
        merged = sorted(mine + extra, key=lambda c: (c.get("chapter") or 0, c.get("at") or ""))
        data = "".join(json.dumps(c) + "\n" for c in merged).encode()
        open(CHRONICLE, "wb").write(data)
        print(f"chronicle: merged {len(extra)} chapter(s) from the site into {CHRONICLE}")
    if not force and site.get("sha") == hashlib.sha256(data).hexdigest():
        print("chronicle: unchanged on the site"); return
    r = put_bytes("chronicle", data, "application/x-ndjson")
    print(f"chronicle: {r['chapters']} chapters")


def main():
    import argparse
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("what", choices=["videos", "stewards", "chronicle", "all"])
    ap.add_argument("files", nargs="*")
    ap.add_argument("--force", action="store_true", help="upload even when the site has it")
    a = ap.parse_args()
    if a.what in ("videos", "all"):
        push_videos(a.files if a.what == "videos" else None, a.force)
    if a.what in ("stewards", "all"):
        push_stewards()
    if a.what in ("chronicle", "all"):
        push_chronicle(a.force)


if __name__ == "__main__":
    main()
