import os,sys,time,json,shutil,subprocess as sp,threading,http.server,glob
from urllib.parse import unquote
_,engine,out,num=sys.argv[:4]; D=os.environ['PRIVATE_DISPLAY']
if D in('',':0'): raise SystemExit('refusing display '+repr(D))
LAB=os.path.dirname(os.path.abspath(__file__)); Q=os.path.expanduser('~/.local/state/second-save/wlroot/usr'); shutil.rmtree(out,ignore_errors=True); os.makedirs(out); P=9000+int(num)
W=f'/tmp/wl{num}'; shutil.rmtree(W,ignore_errors=True)
for p in ('h','r','d'): os.makedirs(f'{W}/{p}',0o700)
os.chmod(W,0o700)
env={k:v for k,v in os.environ.items() if k not in('WAYLAND_DISPLAY','XAUTHORITY')}; env.update(DISPLAY=D,HOME=W+'/h',XDG_RUNTIME_DIR=W+'/r',XDG_CONFIG_HOME=W+'/h/.config')
hits=[]
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        hits.append(s.path); s.send_response(200); s.send_header('content-type','text/html'); s.end_headers()
        s.wfile.write(b'''<title>edit</title><body style="margin:0"><textarea autofocus style="width:100vw;height:95vh" oninput="fetch('/typed?'+encodeURIComponent(this.value))"></textarea>''')
    def log_message(s,*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1',P),H).serve_forever,daemon=True).start()
j=json.load(open(LAB+'/session.json')); j['tabs'][0].update(url=f'http://127.0.0.1:{P}/edit',title='edit'); 
t=j['tabs'][0]
for i in range(2,9): q=dict(t,id=f'{t["id"]}{i}',title=f'edit {i}'); j['tabs'].append(q); j['windows'][0]['tabIds'].append(q['id'])
json.dump(j,open(W+'/d/session.json','w')); shutil.copy(LAB+'/onboarding.json',W+'/d')
open(W+'/app.sh','w').write(f'#!/bin/sh\nunset LD_LIBRARY_PATH DISPLAY\nexec env XDG_SESSION_TYPE=wayland DBUS_SESSION_BUS_ADDRESS=disabled: ARDIA_DATA_DIR={W}/d RUST_LOG=info {engine}/chrome --no-onboarding --ardia-shared-wayland-display --ozone-platform=wayland --no-sandbox --password-store=basic >{out}/app.log 2>&1\n'); os.chmod(W+'/app.sh',0o755)
open(W+'/sway.conf','w').write(f'xwayland disable\nfocus_follows_mouse no\noutput * resolution 1600x1000\nfor_window [title=".*"] border none, floating enable\nexec {W}/app.sh\n')
E={**env,'PATH':f'{Q}/bin:'+env['PATH'],'LD_LIBRARY_PATH':f'{Q}/lib/x86_64-linux-gnu'}
S=sp.Popen([Q+'/bin/sway','-c',W+'/sway.conf'],env={**E,'WLR_BACKENDS':'x11','WLR_RENDERER':'pixman','WLR_X11_OUTPUTS':'1'},stdout=open(out+'/sway.log','w'),stderr=sp.STDOUT,start_new_session=True)
def msg(*a):
    k=glob.glob(W+'/r/sway-ipc.*'); r=sp.run([Q+'/bin/swaymsg','-s',k[0],*a],env=E,capture_output=True,text=True,timeout=5).stdout if k else '{}'; return json.loads(r or '{}')
def nodes():
    r=[]
    def go(n):
        if n.get('pid') and n.get('type')in('con','floating_con'): r.append(n)
        for c in n.get('nodes',[])+n.get('floating_nodes',[]): go(c)
    go(msg('-t','get_tree')); return r
def until(f,t=3):
    e=time.time()+t
    while time.time()<e:
        if f(): return True
        time.sleep(.03)
    return bool(f())
def xdo(*a): sp.run(['xdotool',*map(str,a)],env=env,check=True)
names=lambda: [n['name'] for n in nodes()]
focus=lambda: next((n['name'] for n in nodes() if n['focused']),'none')
BAR='Search with Little Ardia'; bar=lambda: BAR in names()
typed=lambda: next((unquote(h[7:]) for h in reversed(hits) if h.startswith('/typed?')),'')
def shot(n): sp.run(['import','-window','root',f'{out}/{n}.png'],env=env)
def press(): xdo('keydown','ctrl','keydown','alt','keydown','k','sleep','.02','keyup','k','keyup','alt','keyup','ctrl')
def say(k,ok,i=''): print(f"wayland   {k:34} {'ok  ' if ok else 'FAIL'} {i}",flush=True)
try:
    if not until(lambda: 'edit' in str(names()) or '/edit' in hits,40): say('start',False,str(names())); raise SystemExit(1)
    time.sleep(3); xdo('mousemove',800,600,'click',1); time.sleep(.3); xdo('type','ab'); until(lambda: typed()=='ab',2); say('start, page typed into',typed()=='ab',f'{names()} focus {focus()}')
    sp.run(['xset','r','rate','300','25'],env=env)
    def tabs(): return len(json.load(open(W+'/d/session.json'))['tabs'])
    def page():
        n=next((n for n in nodes() if n['name']!='Settings'),None)
        if n: msg(f"[con_id={n['id']}] focus"); time.sleep(.2)
    def opened():
        page(); xdo('key','ctrl+comma'); ok=until(lambda:'Settings' in names() and focus()=='Settings',4); time.sleep(.7); return ok
    def closed(k,o,extra=True,info=''):
        c=until(lambda:'Settings' not in names(),4); time.sleep(2.5); say(k,o and c and extra and tabs()==N and typed()=='ab',f'opened {o}, closed {c}, tabs {N} -> {tabs()}, page text {typed()!r}, focus {focus()} {info}')
    PRESS=bool(os.environ.get('PRESS')); N=tabs(); o=opened(); shot('open'); xdo('keydown','ctrl','keydown','w','sleep','.08','keyup','w','keyup','ctrl'); closed('tap',o)
    o=opened(); xdo('keydown','ctrl','keydown','w'); time.sleep(2.5); h='Settings' in names(); xdo('keyup','w','keyup','ctrl'); closed('held 2.5 s',o,h!=PRESS,f'open while held {h}')
    o=opened(); xdo('key','ctrl+f'); time.sleep(.2); xdo('keydown','ctrl','keydown','w'); time.sleep(.8); xdo('keyup','ctrl','sleep','.7','keyup','w'); closed('Ctrl up first, in the search field',o)
    if not PRESS:
        o=opened(); xdo('keydown','ctrl','keydown','w'); time.sleep(.1); page(); time.sleep(.3); xdo('keyup','w','keyup','ctrl'); time.sleep(3); h='Settings' in names(); say('focus taken with the key down, Settings stays',o and h and tabs()==N and typed()=='ab',f'open {h}, tabs {tabs()}')
        n=next(n for n in nodes() if n['name']=='Settings'); msg(f"[con_id={n['id']}] focus"); time.sleep(.3); xdo('keydown','ctrl','keydown','w','sleep','.08','keyup','w','keyup','ctrl'); closed('  and the next press closes it',h)
    else:
        page(); xdo('key','ctrl+comma'); until(lambda:'Settings' in names(),4); time.sleep(.5); page(); xdo('keydown','ctrl','keydown','w'); time.sleep(.6); x=next((n for n in nodes() if n['name']=='Settings'),None)
        if x: msg(f"[con_id={x['id']}] focus")
        time.sleep(1.2); m=tabs(); h='Settings' in names(); xdo('keyup','w','keyup','ctrl'); time.sleep(2.5); say('held since the browser, Settings stays',h and 'Settings' in names(),f'open {h}, tabs {N} -> {m} -> {tabs()}')
finally:
    os.killpg(S.pid,15); time.sleep(.5)
