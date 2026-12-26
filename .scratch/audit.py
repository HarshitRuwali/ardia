import json, os, signal, subprocess, sys, time
main, fix = sys.argv[1:3]; bad = []; A = ".agents/skills/optimize-ci/scripts/audit.py"
def say(*a): print("RESULT", *a, flush=True)
args = ["--days", "1", "--sample-pr", "2", "--sample-main", "1", "--json"]
out = {}
for n, tree in (("main", main), ("fix", fix)):
    for attempt in range(8):
        time.sleep(100 if attempt or out else 0)
        r = subprocess.run([sys.executable, f"{tree}/{A}", *args], capture_output=True, text=True, timeout=400); out[n] = (r.stdout, r.stderr, r.returncode)
        if r.returncode == 0 or "403" not in r.stderr and "429" not in r.stderr: break
        say(f"{n}: GitHub refused attempt {attempt + 1}")
for n, (o, e, c) in out.items(): say(f"normal {n}: exit {c}, {len(o)} characters, {e[-200:]!r}"); c and bad.append(n)
if not bad:
    a, b = (json.loads(out[n][0]) for n in ("main", "fix")); differ = [k for k in a if a[k] != b.get(k)]
    say(f"normal output: {'identical' if a == b else 'differs in ' + str(differ)}, keys {'same' if a.keys() == b.keys() else 'DIFFERENT'}"); a.keys() != b.keys() and bad.append("keys")
def left(sid): return [r.split(None, 3)[3] for r in subprocess.run(["ps", "-A", "-o", "pid=,pgid=,stat=,comm="], capture_output=True, text=True).stdout.splitlines() if r.split()[1] == str(sid) and not r.split()[2].startswith("Z")]
for group in (True, True, False, False):
    for n, tree in (("main", main), ("fix", fix)):
        time.sleep(45); p = subprocess.Popen([sys.executable, f"{tree}/{A}", *args], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, start_new_session=True)
        time.sleep(1.5); busy = len(left(p.pid)) - 1; t = time.monotonic(); (os.killpg if group else os.kill)(p.pid, signal.SIGINT)
        try: _, e = p.communicate(timeout=120); took = f"{time.monotonic()-t:.1f} s"
        except subprocess.TimeoutExpired: took, e = "over 120 s", ""; os.killpg(p.pid, signal.SIGKILL); p.wait()
        now = left(p.pid); time.sleep(5); later = left(p.pid)
        say(f"interrupt {n}: {'Ctrl-C to the group' if group else 'SIGINT to Python only'} with {busy} gh running -> exit {p.returncode} in {took}, processes left {now}, after 5 s {later}, {len(e.splitlines())} lines on stderr")
        if n == "fix" and (p.returncode != -signal.SIGINT or later): bad.append("interrupt")
say("BAD " + str(bad) if bad else "ALL GOOD"); sys.exit(bool(bad))
