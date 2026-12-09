#!/usr/bin/env python3
"""The scene recorder (docs/factions/STEWARDS.md "Scenes and video", docs/OVERSEER.md "Recording"): a camera account
logs into the stock webclient (/rs2.cgi) in headless Chromium (Playwright), stands at a scene's mark or watches a cast
member with ::spectate, and records the game canvas to MP4 (H.264). No server change: only the real client and the
existing staff commands (::tele, ::setvis, ::spectate).

  record.py shoot --world URL (--at x,z[,level] | --follow NAME | both) [--from now|UNIX|+S] --to UNIX|+S
                  [--size 1280x720] [--crop scene|viewport|full] [--pitch-ms 450] [--out PATH] [--scene FILE]
      --at alone: tele the camera to the tile (its own avatar is in the middle of the shot; ::setvis 2 hides it from
      everyone else on a production world). --follow alone: ::spectate NAME (the camera is invisible and sees what
      NAME's client sees). Both: stand at the mark, and switch to ::spectate NAME once NAME is within 10 tiles of it.
  record.py watch [--world URL] [--ctl FILE...] [--once] [--interval 20] [--lead 30] [--tail 15]
      polls the swarm pods' control files (scripts/swarm.sh ctl, read-only) for `scene` entries and shoots each one
      once, from gather_at+lead to end_at+tail, at the centroid of the cast marks, following the non-remote cast member
      nearest it. State: ~/.local/state/rsarmy/recorder.json. --ctl reads local JSON files instead (tests).
  record.py prep [--world URL] [--at x,z]
      one-time camera setup: the first login creates the account; skip the tutorial (staff 3 on a production world:
      run it, set the level with scripts/db.sh, run it again), park at --at (default the Edgeville council), log out.
  record.py act --world URL --name NAME --at x,z --lines FILE [--start UNIX]
      test worlds only: a scripted actor (logs in, teles, says its lines from a scene file at start+at). With
      record.py shoot this fakes a scene on a tw-* world without the swarm.

Output: ~/rsarmy-videos/<date>-<id>.mp4 plus <same>.json (scene id, lines, cast, world, times, ffprobe). Each shoot then
uploads both to the site's Scenes page (http://mvb-desktop:8899/scenes, bots/tools/site_push.py) unless --no-upload. The camera
account (default "Camera One", staff >= 2 on world-0) reads its password from ~/.config/rsarmy/camera.pass (made on
first use; the login server auto-creates the account with it). Playwright lives in a venv outside git:
  python3 -m venv ~/.cache/rsarmy/recorder-venv && ~/.cache/rsarmy/recorder-venv/bin/pip install playwright
  ~/.cache/rsarmy/recorder-venv/bin/playwright install chromium-headless-shell
This script re-execs itself under that venv when run with the system python.
In the cluster it runs as the `recorder` Deployment (infra/k8s/ops/recorder.yaml, image infra/docker/recorder.Dockerfile):
RSARMY_VIDEOS is scratch, RECORD_PRUNE=1 deletes each video once uploaded, and the state file is on the ops-state PVC.
"""
import argparse, asyncio, base64, datetime, hashlib, json, os, re, secrets, signal, string, subprocess, sys, time
import urllib.parse, urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
VENV = os.path.expanduser("~/.cache/rsarmy/recorder-venv")
VIDEOS = os.environ.get("RSARMY_VIDEOS") or os.path.expanduser("~/rsarmy-videos")  # in-cluster: scratch (emptyDir)
PRUNE = os.environ.get("RECORD_PRUNE") == "1"  # in-cluster: delete the mp4 + sidecar once the site has them
STATE = os.path.expanduser("~/.local/state/rsarmy/recorder.json")
PASSFILE = os.path.expanduser("~/.config/rsarmy/camera.pass")
PROFILES = os.path.expanduser("~/.cache/rsarmy/recorder-profile")
PODS = ["swarm", "swarm-rc", "swarm-wood"]
W, H = 765, 503  # the client canvas
# scene (default) = the 3D view + the chatbox: the client has no way to hide its chrome, and the client clips overhead
# text at the viewport edge (an 80-character line spoken off-centre is cut), so the chatbox is where a line stays for the
# whole scene. It too cuts a line's tail past ~470 px (an 80-character line after "Actor Cy: " lost 11 characters,
# 2026-11-28). viewport = the 3D view only; full = the whole client (sidebar and minimap too).
# wide = the 3D view cut to 16:9, so the picture fills the frame with no client chrome (the default for `shoot`).
CROPS = {"viewport": (4, 4, 512, 334), "wide": (4, 27, 512, 288), "scene": (0, 0, 519, 462), "full": (0, 0, W, H)}
# The camera's own client bundle: the webclient with window.rsarmyCam = {zoom, hideSelf} (webclient branch `camera`,
# Client.gameDrawMain / addPlayers). Served to the camera's browser only, in place of the world's client.js, so the wide
# shot needs no world restart. Without the file the stock client runs and --zoom / the hidden cameraman do nothing.
CLIENT_JS = os.environ.get("RECORD_CLIENT_JS") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "record-client.js")
FPS = 30
BITRATE = 8_000_000  # Chrome's default blurs the chat font
NEAR = 10  # scene.rs VIEW: a cast member this close to the mark is "at the council"
LAUNCH_ARGS = ["--disable-background-timer-throttling", "--disable-renderer-backgrounding",
               "--disable-backgrounding-occluded-windows", "--autoplay-policy=no-user-gesture-required", "--mute-audio"]

