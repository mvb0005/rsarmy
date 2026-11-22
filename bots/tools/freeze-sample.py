#!/usr/bin/env python3
"""Where is a frozen rcarmy stuck? Thread samples, symbolized.

    bots/tools/freeze-sample.py symbolize <binary> [log]   symbolize the `freeze-sample` lines a FREEZE writes
                                                          (stdin or a log file: kubectl logs ... --previous, .tui/freeze.log)
    bots/tools/freeze-sample.py live [pod] [n]           sample a frozen pod NOW (default swarm-0, 4 samples per thread)
    bots/tools/freeze-sample.py ptrace <pid> [n]         (runs inside the debug container: what `live` executes)

Since 2026-11-22 the freeze watcher (bots/crates/swarm/src/locks.rs) signals the busy and tokio threads itself: each
writes `freeze-sample tid T ip 0x.. stack 0x.. ...` (offsets into the binary). `symbolize` turns those into function
names with addr2line, so use the binary that ran (`kubectl cp` it from /app/bots/target/release/rcarmy, or
`kubectl exec ... -- cat /proc/1/exe > rcarmy.bin` while it runs).

`live` is for a binary without the sampler, or a freeze it doesn't explain: it adds an ephemeral debug container
(`kubectl debug --profile=general`, the one way to get SYS_PTRACE in the pod; it stays in the pod spec until the pod
is recreated), copies this script in, ptrace-samples every running/tokio thread (ip + code addresses on its stack),
copies the binary out and symbolizes. First used on the BOTS freeze of 2026-11-22 (role::plan's endless pick loop).
"""
import ctypes, os, re, struct, subprocess, sys, tempfile, time

CTX = ["kubectl", "--context", "rsarmy", "-n", "rsarmy"]


def ptrace_sample(pid, n):
    libc = ctypes.CDLL(None, use_errno=True)
    libc.ptrace.restype = ctypes.c_long
    libc.ptrace.argtypes = [ctypes.c_long, ctypes.c_long, ctypes.c_void_p, ctypes.c_void_p]
    GETREGS, ATTACH, DETACH = 12, 16, 17

    class Regs(ctypes.Structure):
        _fields_ = [(f, ctypes.c_ulonglong) for f in ("r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax "
                                                       "rip cs eflags rsp ss fs_base gs_base ds es fs gs").split()]
    exe = os.readlink(f"/proc/{pid}/exe")
    rows = [l for l in open(f"/proc/{pid}/maps").read().splitlines() if l.endswith(exe)]
    lo = min(int(l.split("-")[0], 16) for l in rows)
    hi = max(int(l.split()[0].split("-")[1], 16) for l in rows)
    print(f"freeze-sample: binary {exe}")
    for t in sorted(os.listdir(f"/proc/{pid}/task"), key=int):
        st = open(f"/proc/{pid}/task/{t}/stat").read().rsplit(")", 1)[1].split()
        comm = open(f"/proc/{pid}/task/{t}/comm").read().strip()
        if st[0] != "R" and not comm.startswith("tokio"):
            continue
        tid = int(t)
        for _ in range(n):
            if libc.ptrace(ATTACH, tid, None, None) != 0:
                print(f"# attach {tid} failed: {os.strerror(ctypes.get_errno())}"); break
            os.waitpid(tid, 0x40000000)  # __WALL
            r = Regs(); libc.ptrace(GETREGS, tid, None, ctypes.byref(r))
            try:
                with open(f"/proc/{pid}/mem", "rb") as m:
                    m.seek(r.rsp); data = m.read(16384)
            except OSError:
                data = b""
            libc.ptrace(DETACH, tid, None, None)
            words = [struct.unpack_from("<Q", data, i)[0] for i in range(0, len(data) - 7, 8)]
            stack = " ".join(hex(w - lo) for w in words if lo < w < hi)
            print(f"[rcarmy] freeze-sample tid {tid} ({comm} {st[0]}) ip {hex(r.rip - lo)} stack {stack}")
            time.sleep(0.3)


def symbolize(binary, lines):
    names = {}
    def name(off):
        if off not in names:
            out = subprocess.run(["addr2line", "-f", "-C", "-e", binary, off], capture_output=True, text=True).stdout
            names[off] = (out.splitlines() or ["?"])[0][:140]
        return names[off]
    for l in lines:
        m = re.search(r"freeze-sample tid (\d+)(.*?) ip (0x[0-9a-f]+) stack ?(.*)", l)
        if not m:
            if "FREEZE" in l or "freeze-sample" in l: print(l.rstrip())
            continue
        tid, extra, ip, stack = m.groups()
        print(f"thread {tid}{extra}: at {name(ip)}")
        seen = []
        for off in stack.split()[:80]:
            f = name(off)
            # stack scanning finds stale words too: keep the order, drop repeats and non-functions
            if f not in ("??", "?") and (not seen or seen[-1] != f): seen.append(f)
        for f in seen[:40]: print(f"    {f}")


def live(pod, n):
    me = os.path.abspath(__file__)
    dbg = f"freezedbg{int(time.time()) % 100000}"
    img = subprocess.run(CTX + ["get", "pod", pod, "-o", "jsonpath={.spec.containers[?(@.name=='rcarmy')].image}"],
                         capture_output=True, text=True).stdout.strip()
    subprocess.run(CTX + ["debug", pod, f"--image={img}", "--image-pull-policy=Never", "--target=rcarmy",
                          "--profile=general", "-c", dbg, "--", "sleep", "3600"], check=True)
    for _ in range(30):
        if subprocess.run(CTX + ["exec", pod, "-c", dbg, "--", "true"], capture_output=True).returncode == 0: break
        time.sleep(1)
    subprocess.run(CTX + ["cp", me, f"{pod}:/tmp/freeze-sample.py", "-c", dbg], check=True)
    out = subprocess.run(CTX + ["exec", pod, "-c", dbg, "--", "python3", "/tmp/freeze-sample.py", "ptrace", "1", str(n)],
                         capture_output=True, text=True).stdout
    with tempfile.NamedTemporaryFile(suffix=".rcarmy", delete=False) as f:
        f.write(subprocess.run(CTX + ["exec", pod, "-c", "rcarmy", "--", "cat", "/proc/1/exe"], capture_output=True).stdout)
    print(f"# binary copied to {f.name}")
    symbolize(f.name, out.splitlines())


def main():
    a = sys.argv[1:]
    if not a: print(__doc__); sys.exit(2)
    if a[0] == "symbolize":
        symbolize(a[1], open(a[2]) if len(a) > 2 else sys.stdin)
    elif a[0] == "ptrace":
        ptrace_sample(int(a[1]), int(a[2]) if len(a) > 2 else 4)
    elif a[0] == "live":
        live(a[1] if len(a) > 1 else "swarm-0", int(a[2]) if len(a) > 2 else 4)
    else:
        print(__doc__); sys.exit(2)


if __name__ == "__main__":
    main()
