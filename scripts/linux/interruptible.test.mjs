import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { endGroup } from "../lib/end-group.mjs";
import { isAlive } from "../lib/pid.mjs";

const root = fileURLToPath(new URL("../..", import.meta.url));
const skip = process.platform === "win32";

const RUNNER = `
import importlib.machinery, importlib.util, os, pathlib, signal, subprocess, sys, tempfile, threading, time
root, tmp, busy_when, wakes = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), int(sys.argv[3]), sys.argv[4] == "wakes"
sys.dont_write_bytecode = True
sys.path.insert(0, str(root / "scripts/linux"))
import interruptible

busy = tmp / "busy"
busy.mkdir()
scratch = tmp / "scratch"
scratch.mkdir()


def load(path):
    path = root / path
    sys.path.insert(0, str(path.parent))
    loader = importlib.machinery.SourceFileLoader("script", str(path))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("script", loader))
    sys.modules["script"] = module
    loader.exec_module(module)
    return module


def child(*_, half=None, **__):
    if half:
        half.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["sh", "-c", '[ -z "$2" ] || echo half > "$2"; echo $$ > "$1/$$"; [ -n "$2" ] || exec sleep 40; while :; do echo half > "$2"; sleep 0.002; done 2>/dev/null', "sh", str(busy), str(half or "")], check=True)


def builder(*_, **options):
    with tempfile.TemporaryDirectory(dir=scratch):
        try:
            child(**options)
        finally:
            time.sleep(0.6)


def slow(*_, **__):
    (busy / f"job-{threading.get_ident()}").touch()
    time.sleep(40)


def interrupt():
    while len(list(busy.iterdir())) < busy_when:
        time.sleep(0.01)
    time.sleep(0.3)
    os.kill(os.getpid(), signal.SIGINT) if wakes else signal.raise_signal(signal.SIGINT)


signal.signal(signal.SIGINT, signal.default_int_handler)
threading.Thread(target=interrupt, daemon=True).start()
`;

async function interrupted(t, body, { jobs = 1, wakes = false, prepare = () => {} } = {}) {
  const tmp = mkdtempSync(join(tmpdir(), "interruptible-"));
  prepare(tmp);
  const script = join(tmp, "case.py");
  writeFileSync(script, `${RUNNER}\ndef case():\n${body.trim().split("\n").map((line) => `    ${line}`).join("\n")}\n\n\ninterruptible.run(case)\nprint("not interrupted")\n`);
  const run = spawn("python3", [script, root, tmp, String(jobs), wakes ? "wakes" : "missed"], { env: { ...process.env, PATH: `${join(tmp, "bin")}:${process.env.PATH}` }, detached: true, stdio: ["ignore", "pipe", "pipe"] });
  t.after(async () => {
    await endGroup(run);
    rmSync(tmp, { recursive: true, force: true });
  });
  let output = "";
  for (const stream of [run.stdout, run.stderr]) stream.on("data", (data) => { output += data; });
  const late = setTimeout(() => { output += "\nstill running after 20 s"; endGroup(run); }, 20_000);
  const closed = once(run, "close");
  const [, signal] = await once(run, "exit");
  clearTimeout(late);
  const alive = readdirSync(join(tmp, "busy")).filter((name) => /^\d+$/.test(name) && isAlive(Number(name)));
  await endGroup(run);
  await closed;
  assert.equal(signal, "SIGINT", output);
  assert.deepEqual(alive, [], `children left running: ${output}`);
  assert.deepEqual(readdirSync(join(tmp, "scratch")), [], `left behind: ${output}`);
  return { tmp, output };
}

const program = (tmp, name, body) => {
  mkdirSync(join(tmp, "bin"), { recursive: true });
  writeFileSync(join(tmp, "bin", name), `#!/bin/sh\n${body}\n`, { mode: 0o755 });
};
const slowXz = (tmp) => program(tmp, "xz", `echo half; echo $$ > "${tmp}/busy/$$"; exec sleep 40`);

const STAGED = `
script = load("scripts/linux/package.py")
staged = tmp / "staged"
(staged / "lib/ardia").mkdir(parents=True)
(staged / "lib/ardia/VERSION").write_text("1.0.0\\n")
script.linux_formats.build_deb = lambda root, path, *_: builder(half=path)
script.linux_formats.build_appimage = lambda root, path, *_: path.write_text("whole")
script.linux_formats.export_flatpak_repo_from_dir = lambda root, path, *_, **__: builder(half=path / "objects")
out = tmp / "out"
`;

