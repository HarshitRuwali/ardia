def call(*a):
    r=sp.run([os.path.expanduser('~/.local/bin/ardia'),'call','--data-dir',data,*a],env={**env,'ARDIA_DATA_DIR':data},capture_output=True,text=True,timeout=15); return r.stdout or r.stderr
def saved():
    try: return json.loads(call('state'))
    except Exception: return {}
def typed(): return [__import__('urllib.parse').parse.unquote(h[7:]) for h in hits if h.startswith('/typed?')][-1:] or ['']
def rate(a,b): sp.run(['xset','r','rate',str(a),str(b)],env=env)
def mains(): return sum(1 for n,w in tops() if n not in('otherapp','thirdapp','Settings',BAR) and w.get_geometry().width>500)
def has(n='Settings'): return any(m==n for m,_ in tops())
def front(where):
    g=MAIN.translate_coords(root,0,0); x,y=abs(g.x),abs(g.y)
    if wm not in('none','sway'): sp.run(['xdotool','windowactivate',str(MAIN.id)],env=env,stderr=sp.DEVNULL); time.sleep(.2)
    click(x+(95 if where=='sidebar' else 600),y+(800 if where=='sidebar' else 500)); time.sleep(.2)
def settings(where):
    front(where); xdo('key','ctrl+comma')
    if not until(has,4): return None
    time.sleep(.7); s=win('Settings')
    if wm not in('none','sway'): sp.run(['xdotool','windowactivate',str(s.id)],env=env,stderr=sp.DEVNULL); time.sleep(.2)
    if wm=='none': g=s.translate_coords(root,0,0); click(abs(g.x)+450,abs(g.y)+14); s.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync(); time.sleep(.2)
    if not until(lambda: focus()=='Settings',2): print('SETUP Settings has no focus:',focus(),flush=True)
    return s
def tabs():
    r=call('tabs'); 
    try: j=json.loads(r)
    except Exception: return r[:200]
    j=j.get('tabs',j) if isinstance(j,dict) else j; return len(j)
if want and 'setclose-look' in want:
    print(call('status')[:600]); print(sp.run([os.path.expanduser('~/.local/bin/ardia'),'methods','--data-dir',data],env={**env,'ARDIA_DATA_DIR':data},capture_output=True,text=True).stdout[:6000])
    s=settings('page'); g=s.get_geometry(); o=s.translate_coords(root,0,0); print('settings',abs(o.x),abs(o.y),g.width,g.height,'focus',focus()); shot('settings')
    xdo('key','ctrl+w'); time.sleep(1); print('ctrl+w: settings open',has(),flush=True); shot('after-w')
    xdo('key','ctrl+shift+w'); time.sleep(1); print('ctrl+shift+w: settings open',has(),'main windows',mains(),flush=True)
if want and 'setclose-shift' in want:
    rate(300,25)
    for w in ('page','sidebar'):
        if not mains(): break
        s=settings(w); xdo('keydown','ctrl','keydown','shift','keydown','w'); time.sleep(2); xdo('keyup','w','keyup','shift','keyup','ctrl'); time.sleep(.6); print(f'{wm} ctrl+shift+w held 2 s, focus was {w}: settings open {has()}, main windows {mains()}',flush=True); shot('shift-'+w)
def count():
    r=sp.run([os.path.expanduser('~/.local/bin/ardia') if GIVEN else 'true','call','--data-dir',data,'status'],env={**env,'ARDIA_DATA_DIR':data},capture_output=True,text=True,timeout=15).stdout if GIVEN else ''
    for l in r.splitlines():
        if l.startswith('tabs:'): return int(l.split()[1])
    try: j=json.load(open(data+'/session.json')); return len(j['tabs'])
    except Exception: return -1
def settled():
    if not GIVEN: time.sleep(2.5)
    return count()
def focus_in(s,spot):
    g=s.translate_coords(root,0,0); x,y=abs(g.x),abs(g.y)
    if spot=='title': click(x+450,y+14)
    if spot=='blank': click(x+870,y+600)
    if spot=='search': xdo('key','ctrl+f'); time.sleep(.2); xdo('type','--delay','20','tab'); time.sleep(.3)
