import hashlib, os, pathlib, re, shutil, signal, subprocess, sys, time
main, fix, stage, engine, bins = map(pathlib.Path, sys.argv[1:6]); work = pathlib.Path(sys.argv[6]); cpu = sys.argv[7]
VERSION, bad = "0.2.99", []
def say(*a): print("RESULT", *a, flush=True)
def contents(p, scratch):
    scratch.mkdir(parents=True); run = lambda *c, **k: subprocess.run(c, check=True, cwd=scratch, capture_output=True, **k)
    if p.name == "repo":
        refs = run("ostree", f"--repo={p}", "refs", text=True).stdout.split()
        return {f"{r} {l.split()[-1]}": " ".join(l.split()[:-1]) for r in sorted(refs) if r.startswith("app/") for l in run("ostree", f"--repo={p}", "ls", "-R", "-C", r, text=True).stdout.splitlines()}
    if p.name.endswith(".xz"): run("tar", "-xf", str(p))
    elif p.name.endswith(".deb"): run("dpkg-deb", "-R", str(p), "x")
    elif p.name.endswith(".rpm"): run("sh", "-c", 'rpm2cpio "$1" | cpio -idm --quiet; rpm -qp --scripts --requires --provides "$1" > meta', "sh", str(p))
    else: p.chmod(0o755); run(str(p), "--appimage-extract")
    found = {}
    for f in sorted(scratch.rglob("*")):
        st = f.lstat(); found[str(f.relative_to(scratch))] = f"{oct(st.st_mode)} " + (os.readlink(f) if f.is_symlink() else hashlib.sha256(f.read_bytes()).hexdigest() if f.is_file() else "")
    return found
def command(tree, out, kind):
    c = [sys.executable, str(tree / "scripts/linux/package.py"), "--cpu", cpu, "--version", VERSION]
    if kind == "whole": return [*c, "--out", str(engine), "--app-lib", str(bins / "libardia_app_host.so"), "--update-verify", str(bins / "ardia-update-verify"), "--allow-host-glibc", "--fast", "--destination", str(out / "a.tar.xz")]
    if kind == "deb": return [*c, "--from-stage", str(stage), "--deb", str(out / "a.deb")]
    if kind == "repo": return [*c, "--from-stage", str(stage), "--flatpak-repo", str(out / "repo")]
    c += ["--from-stage", str(stage), "--destination", str(out / "a.tar.xz"), "--deb", str(out / "a.deb"), "--rpm", str(out / "a.rpm"), "--appimage", str(out / "a.AppImage")]
    if shutil.which("flatpak-builder"): c += ["--flatpak-repo", str(out / "repo")]
    return c + (["--fast"] if kind == "fast" else [])
def fresh(name):
    out = work / name; shutil.rmtree(out, ignore_errors=True); (out / "out").mkdir(parents=True); (out / "tmp").mkdir(); return out
def session(sid):
    rows = subprocess.run(["ps", "-A", "-o", "pid=,sid=,stat=,comm="], capture_output=True, text=True).stdout.splitlines()
    return [r.split(None, 3) for r in rows if r.split()[1] == str(sid) and not r.split()[2].startswith("Z")]
def normal(tree, name, kind):
    at = fresh(name); t = time.monotonic()
    r = subprocess.run(command(tree, at / "out", kind), env={**os.environ, "TMPDIR": str(at / "tmp")}, capture_output=True, text=True); took = time.monotonic() - t
    made = {p.name: contents(p, at / "unpacked" / p.name) for p in sorted((at / "out").iterdir())}
    said = sorted(re.sub(r"(ardia-[a-z]+-)\w{8}", r"\1X", re.split(r" built in |: done in ", line)[0].replace(str(at), "AT")) for line in (r.stdout + r.stderr).splitlines())
    say(f"normal {kind} {name}: exit {r.returncode}, {took:.1f} s, { {n: len(c) for n, c in made.items()} } entries, tmp left {os.listdir(at / 'tmp')}")
    if r.returncode: print(r.stdout[-1500:], r.stderr[-3000:], flush=True); bad.append(name)
    return r.returncode, made, said
def interrupt(tree, name, kind, whole_group, after):
    at = fresh(name)
    p = subprocess.Popen(command(tree, at / "out", kind), env={**os.environ, "TMPDIR": str(at / "tmp")}, stdout=open(at / "log", "w"), stderr=subprocess.STDOUT, start_new_session=True)
    time.sleep(after); running = sorted({r[3] for r in session(p.pid)}); half = sorted(x.name for x in (at / "out").iterdir())
    if p.poll() is not None: say(f"interrupt {name}: ended before the signal, exit {p.returncode}"); bad.append(name); return
    t = time.monotonic(); (os.killpg if whole_group else os.kill)(p.pid, signal.SIGINT)
    try: code = p.wait(timeout=180); took = f"{time.monotonic()-t:.1f} s"
    except subprocess.TimeoutExpired: code, took = None, "over 180 s"
    left = [r[3] for r in session(p.pid)]; files = sorted(x.name for x in (at / "out").iterdir()); tmp = os.listdir(at / "tmp")
    log = (at / "log").read_text(); done = [n for n, key in (("a.tar.xz", "tar.xz built"), ("a.deb", "deb built"), ("a.rpm", "rpm built"), ("a.AppImage", "AppImage built"), ("repo", "Flatpak repo built")) if "package.py: " + key in log]
    say(f"interrupt {name}: {'Ctrl-C to the group' if whole_group else 'SIGINT to Python only'} after {after} s with {running} running and {half} on disk -> exit {code} in {took}, processes left {left}, files left {files}, finished {done}, tmp left {tmp}")
    half_files = [f for f in files if f not in done]
    if tree == fix and (code != -signal.SIGINT or left or half_files or tmp): bad.append(name); print(log[-2500:], flush=True)
    try: os.killpg(p.pid, signal.SIGKILL)
    except OSError: pass
part = sys.argv[8]
if part == "normal":
    for kind in ("fast", "whole"):
        runs = [normal(tree, f"{who}-{kind}", kind) for who, tree in (("main", main), ("again", main), ("fix", fix))]
        for f in runs[0][1]:
            a, b, c = (r[1].get(f, {}) for r in runs); own = {k for k in a.keys() | b.keys() if a.get(k) != b.get(k)}; ours = {k for k in a.keys() | c.keys() if a.get(k) != c.get(k)}
            say(f"compare {kind} {f}: {len(a)} entries, main differs from itself in {sorted(own)[:6]}, fix differs from main in {sorted(ours)[:6]}")
            if ours - own: bad.append(f)
        a, b, c = (set(r[2]) for r in runs); say(f"compare {kind} messages: only main {sorted(a ^ b)[:4]}, only fix {sorted(c - a - b)[:4]}, missing in fix {sorted((a & b) - c)[:4]}")
        if c - a - b or (a & b) - c: bad.append("messages")
        if set(runs[0][1]) != set(runs[2][1]): bad.append("files")
else:
    for after in (3, 12):
        for whole_group in (True, False):
            for who, tree in (("main", main), ("fix", fix)): interrupt(tree, f"{who}-{after}-{'group' if whole_group else 'only'}", "slow", whole_group, after)
    for whole_group in (True, False):
        for kind, after in (("whole", 4), ("deb", 6), ("repo", 8)):
            for who, tree in (("main", main), ("fix", fix)): interrupt(tree, f"{who}-single-{kind}-{'group' if whole_group else 'only'}", kind, whole_group, after)
say("BAD " + str(bad) if bad else "ALL GOOD"); sys.exit(bool(bad))
