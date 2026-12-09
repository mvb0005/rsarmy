---
name: record
description: Record in-game scenes to MP4 for content with bots/tools/record.py. A camera account in headless Chromium runs the stock webclient, stands at a mark or spectates a player, and records the canvas to H.264. Use it whenever the user wants a video, clip, recording, footage or "film" of a scene, council, keystone hand-off or milestone, a shot of a place or a bot, when scene videos are missing or broken, or to start, stop or debug the recorder (record.py watch, the in-cluster `recorder` Deployment).
---

# Recording scenes

The spec is `docs/factions/STEWARDS.md` "Scenes and video". How it works, and why: `docs/OVERSEER.md` "Recording" and
the ADRs "Scene recorder runs on the host" and "The host jobs run in the cluster" (which moved it) in
`docs/DECISIONS.md`. The tool is `bots/tools/record.py`.

## Where it runs (since 2026-11-28): the `recorder` Deployment
`record.py watch` runs in the pod `recorder` (`infra/k8s/ops/recorder.yaml`, image `rsarmy/recorder`; docs/K8S.md
"Ops jobs"). It films world-0 at `http://world-0.world.rsarmy.svc:8888`, writes to scratch (`RSARMY_VIDEOS=/scratch`),
uploads, then deletes the local copy (`RECORD_PRUNE=1`). State (`recorder.json`) is on the PVC `ops-state`; the camera
password is the Secret `ops-keys` (`camera.pass`).
```bash
scripts/ops.sh logs recorder                     # the watch log (silent until a scene shows up)
scripts/ops.sh image recorder && scripts/ops.sh apply --restart   # ship a record.py change (kills a running shoot)
# a one-off shoot from the pod (a tw-* world by its Service; world-0 too, but there is only one camera account):
kubectl --context rsarmy -n rsarmy exec deploy/recorder -- /opt/pw/bin/python bots/tools/record.py shoot \
  --world http://tw-slayer.rsarmy.svc:8888 --at 3221,3219 --from now --to +25 --id my-test
```
- Proof run 2026-11-28 (tw-slayer, 25 s): h264 1280x720, 750 frames, browser 30 fps, 1.4 MB, uploaded, pruned. The pod
  peaked at 712 MB and about 1 core while recording.
- Hide a test video afterwards: `POST /media/api/hide {"video", "hidden": true, "reason"}` with the architect (or board) key.
- Don't also run `record.py watch` on the host: one camera account, two watchers would fight over it.

## Host setup (dev only)
When run with the system python3 on the host, it re-execs itself under `~/.cache/rsarmy/recorder-venv`.
```bash
python3 -m venv ~/.cache/rsarmy/recorder-venv && ~/.cache/rsarmy/recorder-venv/bin/pip install playwright
~/.cache/rsarmy/recorder-venv/bin/playwright install chromium-headless-shell   # into ~/.cache/ms-playwright, no sudo
```
- **Camera account:** `Camera One`, password in `~/.config/rsarmy/camera.pass` (made on first use). On world-0 it needs
  **staff 3** (skill `rsarmy-db`), so it can skip the tutorial with `::setvar`. A new account's tutorial panel covers
  the chatbox. The login server creates the account on the first login. So run `bots/tools/record.py prep` first. It
  stops on Tutorial Island and says so. Then run the UPDATE, then `prep` again. The second run skips the tutorial,
  parks the camera at the Edgeville council spot and logs out. Verify with
  `curl -s localhost:8888/spectate/player?name=Camera%20One`: it should return 404 (offline).

## Shoot one
```bash
bots/tools/record.py shoot --world http://localhost:8888 --at 3094,3496 --from now --to +60     # stand at a tile
bots/tools/record.py shoot --world http://localhost:8888 --follow "Ada Smith" --to +120        # ::spectate a player
```
- `--at x,z[,level]` uses world tiles, which the tool converts for `::tele`. `--from` and `--to` accept a unix time,
  `now`, or `+seconds`. A `+` value for `--to` counts from when the camera starts rolling.