if sys.prefix != VENV and os.path.exists(os.path.join(VENV, "bin", "python")) and __name__ == "__main__":
    os.execv(os.path.join(VENV, "bin", "python"), [os.path.join(VENV, "bin", "python"), *sys.argv])


def log(*a):
    print(time.strftime("%H:%M:%S"), *a, flush=True)


def parse_time(s, now=None):
    now = now if now is not None else time.time()
    if s in (None, "now"):
        return now
    if s.startswith("+"):
        return now + float(s[1:])
    return float(s)


def parse_at(s):
    p = [int(v) for v in s.split(",")]
    if len(p) not in (2, 3):
        raise argparse.ArgumentTypeError("--at is x,z[,level]")
    return (p[0], p[1], p[2] if len(p) == 3 else 0)


def tele_cmd(x, z, level=0):
    # ::tele level,mx,mz,lx,lz (ClientCheatHandler.ts)
    return f"::tele {level},{x >> 6},{z >> 6},{x & 63},{z & 63}"


LUMBRIDGE = (3222, 3218, 0)


def on_island(p):
    return p is not None and 3050 <= p["x"] <= 3160 and 3050 <= p["z"] <= 3140


def camera_password():
    if not os.path.exists(PASSFILE):
        os.makedirs(os.path.dirname(PASSFILE), exist_ok=True)
        pw = "".join(secrets.choice(string.ascii_lowercase + string.digits) for _ in range(16))
        fd = os.open(PASSFILE, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        os.write(fd, (pw + "\n").encode())
        os.close(fd)
        log(f"camera password created in {PASSFILE}")
    return open(PASSFILE).read().strip()


def player(world, name):
    """The engine's /spectate/player JSON (no login): None when offline."""
    try:
        with urllib.request.urlopen(f"{world}/spectate/player?name={urllib.parse.quote(name)}", timeout=5) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise


class Client:
    """One stock webclient page, driven by mouse and keyboard on the canvas (the client API is frozen)."""

    def __init__(self, page, world, name):
        self.page, self.world, self.name = page, world, name

    async def xy(self, x, y):
        # not cached: the page lays out again while it loads (the controls row appears)
        box = await self.page.locator("canvas#canvas").bounding_box()
        return box["x"] + x, box["y"] + y

    async def click(self, x, y, button="left"):
        await self.page.mouse.click(*(await self.xy(x, y)), button=button)

    async def yellow(self, x, y, w, h):
        """Yellow text pixels (the client's title-screen prompts) in a canvas rectangle."""
        return await self.page.evaluate("""([x, y, w, h]) => {
            const d = document.getElementById('canvas').getContext('2d').getImageData(x, y, w, h).data;
            let n = 0; for (let i = 0; i < d.length; i += 4) if (d[i] > 200 && d[i + 1] > 200 && d[i + 2] < 90) n++;
            return n; }""", [x, y, w, h])

    async def login(self, password, timeout=120, skip_tutorial=True):
        """Title screen -> in game. The oracle is the engine's /spectate/player (200 = online). A new account starts on
        Tutorial Island with the tutorial's chat panel over the chatbox (which hides public chat): with skip_tutorial it
        finishes it the way the bots do (::setvar tutorial 1000, staff >= 3 on a production world), leaves the island
        and relogs once so the login script restores the normal tabs."""
        if player(self.world, self.name):
            raise RuntimeError(f"{self.name} is already logged in on {self.world}")
        deadline = time.time() + timeout
        existing = (W // 2 + 80, H // 2 + 40)  # "Existing User" (Client.titleScreenLoop)
        p = None
        attempt = 0
        while p is None:
            attempt += 1
            if time.time() > deadline:
                shot = os.path.join(VIDEOS, f"login-fail-{self.slug()}.png")
                await self.page.screenshot(path=shot)
                raise RuntimeError(f"{self.name}: login failed after {attempt - 1} attempts ({shot})")
            await self.page.goto(f"{self.world}/rs2.cgi")
            # The title loop takes clicks only once the client has loaded, which the picture doesn't show. So click
            # "Existing User" until the username screen's yellow prompt ("Enter your username & password.", canvas
            # y≈219) shows; the first screen has nothing yellow on that row. (Comparing hashes before and after a click
            # missed the change under load, 2026-11-28.)
            ok = False
            while not ok and time.time() < deadline:
                await self.page.wait_for_timeout(1500)
                try:
                    await self.click(*existing)
                    await self.page.wait_for_timeout(700)
                    ok = await self.yellow(270, 212, 230, 14) > 30
                except Exception:
                    continue
            if not ok:
                continue
            await self.page.keyboard.type(self.name, delay=20)
            await self.page.keyboard.press("Enter")  # moves to the password field (Enter never submits)
            await self.page.keyboard.type(password, delay=20)
            await self.click(W // 2 - 80, H // 2 + 70)  # "Login"
            for _ in range(20):
                await self.page.wait_for_timeout(1000)
                p = player(self.world, self.name)
                if p:
                    break
            if p is None:
                log(f"{self.name}: login attempt {attempt} didn't reach the game; reloading")
        log(f"{self.name}: in game at {p['x']},{p['z']},{p['level']}")
        await self.page.wait_for_timeout(2500)  # the map loads
        if on_island(p):
            # a new account opens the character design on Tutorial Island: Accept it
            await self.click(261, 285)
            await self.page.wait_for_timeout(800)
            if skip_tutorial:
                await self.focus()
                await self.say("::setvar tutorial 1000")
                await self.say(tele_cmd(*LUMBRIDGE))
                await self.page.wait_for_timeout(1500)
                if on_island(player(self.world, self.name)):
                    raise RuntimeError(f"{self.name}: can't leave Tutorial Island (::setvar and ::tele need staff >= 3 "
                                       "on a production world: scripts/db.sh)")
                await self.logout()
                log(f"{self.name}: tutorial skipped; relogging for the normal tabs")
                return await self.login(password, timeout, skip_tutorial=False)
        return p

    def slug(self):
        return re.sub(r"[^a-z0-9]+", "-", self.name.lower())

    async def focus(self):
        # the chatbox: a click there gives the canvas key focus without walking the player
        await self.click(250, 470)

    async def say(self, text):
        """A chat line or a ::command (typed into the chatbox, then Enter)."""
        await self.page.keyboard.type(text, delay=8)
        await self.page.keyboard.press("Enter")
        await self.page.wait_for_timeout(700)

    async def pitch(self, ms):
        """Tilt the camera up (ArrowUp held; Client orbitCameraPitch 128..383, ~6 per frame)."""
        if ms > 0:
            await self.page.keyboard.down("ArrowUp")
            await self.page.wait_for_timeout(ms)
            await self.page.keyboard.up("ArrowUp")

    async def logout(self, timeout=20):
        deadline = time.time() + timeout
        while time.time() < deadline:
            await self.click(*LOGOUT_TAB)
            await self.page.wait_for_timeout(600)
            await self.click(*LOGOUT_BUTTON)
            for _ in range(6):
                await self.page.wait_for_timeout(1000)
                if not player(self.world, self.name):
                    log(f"{self.name}: logged out")
                    return True
        log(f"{self.name}: still online after the logout button; closing the socket")
        return False


# canvas coordinates of the logout tab (bottom right) and the "Click here to logout" button in the side panel
LOGOUT_TAB = (648, 484)
LOGOUT_BUTTON = (647, 375)


class Recorder:
    """MediaRecorder on canvas.captureStream: the canvas's own pixels (no page scaling), 1 s chunks streamed to disk."""

    def __init__(self, page, path):
        self.page, self.path = page, path
        self.f = None
        self.bytes = 0

    async def start(self):
        self.f = open(self.path, "wb")

        async def chunk(_src, b64):
            data = base64.b64decode(b64)
            self.f.write(data)
            self.f.flush()
            self.bytes += len(data)

        await self.page.expose_binding("rsarmyChunk", chunk)
        await self.page.evaluate("""([fps, bps]) => {
            const s = document.getElementById('canvas').captureStream(fps);
            const r = new MediaRecorder(s, {mimeType: 'video/webm;codecs=vp9', videoBitsPerSecond: bps});
            r.ondataavailable = async (e) => {
                const b = new Uint8Array(await e.data.arrayBuffer()); let t = '';
                for (let i = 0; i < b.length; i += 0x8000) t += String.fromCharCode.apply(null, b.subarray(i, i + 0x8000));
                await window.rsarmyChunk(btoa(t));
            };
            r.start(1000); window.rsarmyRec = r; }""", [FPS, BITRATE])

    async def stop(self):
        await self.page.evaluate("""() => new Promise(res => {
            const r = window.rsarmyRec; r.onstop = () => setTimeout(res, 500); r.stop(); })""")
        await self.page.wait_for_timeout(500)
        self.f.close()


def transcode(webm, mp4, size, crop):
    cx, cy, cw, ch = CROPS[crop]
    ow, oh = size
    vf = (f"crop={cw}:{ch}:{cx}:{cy},scale={ow}:{oh}:force_original_aspect_ratio=decrease:flags=lanczos,"
          f"pad={ow}:{oh}:(ow-iw)/2:(oh-ih)/2,setsar=1")
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", webm, "-vf", vf, "-r", str(FPS), "-c:v", "libx264",
                    "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p", "-movflags", "+faststart", mp4], check=True)


def probe(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                          "stream=codec_name,width,height,avg_frame_rate,nb_frames:format=duration", "-of", "json", path],
                         capture_output=True, text=True, check=True).stdout
    j = json.loads(out)
    s = j["streams"][0]
    return {"codec": s["codec_name"], "width": s["width"], "height": s["height"], "fps": s["avg_frame_rate"],
            "frames": int(s.get("nb_frames", 0) or 0), "duration": round(float(j["format"]["duration"]), 2)}


