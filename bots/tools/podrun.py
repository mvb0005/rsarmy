"""Run a bots/tools state tool inside every swarm pod, on that pod's own state, with THIS checkout's code.

    import podrun; podrun.dispatch(__file__)      # first thing in triage.py, fixes.py, quest-stuck.py

The army runs in swarm pods (scripts/swarm.sh: swarm-0, swarm-rc-0, swarm-wood-0, …). Off-pod, `dispatch` streams
the tools (STREAMED below) plus the commit graph (`git log`: sha, commit time, parents; the pods have no git) into
each Running `swarm-*-0` pod (only `$SWARM`'s, e.g. SWARM=swarm-rc) as a tar on stdin, runs the tool there on
`/app/.tui`, and prints each pod's output under a `===== <pod>` header. So a tool change is live the moment it is
saved: no image deploy (the image's /app/bots/tools copy is never run).

It never falls back to the host's `.tui` (stale since the army moved into pods; the watchdog read it once,
2026-11-22): no matching pod is an error. `RSARMY_LOCAL=1` runs on the host's `.tui` on purpose (replays).
"""
import io, os, subprocess, sys, tarfile, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
STREAMED = ["podrun.py", "q.py", "triage.py", "idle.py", "fixes.py", "quest-stuck.py", "desk-stats.py"]
COMMITS = "commits.txt"
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
# in the pod: unpack, run, clean up; the tool's exit code is the pod's
SH = 'd=$(mktemp -d) && tar -xf - -C "$d" || exit 9; t="$1"; shift; l="$1"; shift; RSARMY_IN_POD=1 RSARMY_STREAMED=1 timeout -k 3 "$l" python3 "$d/$t" "$@"; r=$?; rm -rf "$d"; exit $r'

def in_pod():
    return bool(os.environ.get("RSARMY_IN_POD"))

def state_root():
    """The dir holding `.tui`: /app in a pod; the main checkout on the host (worktrees share it, resolved via git)."""
    if in_pod(): return Path("/app")
    here = HERE.parents[1]
    try:
        common = subprocess.run(["git", "-C", str(here), "rev-parse", "--path-format=absolute", "--git-common-dir"],
                                capture_output=True, text=True, check=True).stdout.strip()
        return Path(common).parent
    except Exception:
        return here

def commit_graph_text(n=4000):
    try:
        return subprocess.run(["git", "-C", str(HERE), "log", "--all", f"-{n}", "--format=%H %ct %P"],
                              capture_output=True, text=True, check=True).stdout
    except Exception:
        return ""

_graph = None
def commits():
    """{sha: (commit time, [parent shas])}, full 40-char shas: from the streamed commits.txt, else git."""
    global _graph
    if _graph is None:
        f = HERE / COMMITS
        text = f.read_text() if f.exists() else commit_graph_text()
        _graph = {}
        for l in text.splitlines():
            p = l.split()
            if len(p) >= 2: _graph[p[0]] = (int(p[1]), p[2:])
    return _graph

def resolve(sha):
    """A full sha for an abbreviated one (None when unknown or ambiguous)."""
    sha = (sha or "").strip().lower()
    if len(sha) < 7: return None
    hits = [s for s in commits() if s.startswith(sha)]
    return hits[0] if len(hits) == 1 else None

_anc = {}
def contains(running, fix):
    """True / False: does commit `running` include commit `fix`; None when either is unknown to the graph."""
    r, f = resolve(running), resolve(fix)
    if not r or not f: return None
    if r not in _anc:
        seen, todo, g = set(), [r], commits()
        while todo:
            c = todo.pop()
            if c in seen: continue
            seen.add(c); todo.extend(p for p in g.get(c, (0, []))[1] if p in g)
        _anc[r] = seen
    return f in _anc[r]

def pods():
    r = subprocess.run(K + ["get", "pods", "-o", "jsonpath={range .items[?(@.status.phase=='Running')]}{.metadata.name}{'\\n'}{end}"],
                       capture_output=True, text=True, timeout=30)
    if r.returncode != 0: sys.exit(f"kubectl get pods failed: {r.stderr.strip()[:300]}")
    want = os.environ.get("SWARM")
    return [p for p in r.stdout.split() if p.startswith("swarm-") and p.endswith("-0") and (not want or p == want + "-0")]

def bundle():
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tf:
        for n in STREAMED:
            if (HERE / n).exists(): tf.add(HERE / n, arcname=n)
        g = commit_graph_text().encode()
        ti = tarfile.TarInfo(COMMITS); ti.size = len(g); tf.addfile(ti, io.BytesIO(g))
    return buf.getvalue()

def dispatch(file):
    """Off-pod: run `file` in each swarm pod and exit. In a pod (or RSARMY_LOCAL=1): return and run here."""
    if in_pod() or os.environ.get("RSARMY_LOCAL"): return
    ps = pods()
    if not ps:
        sys.exit(f"no Running swarm pod matched (SWARM={os.environ.get('SWARM', '<all>')}); refusing to read the host's "
                 "stale .tui (RSARMY_LOCAL=1 forces it, for replays only)")
    data, rc = bundle(), 0
    # per-pod cap and a total budget under the watchdog's 600 s kill (3 pods x 240 s overran it: no TIMEOUT line ever printed)
    limit = int(os.environ.get("POD_TIMEOUT", "170"))
    budget = int(os.environ.get("POD_BUDGET", "520"))
    T0 = time.time()
    for p in ps:
        print(f"===== {p}", flush=True)
        t0 = time.time()
        lim = max(10, min(limit, budget - (t0 - T0)))
        # one pod's hang (a metrics.db lock wait, a cold 2 GB scan) must not starve the pods after it
        pr = subprocess.Popen(K + ["exec", "-i", p, "-c", "rcarmy", "--", "sh", "-c", SH, "sh", os.path.basename(file), str(int(lim))] + sys.argv[1:],
                              stdin=subprocess.PIPE, start_new_session=True)
        try:
            pr.communicate(data, timeout=lim + 8)
            r = pr.returncode
            if r == 124: print(f"===== {p}: TIMEOUT after {lim:.0f} s (killed in the pod)", flush=True)
        except subprocess.TimeoutExpired:
            try: os.killpg(pr.pid, 9)
            except OSError: pr.kill()
            pr.wait()
            print(f"===== {p}: TIMEOUT after {lim:.0f} s", flush=True)
            r = 124
        print(f"===== {p}: {time.time() - t0:.0f} s", flush=True)
        rc = rc or r
    sys.exit(rc)
