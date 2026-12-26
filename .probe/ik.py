import http.server, json, os, pathlib, shutil, signal, subprocess, sys, threading, time
engine, tag, wl = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3] == 'wayland'
PORT = int(os.environ['LAB_PORT'])
only = sys.argv[4].split(',') if len(sys.argv) > 4 else None
out = pathlib.Path(os.environ['LAB_OUT']) / tag; shutil.rmtree(out, ignore_errors=True); out.mkdir(parents=True)
data = pathlib.Path(os.environ['LAB_TMP'], 'data'); shutil.rmtree(data, ignore_errors=True); data.mkdir(mode=0o700)
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        n = self.path.strip('/').split('?')[0] or 'home'
        b = f'<!doctype html><meta charset=utf8><title>{n} page</title><body style="margin:0;font:22px sans-serif"><textarea id=t autofocus style="position:absolute;left:0;top:0;width:100vw;height:60vh;font:24px sans-serif">page text</textarea>'.encode()
        self.send_response(200 if 'favicon' not in n else 404); self.send_header('content-type', 'text/html'); self.send_header('content-length', str(len(b))); self.end_headers(); self.wfile.write(b)
srv = http.server.ThreadingHTTPServer(('127.0.0.1', PORT), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
def run(*a, **k): return subprocess.run(a, capture_output=True, text=True, timeout=k.pop('timeout', 20), **k)
def call(m, *p):
    r = run('ardia', 'call', '--data-dir', str(data), m, *p); return r.stdout + r.stderr
def shot(n):
    run('grim', str(out / f'{n}.png')) if wl else run('import', '-window', 'root', str(out / f'{n}.png'))
def k(chord, rest=.25):
    if wl:
        *mods, key = chord.split('+'); a = []
        for m in mods: a += ['-M', m]
        a += ['-s', '60', '-k', key, '-s', '120']
        for m in reversed(mods): a += ['-m', m]
        run('wtype', *a)
    else: run('xdotool', 'key', '--clearmodifiers', chord)
    time.sleep(rest)
def hold(mod, key, seconds):
    if wl: run('wtype', '-M', mod, '-s', '60', '-P', key, '-s', str(int(seconds * 1000)), '-p', key, '-m', mod)
    else: run('xdotool', 'keydown', mod, 'keydown', key); time.sleep(seconds); run('xdotool', 'keyup', key, 'keyup', mod)
def t(s, rest=.5):
    run('wtype', '-d', '30', s) if wl else run('xdotool', 'type', '--delay', '30', s)
    time.sleep(rest)
def setclip(s):
    subprocess.run(['wl-copy', '--type', 'text/plain;charset=utf-8'] if wl else ['xclip', '-selection', 'clipboard', '-i'], input=s, text=True, timeout=5, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(.25)
def getclip():
    try: r = run('wl-paste', '-n', timeout=4) if wl else run('xclip', '-selection', 'clipboard', '-o', timeout=4)
    except subprocess.TimeoutExpired: return '<timeout>'
    return r.stdout.strip('\n')
def click(x, y):
    if wl: run('swaymsg', 'seat', 'seat0', 'cursor', 'set', str(x), str(y)); run('swaymsg', 'seat', 'seat0', 'cursor', 'press', 'button1'); run('swaymsg', 'seat', 'seat0', 'cursor', 'release', 'button1')
    else: run('xdotool', 'mousemove', str(x), str(y), 'click', '1')
    time.sleep(.5)
rows = []
def ok(name, got, want):
    rows.append(got == want); print(f'{"PASS" if got == want else "FAIL"} {tag} {name}: got [{got}] want [{want}]', flush=True)
def field(): setclip('MARK'); k('ctrl+a'); k('ctrl+c'); return getclip()
def clear(): k('ctrl+a'); k('BackSpace')
def chords(w, native=False):
    clear(); setclip('pasted'); k('shift+Insert', .6); shot(f'{w}-paste'); ok(f'{w} Shift+Insert', field(), 'pasted')
    clear(); t('zoom'); setclip('old'); k('ctrl+a'); k('ctrl+Insert'); ok(f'{w} Ctrl+Insert', getclip(), 'zoom')
    clear(); t('trim'); setclip('old'); k('ctrl+a'); k('shift+Delete', .5); cut = getclip(); shot(f'{w}-cut'); t('x'); ok(f'{w} Shift+Delete', f'{cut}|{field()}', 'trim|x')
    clear(); setclip('keypad'); k('shift+KP_Insert', .6); ok(f'{w} Shift+keypad Insert', field(), 'keypad')
    clear(); setclip('letters'); k('ctrl+v', .6); ok(f'{w} Ctrl+V', field(), 'letters')
    clear(); setclip('plain'); k('ctrl+shift+v', .6); ok(f'{w} Ctrl+Shift+V', field(), 'plain')
    clear(); t('cutme'); setclip('old'); k('ctrl+a'); k('ctrl+x', .4); ok(f'{w} Ctrl+X', getclip(), 'cutme')
    clear(); t('ab'); setclip('old'); k('Home'); k('Delete'); ok(f'{w} Delete', field(), 'b')
    clear(); t('one two'); k('Home'); k('ctrl+Delete'); ok(f'{w} Ctrl+Delete', field().strip(), 'two')
    clear(); setclip('kept'); k('ctrl+Insert'); k('shift+Delete'); ok(f'{w} empty field leaves the clipboard', getclip(), 'kept')
    clear()
env = dict(os.environ, ARDIA_DATA_DIR=str(data), RUST_LOG='info')
args = [str(engine / 'chrome'), '--no-onboarding', '--no-sandbox', '--password-store=basic', '--disable-features=DisableLoadExtensionCommandLineSwitch'] + (['--ozone-platform=wayland', '--ardia-shared-wayland-display'] if wl else ['--ozone-platform=x11'])
if only and 'ntp' in only: args.append('--load-extension=' + os.environ['LAB_EXT'])
app = subprocess.Popen(args, env=env, stdout=open(out / 'app.log', 'w'), stderr=subprocess.STDOUT, start_new_session=True)
try:
    end = time.time() + 30
    while time.time() < end and '"started":true' not in call('status').replace(' ', ''): time.sleep(.4)
    time.sleep(2)
    for n in ('zebra-one', 'zebra-two', 'home'): call('new_tab', '-p', f'url=http://127.0.0.1:{PORT}/{n}'); time.sleep(1.5)
    shot('start')
    want = lambda n: only is None or n in only
    if want('omni'):
        click(900, 900); k('ctrl+l', .8); chords('omnibar'); k('Escape'); k('Escape')
    if want('hist'):
        for n in ('zebra-one', 'zebra-two'): call('new_tab', '-p', f'url=http://127.0.0.1:{PORT}/closed-{n}'); time.sleep(1.5); k('ctrl+w', .8)
        click(900, 900); k('ctrl+l', .8); t(f'closed-zebra', 1.2); k('Down', .3); k('Down', .6); shot('hist-chosen'); setclip('old'); k('shift+Delete', 1.2); shot('hist-removed'); ok('suggestion Shift+Delete leaves the clipboard', getclip(), 'old'); k('Escape'); k('Escape')
        click(900, 900); k('ctrl+l', .8); t('zebra', 1); shot('hist-again'); k('ctrl+a'); setclip('old'); k('shift+Delete', .6); shot('hist-cut'); ok('typed text selected Shift+Delete', getclip().startswith('zebra'), True); k('Escape'); k('Escape')
    if want('find'):
        click(900, 900); k('ctrl+f', 1); chords('find bar'); k('Escape')
    if want('page'):
        click(900, 300)
        k('ctrl+a'); setclip('old'); k('ctrl+Insert', .5); ok('page Ctrl+Insert', getclip(), 'page text')
        setclip('via insert'); k('ctrl+a'); k('shift+Insert', .5); setclip('old'); k('ctrl+a'); k('shift+Delete', .5); ok('page Shift+Insert then Shift+Delete', getclip(), 'via insert')
    if want('settings'):
        k('ctrl+comma', 2.5); shot('settings'); print(call('status')[:0], end='')
        x, y = [int(v) for v in os.environ.get('SETTINGS_AT', '416,214').split(',')]
        click(x, y); chords('settings search'); shot('settings-end')
    if want('hold'):
        for n in ('alpha/', 'alpha/one'): call('new_tab', '-p', f'url=http://127.0.0.1:{PORT}/{n}'); time.sleep(1.5); k('ctrl+w', .8)
        click(900, 900); k('ctrl+l', .8); t(f'127.0.0.1:{PORT}/alpha', 1); shot('hold-0'); k('ctrl+a'); k('BackSpace'); t(f'127.0.0.1:{PORT}/alpha/one', 1); k('End')
        for _ in range(3): k('shift+Left', .1)
        shot('hold-1'); hold('shift', 'Delete', 1.4); time.sleep(.6); shot('hold-3'); print(tag, 'after the hold', end=' '); ok('held Shift+Delete cuts once', getclip(), 'one'); print('hold clip', getclip(), 'field', field())
        k('Escape'); k('Escape'); click(900, 900); k('ctrl+l', .8); t(f'127.0.0.1:{PORT}/alpha', 1); shot('hold-4'); k('Escape'); k('Escape')
    if want('refuse'):
        gate = pathlib.Path(os.environ['LAB_GATE']); full = f'127.0.0.1:{PORT}/alpha/one'
        for n in ('alpha/', 'alpha/one'): call('new_tab', '-p', f'url=http://127.0.0.1:{PORT}/{n}'); time.sleep(1.5); k('ctrl+w', .8)
        click(900, 900); k('ctrl+l', .8)
        def select():
            k('ctrl+a'); k('BackSpace'); t(full, 1); k('End')
            for _ in range(3): k('shift+Left', .1)
            setclip('old')
        def still(name):
            gate.unlink(missing_ok=True); k('ctrl+c', .4); ok(f'{name}, clipboard refused: still selected', getclip(), 'one'); ok(f'{name}, clipboard refused: text kept', field(), full)
        select(); gate.touch(); k('ctrl+x', .5); still('Ctrl+X')
        select(); gate.touch(); k('shift+Delete', .5); shot('refuse-press'); still('Shift+Delete')
        select(); gate.touch(); hold('shift', 'Delete', 1.4); time.sleep(.4); shot('refuse-hold'); still('Shift+Delete held')
        select(); gate.touch(); threading.Timer(.9, lambda: gate.unlink(missing_ok=True)).start(); hold('shift', 'Delete', 2.2); time.sleep(.5); cut = getclip(); shot('refuse-lifted'); ok('Shift+Delete held while the clipboard frees up: cuts once', f'{cut}|{field()}', f'one|127.0.0.1:{PORT}/alpha/')
        k('Escape'); k('Escape'); click(900, 900); k('ctrl+l', .8); t(f'127.0.0.1:{PORT}/alpha', 1.2); shot('refuse-history'); k('Escape'); k('Escape')
    if want('ntp'):
        for how in ('straight', 'clicked', 'straight again'):
            for chord in ('shift+Insert', 'ctrl+v'):
                k('ctrl+t', 4)
                if how == 'clicked': click(70, int(os.environ.get('TAB_Y', '192')))
                setclip('from-clipboard'); k(chord, 1.4); shot(f'ntp-{how}-{chord.replace("+", "-")}'); ok(f'extension new tab, {how}, {chord}', field(), 'from-clipboard'); k('Escape'); k('Escape'); k('ctrl+w', .8)
        k('ctrl+t', 2.5); t('h', 1); shot('ntp-typed')
finally:
    print(f'{tag}: {sum(rows)} of {len(rows)} as wanted')
    os.killpg(app.pid, signal.SIGTERM)
    try: app.wait(8)
    except subprocess.TimeoutExpired: os.killpg(app.pid, signal.SIGKILL)