def source_fps(webm):
    """Frames the browser actually produced per second (before the CFR transcode pads them)."""
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=pts_time",
                          "-of", "csv=p=0", webm], capture_output=True, text=True).stdout.split()
    t = [float(v) for v in out if v not in ("", "N/A")]
    return round((len(t) - 1) / (t[-1] - t[0]), 1) if len(t) > 1 and t[-1] > t[0] else 0.0


async def shoot(a, scene=None):
    from playwright.async_api import async_playwright
    t0, t1 = parse_time(a.start), parse_time(a.to)
    if t1 <= max(t0, time.time()):
        raise SystemExit(f"--to is in the past ({datetime.datetime.fromtimestamp(t1)})")
    ident = a.id or (scene or {}).get("id") or ("follow-" + a.follow.lower().replace(" ", "-") if a.follow and not a.at
                                                 else "at-{}-{}".format(*a.at[:2]))
    date = datetime.datetime.fromtimestamp(t0).strftime("%Y-%m-%d")
    out = os.path.expanduser(a.out) if a.out else os.path.join(VIDEOS, f"{date}-{ident}.mp4")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    webm = out[:-4] + ".webm"
    password = a.password or camera_password()
    lead = 75  # a cold login (cache download) takes ~30 s; be in place before --from
    wait = t0 - lead - time.time()
    if wait > 0:
        log(f"{ident}: waiting {wait:.0f} s to log in ({lead} s before --from)")
        await asyncio.sleep(wait)
    sw, sh = (int(v) for v in a.size.split("x"))
    meta = {"id": ident, "world": a.world, "camera": a.account, "at": a.at, "follow": a.follow,
            "from": int(t0), "to": int(t1), "size": a.size, "crop": a.crop, "scene": scene}
    async with async_playwright() as p:
        prof = os.path.join(PROFILES, re.sub(r"[^a-z0-9]+", "-", a.account.lower()))
        os.makedirs(prof, exist_ok=True)
        ctx = await p.chromium.launch_persistent_context(prof, headless=True, args=LAUNCH_ARGS,
                                                         viewport={"width": 800, "height": 560})
        page = ctx.pages[0] if ctx.pages else await ctx.new_page()
        c = Client(page, a.world, a.account)
        rec = None
        zoom = getattr(a, "zoom", 1.0)
        if os.path.exists(CLIENT_JS):
            await page.route("**/client/client.js*", lambda r: r.fulfill(path=CLIENT_JS, content_type="text/javascript"))
            worker = CLIENT_JS.replace("client.js", "ondemandworker.js")  # the same build: the two share mangled names
            if os.path.exists(worker):
                await ctx.route("**/ondemandworker.js*", lambda r: r.fulfill(path=worker, content_type="text/javascript"))
            # hideSelf only while the camera stands in the shot: under ::spectate the local player is the subject
            await page.add_init_script(f"window.rsarmyCam = {{zoom: {zoom}, hideSelf: {'true' if a.at else 'false'}}};")
            meta["zoom"] = zoom
        else:
            log(f"no {CLIENT_JS}: stock client, no zoom, the camera's avatar is in the shot")
        try:
            await c.login(password)
            await c.focus()
            if a.at:
                await c.say(tele_cmd(*a.at))
                await c.say("::setvis 2")  # production worlds only: others don't see the camera
                await page.wait_for_timeout(1500)
                q = player(a.world, a.account)
                log(f"camera at {q['x']},{q['z']} (asked {a.at[0]},{a.at[1]})")
            await c.pitch(a.pitch_ms)
            spectating = False

            async def try_follow():
                nonlocal spectating
                t = player(a.world, a.follow)
                if not t:
                    return
                if a.at and (abs(t["x"] - a.at[0]) > NEAR or abs(t["z"] - a.at[1]) > NEAR):
                    return
                await c.say(f"::spectate {a.follow}")
                await page.evaluate("() => { if (window.rsarmyCam) window.rsarmyCam.hideSelf = false; }")
                spectating = True
                meta.setdefault("events", []).append({"t": int(time.time()), "spectate": a.follow})
                log(f"spectating {a.follow}")

            if a.follow:
                await try_follow()
            wait = t0 - time.time()
            if wait > 0:
                await asyncio.sleep(wait)
            rec = Recorder(page, webm)
            await rec.start()
            meta["recording_started"] = round(time.time(), 2)
            if a.to.startswith("+"):  # a length: counted from when the camera actually rolls
                t1 = time.time() + float(a.to[1:])
                meta["to"] = int(t1)
            log(f"{ident}: recording until {datetime.datetime.fromtimestamp(t1):%H:%M:%S} -> {out}")
            while time.time() < t1:
                await asyncio.sleep(min(2, max(0, t1 - time.time())))
                if a.follow:
                    t = player(a.world, a.account)
                    # watchable=false while spectating; true again when the target left (onTargetLost) -> re-follow
                    if spectating and t and t.get("watchable"):
                        spectating = False
                    if not spectating:
                        await try_follow()
            await rec.stop()
            meta["recording_stopped"] = round(time.time(), 2)
        finally:
            try:
                if player(a.world, a.account):
                    await c.logout()
            except Exception as e:
                log(f"logout failed: {e}")
            await ctx.close()
    if not rec or not os.path.exists(webm) or os.path.getsize(webm) == 0:
        raise SystemExit("nothing recorded")
    meta["source_fps"] = source_fps(webm)
    transcode(webm, out, (sw, sh), a.crop)
    meta["mp4"] = probe(out)
    if not a.keep_webm:
        os.remove(webm)
    side = out[:-4] + ".json"
    with open(side, "w") as f:
        json.dump(meta, f, indent=1)
    log(f"{out}: {meta['mp4']} (browser {meta['source_fps']} fps); sidecar {side}")
    if not a.no_upload:
        # the site's Scenes page (overseer/web/media.mjs); a failed upload never fails the shoot: backfill with
        # bots/tools/site_push.py videos
        try:
            sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
            import site_push
            log("uploaded:", site_push.push_video(out))
            if PRUNE:
                for f in (out, side):
                    os.remove(f)
                log(f"pruned {out} and its sidecar (RECORD_PRUNE=1: the site holds them)")
        except BaseException as e:
            log(f"upload failed ({e}); retry: bots/tools/site_push.py videos {out}")
    return out