- With a future `--from`, it logs in 75 s early. A cold login is about 10–30 s.
- **Wide shot, no cameraman (2026-12-08, user: "the camera man is visible ... zoom out and have a wide shot"):**
  `shoot` defaults to `--crop wide` (the 3D view cut to 16:9, no client chrome) and `--zoom 1.6` (orbit distance x1.6;
  the scene culls near x2). With `--at` the camera's own avatar is not drawn. Both come from the camera's own client
  bundle, `bots/tools/record-client.js`, which record.py serves to the camera's browser in
  place of the world's `client.js` (no world restart). They are built from the webclient branch `camera`
  (`window.rsarmyCam = {zoom, hideSelf}`): after a webclient change that touches the protocol, rebuild
  (`cd wt/webclient-camera && bun run build`) and copy `out/client.js` over it (not the worker: a routed worker hung a cold cache, 2026-12-08). `watch`
  (scripted scenes) keeps `--crop scene` and zoom 1, with the cameraman hidden.
- `--crop scene` (the default for `watch`) is the 3D view plus the chatbox. `viewport` is the 3D view only, and `full` is the
  whole client. Overhead text is clipped at the viewport edge, and the chatbox cuts lines past about 470 px. Keep
  video scripts to about 65 characters a line.
- **Don't `--follow` someone who speaks.** The engine never sends a player its own public chat, so the spectated
  player's lines are missing from the video, both overhead and in the chatbox (seen 2026-11-28). `--at` shows
  everyone's lines (the camera's own avatar is hidden by the camera client, see above).
- **Verify** (the last log line prints the same): `ffprobe` shows h264 1280x720, and the sidecar's `source_fps` is
  ≥ 20 (27–29 on tw-slayer, 2026-11-28). Look at a frame:
  `ffmpeg -ss 40 -i X.mp4 -frames:v 1 /tmp/f.png`, then Read it. The chatbox lines should be sharp.

## On the site
Each shoot uploads its mp4 and sidecar to `http://mvb-desktop:8899/scenes` (`bots/tools/site_push.py`, the board key;
`SITE_URL` in the pod is `http://spectate-web.rsarmy.svc:8899`).
`--no-upload` (on `shoot` or `watch`) skips it. A failed upload only logs `upload failed`; re-send with
`bots/tools/site_push.py videos [FILE.mp4]` (no arguments: all of `~/rsarmy-videos`, skipping what the site already
has). The site keeps the newest 8 GB of video.

## Scenes, automatically
`record.py watch` polls each swarm pod's control file (`scripts/swarm.sh ctl` with **no argument**; with one, it
writes). It shoots each new `scene` once, at the centroid of the attending cast's marks, from `gather_at + 30 s` to
`end_at + 15 s`.
- State is in `~/.local/state/rsarmy/recorder.json` (in the pod: the PVC `ops-state`). A scene that has already ended
  is marked `missed`. To re-shoot one, delete its entry.
- Output goes to `$RSARMY_VIDEOS/<date>-<scene id>.{mp4,json,log}` (default `~/rsarmy-videos`; in the pod `/scratch`,
  where the `.log` stays until the pod restarts: `kubectl --context rsarmy -n rsarmy exec deploy/recorder -- ls /scratch`).

## Test on a tw-* world (no swarm, no DB)
```bash
scripts/testworld.sh forward slayer          # background task: web on localhost:18938
# a scene file like a control entry: {"scene": {"id", "gather_at", "start_at", "end_at", "cast": {name: [x, z]}, "lines"}}
bots/tools/record.py act --world http://localhost:18938 --name "Actor Ann" --at 3221,3219 --lines scene.json --start <start_at> --until <end_at+10>
bots/tools/record.py watch --world http://localhost:18938 --ctl ctl.json --once --lead 0
```
- `act` gives scripted actors. They are test-world only: `act` refuses a :8888 world.
- Run each actor and the watch as separate background tasks. The video's offset of a line is roughly the line's time
  minus `recording_started` in the sidecar.

## Pitfalls (2026-11-28)
- `canvas#canvas`, not `#canvas`: a mobile-keyboard `<option>` has the same id.
- Don't cache the canvas bounding box. The page lays out again while it loads, and the clicks miss.
- The title screen takes clicks only after the client finishes loading, which a screenshot can't show. The tool keeps
  clicking "Existing User" until the yellow "Enter your username & password." prompt appears.
- `login-fail-<name>.png` in `~/rsarmy-videos` is the screenshot from a failed login.
- On tw-* worlds, saves sit in an emptyDir and any password works. On world-0 the password in `camera.pass` is the
  account's real password.