test("Ctrl-C while packages are built stops the builders and leaves only finished packages", { skip }, async (t) => {
  const { tmp } = await interrupted(t, `${STAGED}
script.pack_staged(staged, out / "a.tar.xz", "1.0.0", deb=out / "a.deb", appimage=out / "a.AppImage", flatpak_repo=out / "repo")`, { jobs: 3, prepare: slowXz });
  assert.deepEqual(readdirSync(join(tmp, "out")), ["a.AppImage"]);
});

test("Ctrl-C the moment a package is marked ready keeps the package", { skip }, async (t) => {
  const { tmp } = await interrupted(t, `${STAGED}
class Ready:
    def __truediv__(self, name):
        return self
    def touch(self):
        raise KeyboardInterrupt
script.pack_staged(staged, version="1.0.0", appimage=out / "a.AppImage", ready_dir=Ready())`);
  assert.deepEqual(readdirSync(join(tmp, "out")), ["a.AppImage"]);
});

test("Ctrl-C while the only package is built stops it and leaves nothing", { skip }, async (t) => {
  const { tmp } = await interrupted(t, `${STAGED}
script.pack_staged(staged, version="1.0.0", deb=out / "a.deb")`, { wakes: true });
  assert.deepEqual(readdirSync(join(tmp, "out")), []);
});

const WORK_IN_PYTHON = {
  "audit.py waits for gh": `
script = load(".agents/skills/optimize-ci/scripts/audit.py")
script.gh_api = child
script.daily_run_counts(1)`,
  "a builder ignores the first signal": `
interruptible.STOP_SECONDS = 2
with interruptible.Pool(1) as pool:
    interruptible.result_of(pool.submit(subprocess.run, ["sh", "-c", 'trap "" TERM; echo $$ > "$1/$$"; while :; do sleep 0.1; done', "sh", str(busy)]))`,
  "a second Ctrl-C comes while it stops": `
interruptible.STOP_SECONDS = 2
def again():
    time.sleep(0.6)
    os.kill(os.getpid(), signal.SIGINT)
def stubborn():
    threading.Thread(target=again, daemon=True).start()
    subprocess.run(["sh", "-c", 'trap "" TERM INT; echo $$ > "$1/$$"; while :; do sleep 0.1; done', "sh", str(busy)])
with interruptible.Pool(1) as pool:
    interruptible.result_of(pool.submit(stubborn))`,
  "a builder leaves a child behind that ignores the first signal": `
interruptible.STOP_SECONDS = 2
(tmp / "stays").write_text('trap "" TERM; echo $$ > "$1/$$"; while :; do sleep 0.1; done')
with interruptible.Pool(1) as pool:
    interruptible.result_of(pool.submit(subprocess.run, ["sh", "-c", 'sh "$1" "$2" & wait', "sh", str(tmp / "stays"), str(busy)]))`,
  "a job is still being submitted": `
class Interrupted(set):
    def add(self, future):
        while not list(busy.iterdir()):
            time.sleep(0.01)
        raise KeyboardInterrupt
def falls_back():
    try:
        builder()
    except subprocess.CalledProcessError:
        builder(half=scratch / "package")
pool = interruptible.Pool(2)
pool.futures = Interrupted()
try:
    with pool:
        pool.submit(falls_back)
except KeyboardInterrupt:
    interruptible.stop_all(pool.working)
    (scratch / "package").unlink(missing_ok=True)
    raise`,
  "audit.py asks GitHub": `
script = load(".agents/skills/optimize-ci/scripts/audit.py")
script.gh_api = slow
script.daily_run_counts(1)`,
  "a pool whose job failed waits for the others": `
with interruptible.Pool(2) as pool:
    pool.submit(child)
    raise ValueError("a job failed")`,
};

for (const [name, body] of Object.entries(WORK_IN_PYTHON))
  test(`Ctrl-C ends the script while ${name}`, { skip }, async (t) => {
    await interrupted(t, body);
  });

test("a pool keeps order, passes errors on, cancels what a failed map left and keeps no finished result", { skip }, async (t) => {
  const { output } = await interrupted(t, `
ran = []
def work(n):
    ran.append(n)
    if n == 3:
        raise TimeoutError("three")
    time.sleep(0.01 * (3 - n % 3))
    return n
with interruptible.Pool(4) as pool:
    print(list(pool.map(work, [0, 1, 2])))
    late = pool.submit(work, 5)
    print([future.result() for future in interruptible.completed([late])])
print(len(pool.futures), len(pool.working))
try:
    with interruptible.Pool(1) as pool:
        for _ in pool.map(work, range(3, 60)):
            pass
except TimeoutError as error:
    print("raised", error, len(ran) < 60)
interruptible.result_of(interruptible.Pool(1).submit(slow))`);
  assert.equal(output, "[0, 1, 2]\n[5]\n0 0\nraised three True\n");
});