# ---- watch ----

def load_state():
    try:
        return json.load(open(STATE))
    except (OSError, ValueError):
        return {"scenes": {}}


def save_state(s):
    os.makedirs(os.path.dirname(STATE), exist_ok=True)
    tmp = STATE + ".tmp"
    with open(tmp, "w") as f:
        json.dump(s, f, indent=1)
    os.replace(tmp, STATE)


def control_files(a):
    """Every pod's control file (read-only: `scripts/swarm.sh ctl` with no argument only cats it)."""
    if a.ctl:
        for path in a.ctl:
            try:
                yield path, json.load(open(path))
            except (OSError, ValueError) as e:
                log(f"{path}: {e}")
        return
    for pod in PODS:
        r = subprocess.run([os.path.join(ROOT, "scripts", "swarm.sh"), "ctl"], env={**os.environ, "SWARM": pod},
                           capture_output=True, text=True, timeout=30)
        if r.returncode != 0:
            log(f"{pod}: ctl failed: {r.stderr.strip()[:200]}")
            continue
        try:
            yield pod, json.loads(r.stdout)
        except ValueError:
            log(f"{pod}: control file is not JSON")


def mark(scene):
    """The scene's mark (the centroid of the attending cast's marks), and whom to follow: the attendee nearest it who has
    no lines, or None. The server never sends a player its own public chat (rsbuf info.ts drops the CHAT mask for the
    local player; the client echoes it locally), so ::spectate on a speaker would lose all of that speaker's lines."""
    remote = set(scene.get("remote") or [])
    cast = {n: xy for n, xy in scene["cast"].items() if n not in remote} or scene["cast"]
    cx = round(sum(x for x, _ in cast.values()) / len(cast))
    cz = round(sum(z for _, z in cast.values()) / len(cast))
    speakers = {l.get("who") for l in scene.get("lines", [])}
    silent = [n for n in cast if n not in speakers]
    near = min(silent, key=lambda n: (abs(cast[n][0] - cx) + abs(cast[n][1] - cz), n)) if silent else None
    return (cx, cz, 0), near