SH=['shift'] if os.environ.get('SHIFT') else []; ORDER=os.environ.get('FIRST','ctrl')
def wdown(): xdo('keydown','ctrl',*[a for m in SH for a in('keydown',m)],'keydown','w')
def ups(ks): return [a for k in ks for a in('keyup',k)]
def wup(ctrl_first=False):
    mods=['ctrl']+SH
    if ctrl_first: a=[ORDER] if ORDER in mods else ['ctrl']; xdo(*ups(a),'sleep','.7',*ups(['w']),*ups([m for m in mods if m not in a]))
    else: xdo(*ups(['w']+mods))
def tap(): wdown(); xdo('sleep','.08'); wup()
PRESS=bool(os.environ.get('PRESS'))
FIX=os.environ.get('EXPECT','fix')=='fix'
WINS=1
def closed(what,n,t,extra=True,info=''):
    ok=until(lambda: not has(),4); time.sleep(.5); c=settled(); say(what,ok and c==n and mains()==WINS and typed()[0]==t and extra,f'closed {ok}, tabs {n} -> {c}, windows {mains()}, page text changed {typed()[0]!=t}{(' to '+repr(typed()[0])) if typed()[0]!=t else ''}, focus {focus()} {info}')
if want and 'setclose-tap' in want:
    for w in ('page','sidebar'):
        for spot in ('opened','title','blank','search'):
            s=settings(w); 
            if s is None: say(f'settings opens, {w}',False); continue
            n=count(); t=typed()[0]; focus_in(s,spot); shot(f'tap-{w}-{spot}'); tap(); closed(f'tap, {spot}, from {w}',n,t); 
            if has(): break
if want and 'setclose-hold' in want:
    for delay,r in ((300,25),(120,60)):
        rate(delay,r)
        for w in ('page','sidebar'):
            s=settings(w); n=count(); t=typed()[0]; wdown(); time.sleep(2.5); o=has(); wup(); closed(f'held 2.5 s, {r}/s, from {w}',n,t,o!=PRESS,f'open while held {o}')
            s=settings(w); n=count(); t=typed()[0]; focus_in(s,'search'); wdown(); time.sleep(1); wup(ctrl_first=True); u=typed()[0]; w_only=PRESS and set(u[len(t):])<=set('w') and u.startswith(t); closed(f'Ctrl up first, {r}/s, from {w}',n,u if w_only else t,True,f'typed behind {len(u)-len(t)} w')
if want and 'setclose-lost' in want:
    rate(300,25)
    def grab():
        g=display.Display(); r=g.screen().root; q=r.grab_keyboard(False,X.GrabModeAsync,X.GrabModeAsync,X.CurrentTime); g.sync(); return g,q
    def stays(what,s,n,t,info=''):
        e=time.time()+3.2; o=True
        while time.time()<e: o=o and has(); time.sleep(.05)
        ok=o and count()==n and typed()[0]==t
        if wm!='none': sp.run(['xdotool','windowactivate',str(s.id)],env=env,stderr=sp.DEVNULL)
        else: s.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync()
        until(lambda: focus()=='Settings',2); time.sleep(.2); say(what+', Settings stays 3 s',ok,f'open {o}, tabs {n} -> {count()}, focus {focus()} {info}')
        tap(); closed('  and the next press closes it',n,t,o)
    s=settings('sidebar'); n=count(); t=typed()[0]; wdown(); time.sleep(.1); g,q=grab(); wup(); time.sleep(.2); g.ungrab_keyboard(X.CurrentTime); g.sync(); g.close(); stays('release eaten by a grab',s,n,t,f'grab {q}')
    s=settings('sidebar'); n=count(); t=typed()[0]; wdown(); time.sleep(.1); win('otherapp').set_input_focus(X.RevertToParent,X.CurrentTime); d.sync(); time.sleep(.1); wup(); stays('focus taken by another app',s,n,t)
    s=settings('sidebar'); n=count(); g,q=grab(); wdown(); wup(); g.ungrab_keyboard(X.CurrentTime); g.sync(); g.close(); time.sleep(3); say('press eaten by a grab closes nothing',has(),f'open {has()}'); t=typed()[0]; tap(); closed('the next press after that',n,t)
if want and 'setclose-again' in want:
    rate(300,25); bad=[]; N=16
    for i in range(N):
        gap=(0,.03,.1,.3)[i%4]; s=settings('page'); n=count(); tap(); time.sleep(gap); 
        ok=until(lambda: not has(),2); time.sleep(.25); c=count()
        if not ok or c!=n: bad.append((i,gap,ok,n,c))
    say(f'open and close {N} times',not bad,str(bad[:4]))
