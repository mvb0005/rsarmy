#!/usr/bin/env python3
"""The stewards' LIVE records (steward-<house>.json), shared by orders.py and requirements.py.

The records are written by the steward CronJob (every 10 min, in the cluster) onto the ops-state PVC
(/home/ops/.local/state/rsarmy). The copies in ~/.local/state/rsarmy on the host are stale since 2026-11-28 and must never
be read for a decision.

Read path (the most robust one, no new moving part):
  - inside the cluster (KUBERNETES_SERVICE_HOST set, the ops image): the PVC is mounted at steward.STATE, read the files.
  - on the host: ONE `kubectl exec deploy/recorder` that cats every steward-*.json and `date +%s` (the recorder Deployment
    is always running and mounts the same PVC; the CronJob pods are gone minutes after they run). The cluster's clock is
    the reference for staleness, so a skewed WSL clock cannot hide or fake an old record.
Fails loudly (StaleRecords) when a record's `now` is older than MAX_AGE (30 min): a dead steward CronJob must be seen, not
planned around. If the recorder pod is down the error says so (`scripts/ops.sh status`).
"""
import json, os, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
CLUSTER_STATE = "/home/ops/.local/state/rsarmy"
K = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]
MAX_AGE = 30 * 60
SEP = "@@@"


class LiveRecordError(RuntimeError):
    """no live records could be read"""


class StaleRecords(LiveRecordError):
    """a record is older than MAX_AGE"""


def in_cluster():
    return bool(os.environ.get("KUBERNETES_SERVICE_HOST"))


def parse_dump(text):
    """the exec output -> ({house: record}, cluster now). Format: `@@@<file>` then the JSON, and a last `@@@now <epoch>`."""
    recs, now, name, buf = {}, None, None, []

    def flush():
        if name and name.startswith("steward-") and name.endswith(".json"):
            body = "".join(buf).strip()
            if not body: raise LiveRecordError(f"{name} is empty on the PVC")
            try: recs[name[len("steward-"):-len(".json")]] = json.loads(body)
            except ValueError as e: raise LiveRecordError(f"{name} is not JSON ({e})")

    for line in text.splitlines(keepends=True):
        if line.startswith(SEP):
            flush()
            name, buf = line[len(SEP):].strip(), []
            if name.startswith("now "): now, name = int(name[4:]), None
        else:
            buf.append(line)
    flush()
    return recs, now


def _dump_from_pod():
    sh = (f"cd {CLUSTER_STATE} && for f in steward-*.json; do echo '{SEP}'\"$f\"; cat \"$f\"; echo; done; echo '{SEP}now '$(date +%s)")
    r = subprocess.run(K + ["exec", "deploy/recorder", "--", "sh", "-c", sh], capture_output=True, text=True, timeout=60)
    if r.returncode:
        raise LiveRecordError("cannot read the live steward records: kubectl exec deploy/recorder failed "
                              f"({r.stderr.strip()[-200:]}); is the recorder pod up? scripts/ops.sh status")
    return r.stdout


def _dump_local(state):
    out = []
    for f in sorted(os.listdir(state)):
        if f.startswith("steward-") and f.endswith(".json"):
            out.append(f"{SEP}{f}\n" + open(os.path.join(state, f)).read() + "\n")
    out.append(f"{SEP}now {int(time.time())}\n")
    return "".join(out)


def read_live(houses=None, max_age=MAX_AGE, strict=True, dump=None):
    """house -> record, every record fresh. `dump`: the exec text (tests). strict=False only warns on a stale record.
    Returns (records, ref_now)."""
    if dump is None:
        dump = _dump_local(os.path.expanduser("~/.local/state/rsarmy")) if in_cluster() else _dump_from_pod()
    recs, now = parse_dump(dump)
    now = now or int(time.time())
    if houses: recs = {h: r for h, r in recs.items() if h in houses}
    if not recs: raise LiveRecordError("no steward-*.json on the ops-state PVC")
    old = {h: now - int(r.get("now") or 0) for h, r in recs.items() if now - int(r.get("now") or 0) > max_age}
    if old:
        msg = ("STALE steward records (the steward CronJob is not writing): "
               + ", ".join(f"{h} {a // 60} min old" for h, a in sorted(old.items())) + f"; limit {max_age // 60} min. scripts/ops.sh logs steward")
        if strict: raise StaleRecords(msg)
        print("WARNING: " + msg, file=sys.stderr)
    return recs, now