def watch(a):
    state = load_state()
    running = {}  # scene id -> Popen
    while True:
        now = time.time()
        seen = {}
        for src, ctl in control_files(a):
            sc = ctl.get("scene")
            if isinstance(sc, dict) and sc.get("id") and sc.get("cast"):
                seen.setdefault(sc["id"], sc)
        for sid, sc in seen.items():
            prior = state["scenes"].get(sid)
            # a failed shoot gets one more try while the scene still runs; anything else is never shot twice
            if prior and not (prior["status"].startswith("failed") and prior.get("tries", 1) < 2 and sid not in running):
                continue
            tries = (prior or {}).get("tries", 0) + 1
            t0, t1 = sc["gather_at"] + a.lead, sc["end_at"] + a.tail
            if t1 <= now + 10:
                state["scenes"][sid] = {"status": "missed", "seen": int(now), "end_at": sc["end_at"]}
                log(f"{sid}: already over (end_at {sc['end_at']}), not shot")
                save_state(state)
                continue
            at, follow = mark(sc)
            date = datetime.datetime.fromtimestamp(max(t0, now)).strftime("%Y-%m-%d")
            out = os.path.join(VIDEOS, f"{date}-{sid}.mp4")
            scene_file = os.path.join(os.path.dirname(STATE), f"scene-{sid}.json")
            with open(scene_file, "w") as f:
                json.dump(sc, f)
            cmd = [sys.executable, os.path.abspath(__file__), "shoot", "--world", a.world, "--at", "{},{},{}".format(*at),
                   "--from", str(int(max(t0, now))), "--to", str(int(t1)), "--id", sid,
                   "--scene", scene_file, "--out", out, "--account", a.account, "--crop", a.crop] + (["--follow", follow] if follow else []) \
                + (["--no-upload"] if a.no_upload else [])
            logf = open(out[:-4] + ".log", "a")
            running[sid] = subprocess.Popen(cmd, stdout=logf, stderr=subprocess.STDOUT, start_new_session=True)
            state["scenes"][sid] = {"status": "shooting", "pid": running[sid].pid, "out": out, "from": int(t0),
                                    "to": int(t1), "at": at, "follow": follow, "tries": tries}
            save_state(state)
            log(f"{sid}: shooting {out} from {int(t0)} to {int(t1)} at {at}, following {follow or 'nobody'} (pid {running[sid].pid})")
        for sid, pr in list(running.items()):
            rc = pr.poll()
            if rc is not None:
                state["scenes"][sid]["status"] = "done" if rc == 0 else f"failed ({rc})"
                save_state(state)
                log(f"{sid}: {state['scenes'][sid]['status']}")
                del running[sid]
        if not a.no_upload:
            push_live(seen, state)
        if a.once and not running:
            return
        time.sleep(a.interval)