if want and 'setclose-keys' in want:
    s=settings('page'); n=count(); t=typed()[0]; xdo('key','ctrl+w'); time.sleep(.8); say('Ctrl+W after a changed shortcut',has(),f'open {has()}')
    o=has(); xdo('key','ctrl+shift+y'); closed('the changed shortcut closes it',n,t,o,f'open before {o}')
if want and 'setclose-others' in want:
    for k in ('ctrl+q','F11','ctrl+m','ctrl+n','ctrl+t','ctrl+shift+k','ctrl+super+w'):
        if not mains() and not has(): print('app gone before',k,flush=True); break
        if not has(): settings('page')
        a=[x for x,_ in tops() if x not in('otherapp','thirdapp')]; c=count(); xdo('key',k); time.sleep(1.2); shot('other-'+k.replace('+','-')); print('KEY',k,'windows',a,'->',[x for x,_ in tops() if x not in('otherapp','thirdapp')],'tabs',c,'->',count(),'focus',focus(),flush=True)
if want and 'setclose-roll' in want:
    rate(300,25)
    for w in ('page','sidebar'):
        s=settings(w); n=count(); t=typed()[0]; xdo('key','ctrl+f'); time.sleep(.2); xdo('keydown','o','sleep','.1'); wdown(); xdo('sleep','.1','keyup','o'); time.sleep(1.8); o=has(); wup(); closed(f'another key let go while held, from {w}',n,t,o!=PRESS,f'open while held {o}')
if want and 'setclose-film' in want:
    rate(300,25); run('keys','python3',LAB+'/keys.py'); s=settings('page'); shot('film-0'); sp.run(os.environ['FILM'].split()); time.sleep(1)
    n=count(); xdo('keydown','ctrl','keydown','w','sleep','.12','keyup','w','keyup','ctrl'); time.sleep(1.5); shot('film-1'); print('film tap: Settings open',has(),'tabs',n,'->',count(),flush=True)
    if not has(): s=settings('page'); time.sleep(.6)
    wdown(); time.sleep(2); wup(); time.sleep(1.5); shot('film-2'); print('film held: Settings open',has(),'tabs',n,'->',count(),'browser windows',mains(),flush=True)

if want and 'setclose-first' in want:
    rate(120,60)
    for i in range(8):
        s=settings('sidebar'); n=count(); t=typed()[0]; focus_in(s,'search'); a=(focus(),typed()[0]==t); wdown(); time.sleep(.8); o=has(); xdo('keyup','ctrl'); time.sleep(.5); p=has(); xdo('keyup','w'); closed(f'Ctrl up first, 60/s, {i}',n,t,o and p,f'before the press {a}, open while held {o}, after Ctrl {p}')
if want and 'setclose-trace' in want:
    rate(120,60); stuck=0; T=open(f'{out}/trace.log','a',buffering=1); lost=0
    e=time.time()+float(os.environ.get('SECS','38')); i=0
    while time.time()<e and mains():
        s=settings('sidebar'); n=count(); T.write(f'{time.time():.3f} === {i} press focus {focus()}\n'); wdown(); x=time.time()+.9
        while time.time()<x and has(): time.sleep(.01)
        o=has(); T.write(f'{time.time():.3f} === {i} open {o}\n'); wup(); shut=until(lambda: not has(),2); stuck+=not shut; time.sleep(.3); c=count(); lost+=c!=n; i+=1
        if o==PRESS or c!=n: print(f'TRACE {i-1} open while held {o}, tabs {n} -> {c}',flush=True)
    say('holds at 60 repeats a second',lost==0 and stuck==0,f'{i} holds, {lost} lost tabs, {stuck} left Settings open')

if want and 'setclose-many' in want:
    rate(120,60); front('page')
    for _ in range(2): k=mains(); xdo('key','ctrl+n'); until(lambda: mains()>k,5); time.sleep(.8)
    k=mains(); WINS=k; bad=[]; e=time.time()+float(os.environ.get('SECS','30')); i=0
    while time.time()<e and mains()==k:
        s=settings('sidebar'); n=count(); wdown(); time.sleep(.9); o=has(); wup(i%2==1); until(lambda: not has(),2); time.sleep(.4); i+=1
        if has() or o==PRESS or mains()!=k or count()!=n: bad.append((i,'open while held',o,'windows',k,mains(),'tabs',n,count()))
    say(f'held with {k} browser windows behind',not bad and k==3,f'{i} holds, {bad[:3]}')