_live_failed = False


def push_live(seen, state):
    """the site's home page (overseer/web/public/home.html) shows the scene in the control files and the recorder's
    latest shoots: one small doc, replaced every poll. A failure is logged once and never stops the watch."""
    global _live_failed
    doc = {"at": int(time.time()),
           "scenes": [{"id": sid, **{k: sc.get(k) for k in ("gather_at", "start_at", "end_at")}, "cast": sorted(sc.get("cast") or {}),
                       "lines": len(sc.get("lines") or [])} for sid, sc in seen.items()],
           "recent": sorted(({"id": sid, **{k: v.get(k) for k in ("status", "from", "to", "follow", "out")}} for sid, v in state["scenes"].items()),
                            key=lambda x: -(x.get("to") or x.get("from") or 0))[:8]}
    try:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
        import site_push
        site_push.put_bytes("live/scenes.json", json.dumps(doc).encode())
        _live_failed = False
    except BaseException as e:
        if not _live_failed:
            log(f"site live push failed ({e}); retried every poll")
        _live_failed = True


# ---- act (test worlds only) ----

async def prep(a):
    """One-time camera setup on a world: log in (the first login creates the account), skip the tutorial, park at --at
    (default: the Edgeville council spot), log out. On a production world the tutorial skip needs staff 3 first."""
    from playwright.async_api import async_playwright
    async with async_playwright() as p:
        prof = os.path.join(PROFILES, re.sub(r"[^a-z0-9]+", "-", a.account.lower()))
        os.makedirs(prof, exist_ok=True)
        ctx = await p.chromium.launch_persistent_context(prof, headless=True, args=LAUNCH_ARGS,
                                                         viewport={"width": 800, "height": 560})
        page = ctx.pages[0] if ctx.pages else await ctx.new_page()
        c = Client(page, a.world, a.account)
        try:
            await c.login(camera_password())
            await c.focus()
            await c.say(tele_cmd(*a.at))
            await page.wait_for_timeout(1500)
            q = player(a.world, a.account)
            log(f"{a.account}: ready at {q['x']},{q['z']}")
        finally:
            if player(a.world, a.account):
                await c.logout()
            await ctx.close()


async def act(a):
    from playwright.async_api import async_playwright
    if not a.force and re.search(r":(8888|443|80)(/|$)", a.world):
        raise SystemExit("act is for tw-* test worlds (it logs in a fake account); --force to override")
    sc = json.load(open(a.lines))
    lines = [l for l in sc["lines"] if l["who"] == a.name]
    start = parse_time(a.start)
    async with async_playwright() as p:
        b = await p.chromium.launch(args=LAUNCH_ARGS)
        page = await b.new_page(viewport={"width": 800, "height": 560})
        c = Client(page, a.world, a.name)
        try:
            await c.login(a.password)
            await c.focus()
            await c.say(tele_cmd(*a.at))
            for i, l in enumerate(lines):
                await asyncio.sleep(max(0, start + l["at"] - time.time()))
                await c.say(l["say"])
                log(f"{a.name} said #{i} at +{time.time() - start:.1f}: {l['say']}")
            await asyncio.sleep(max(0, parse_time(a.until) - time.time()) if a.until else 2)
        finally:
            if player(a.world, a.name):
                await c.logout()
            await b.close()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("shoot")
    s.add_argument("--world", default="http://localhost:8888")
    s.add_argument("--at", type=parse_at)
    s.add_argument("--follow")
    s.add_argument("--from", dest="start", default="now")
    s.add_argument("--to", required=True)
    s.add_argument("--size", default="1280x720")
    s.add_argument("--crop", choices=sorted(CROPS), default="wide")
    s.add_argument("--zoom", type=float, default=1.6, help="orbit distance x this (1 = the stock client; ~2 is the far clip)")
    s.add_argument("--pitch-ms", type=int, default=450)
    s.add_argument("--out")
    s.add_argument("--id")
    s.add_argument("--scene", help="the scene entry (JSON file) for the sidecar")
    s.add_argument("--account", default="Camera One")
    s.add_argument("--password", help="default: ~/.config/rsarmy/camera.pass")
    s.add_argument("--keep-webm", action="store_true")
    s.add_argument("--no-upload", action="store_true", help="don't upload the video to the site's Scenes page")
    w = sub.add_parser("watch")
    w.add_argument("--world", default="http://localhost:8888")
    w.add_argument("--ctl", nargs="*")
    w.add_argument("--once", action="store_true", help="one poll, then wait for the shoots it started")
    w.add_argument("--interval", type=float, default=20)
    w.add_argument("--lead", type=float, default=30, help="start this long after gather_at (the cast is walking in)")
    w.add_argument("--tail", type=float, default=15, help="keep rolling this long after end_at")
    w.add_argument("--account", default="Camera One")
    w.add_argument("--crop", choices=sorted(CROPS), default="scene")
    w.add_argument("--no-upload", action="store_true", help="the shoots don't upload to the site's Scenes page")
    r = sub.add_parser("prep")
    r.add_argument("--world", default="http://localhost:8888")
    r.add_argument("--account", default="Camera One")
    r.add_argument("--at", type=parse_at, default=(3094, 3496, 0))
    t = sub.add_parser("act")
    t.add_argument("--world", required=True)
    t.add_argument("--name", required=True)
    t.add_argument("--password", default="actorpass")
    t.add_argument("--at", type=parse_at, required=True)
    t.add_argument("--lines", required=True)
    t.add_argument("--start", default="now")
    t.add_argument("--until")
    t.add_argument("--force", action="store_true")
    a = ap.parse_args()
    if a.cmd == "shoot":
        if not a.at and not a.follow:
            ap.error("shoot needs --at and/or --follow")
        scene = json.load(open(a.scene)) if a.scene else None
        asyncio.run(shoot(a, scene))
    elif a.cmd == "watch":
        watch(a)
    elif a.cmd == "prep":
        asyncio.run(prep(a))
    else:
        asyncio.run(act(a))


if __name__ == "__main__":
    main()