if want and 'setclose-start' in want:
    rate(300,25); front('page')
    for _ in range(3): k=mains(); xdo('key','ctrl+n'); until(lambda: mains()>k,5); time.sleep(.8)
    k=mains(); wdown(); time.sleep(2); wup(); time.sleep(.8); print(f'START {wm} {"Ctrl+Shift+W" if SH else "Ctrl+W"} held 2 s in a browser window: browser windows {k} -> {mains()}',flush=True); shot('start-held')
if want and 'setclose-since' in want:
    rate(300,25)
    for w in ('page','sidebar'):
        s=settings(w)
        if wm!='none': xdo('windowmove',s.id,1010,250); time.sleep(.4)
        front(w); b=focus(); n=count(); wdown(); time.sleep(.6)
        if wm=='none': s.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync()
        else: sp.run(['xdotool','windowactivate',str(s.id)],env=env,stderr=sp.DEVNULL)
        got=until(lambda: focus()=='Settings',1.5); time.sleep(1.2); m=count(); o=has(); wup(); time.sleep(.5); c=count(); say(f'held since the browser {w}, Settings stays',b!='Settings' and got and o and has() and m<n,f'began in {b}, Settings got the keyboard {got}, open {o}, after the release {has()}, tabs {n} -> {m} -> {c}')
        t=typed()[0]
        if has(): tap(); closed('  and the next press closes it',c,t)

def at_settings(s,x,y): g=s.translate_coords(root,0,0); click(abs(g.x)+x,abs(g.y)+y); time.sleep(.6)
if want and 'setclose-find' in want:
    s=settings('page'); at_settings(s,800,160); shot('find-menu'); xdo('key','Escape'); time.sleep(.4); at_settings(s,75,302); time.sleep(.6); shot('find-shortcuts')
if want and 'setclose-more' in want:
    rate(300,25)
    s=settings('page'); n=count(); t=typed()[0]; at_settings(s,800,160); shot('more-menu'); tap(); closed('tap with a dropdown open',n,t)
    if has(): xdo('key','Escape'); time.sleep(.3)
    s=settings('page'); n=count(); at_settings(s,75,302); at_settings(s,833,334); shot('more-dialog'); tap(); time.sleep(.8); shot('more-dialog-after'); say('tap with a question open',count()==n,f'Settings open {has()}, tabs {n} -> {count()}')
    if has(): xdo('key','Escape'); time.sleep(.5); tap(); until(lambda: not has(),2)
    for secs in (.1,1.5):
        s=settings('page'); n=count(); at_settings(s,75,302); at_settings(s,469,334); xdo('key','ctrl+a'); xdo('type','--delay','30','close tab'); time.sleep(1.2); shot(f'more-found-{secs}'); at_settings(s,*map(int,os.environ.get('CHIP','832,471').split(','))); shot(f'more-recording-{secs}'); wdown(); time.sleep(secs); o=has(); wup(); time.sleep(.6); shot(f'more-recorded-{secs}'); say(f'recorded as a shortcut, down {secs} s',o and has() and count()==n,f'open while down {o}, after {has()}, tabs {n} -> {count()}')
        if has(): at_settings(s,450,14); tap(); until(lambda: not has(),2); print('RECORD the next press closes it',not has(),flush=True); shot(f'more-next-{secs}')
if want and 'setclose-after' in want:
    rate(300,25); after=[]
    for i in range(int(os.environ.get('ROUNDS','5'))):
        if not mains(): print('AFTER browser window gone',flush=True); break
        while count()<24: call('new_tab','-p',f'url=http://127.0.0.1:{P}/edit?r')
        s=settings('page'); xdo('windowmove',s.id,1010,250); time.sleep(.4); front('page'); w0=focus(); n=count(); wdown(); time.sleep(.45); x0=time.time()
        sp.run(['xdotool','windowactivate',str(s.id)],env=env,stderr=sp.DEVNULL); got=until(lambda: focus()=='Settings',1.5); x1=time.time(); a=count(); time.sleep(.35); b=count(); time.sleep(1); c=count(); o=has(); wup(); time.sleep(.6); e_=count()
        after.append((got,o,b-c,c-e_)); print(f'AFTER round {i}: began in {w0}, tabs {n} at the press, {a} once Settings had the keyboard ({(x1-x0)*1000:.0f} ms to get it), {b} after .35 s, {c} after 1 s more, {e_} at the end, Settings open {o}',flush=True)
    say('no tab closes once Settings has the keyboard',bool(after) and all(g and o and x==0 and y==0 for g,o,x,y in after),str(after))
