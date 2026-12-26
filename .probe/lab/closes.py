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
def wdown(shift=False): xdo('keydown','ctrl','keydown','w')
def wup(ctrl_first=False): xdo(*(['keyup','ctrl','sleep','.7','keyup','w'] if ctrl_first else ['keyup','w','keyup','ctrl']))
FIX=os.environ.get('EXPECT','fix')=='fix'
def closed(what,n,t,extra=True,info=''):
    ok=until(lambda: not has(),4); time.sleep(.5); c=settled(); say(what,ok and c==n and mains()==1 and typed()[0]==t and extra,f'closed {ok}, tabs {n} -> {c}, windows {mains()}, page text changed {typed()[0]!=t}{(' to '+repr(typed()[0])) if typed()[0]!=t else ''}, focus {focus()} {info}')
if want and 'setclose-tap' in want:
    for w in ('page','sidebar'):
        for spot in ('opened','title','blank','search'):
            s=settings(w); 
            if s is None: say(f'settings opens, {w}',False); continue
            n=count(); t=typed()[0]; focus_in(s,spot); shot(f'tap-{w}-{spot}'); xdo('keydown','ctrl','keydown','w','sleep','.08','keyup','w','keyup','ctrl'); closed(f'tap, {spot}, from {w}',n,t); 
            if has(): break
if want and 'setclose-hold' in want:
    for delay,r in ((300,25),(120,60)):
        rate(delay,r)
        for w in ('page','sidebar'):
            s=settings(w); n=count(); t=typed()[0]; wdown(); time.sleep(2.5); o=has(); wup(); closed(f'held 2.5 s, {r}/s, from {w}',n,t,o,f'open while held {o}')
            s=settings(w); n=count(); t=typed()[0]; focus_in(s,'search'); wdown(); time.sleep(1); wup(ctrl_first=True); closed(f'Ctrl up first, {r}/s, from {w}',n,t)
if want and 'setclose-lost' in want:
    rate(300,25)
    def grab():
        g=display.Display(); r=g.screen().root; q=r.grab_keyboard(False,X.GrabModeAsync,X.GrabModeAsync,X.CurrentTime); g.sync(); return g,q
    s=settings('sidebar'); n=count(); t=typed()[0]; wdown(); time.sleep(.1); g,q=grab(); wup(); time.sleep(.2); g.ungrab_keyboard(X.CurrentTime); g.sync(); g.close(); closed('release eaten by a grab',n,t,q==0,f'grab {q}')
    s=settings('sidebar'); n=count(); t=typed()[0]; wdown(); time.sleep(.1); win('otherapp').set_input_focus(X.RevertToParent,X.CurrentTime); d.sync(); time.sleep(.2); wup(); closed('focus taken by another app',n,t)
    s=settings('sidebar'); n=count(); g,q=grab(); wdown(); wup(); g.ungrab_keyboard(X.CurrentTime); g.sync(); g.close(); time.sleep(3); say('press eaten by a grab closes nothing',has(),f'open {has()}'); t=typed()[0]; xdo('keydown','ctrl','keydown','w','sleep','.08','keyup','w','keyup','ctrl'); closed('the next press after that',n,t)
if want and 'setclose-again' in want:
    rate(300,25); bad=[]; N=16
    for i in range(N):
        gap=(0,.03,.1,.3)[i%4]; s=settings('page'); n=count(); xdo('key','ctrl+w'); time.sleep(gap); 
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
        s=settings(w); n=count(); t=typed()[0]; xdo('key','ctrl+f'); time.sleep(.2); xdo('keydown','o','sleep','.1','keydown','ctrl','keydown','w','sleep','.1','keyup','o'); time.sleep(1.8); o=has(); wup(); closed(f'another key let go while held, from {w}',n,t,o,f'open while held {o}')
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
    rate(120,60); run('trace','python3','-u',LAB+'/trace.py'); run('keyrec','python3','-u',LAB+'/keyrec.py'); time.sleep(1); T=open(f'{out}/trace.log','a',buffering=1); lost=0
    e=time.time()+float(os.environ.get('SECS','38')); i=0
    while time.time()<e and mains():
        s=settings('sidebar'); n=count(); T.write(f'{time.time():.3f} === {i} press focus {focus()}\n'); wdown(); x=time.time()+.9
        while time.time()<x and has(): time.sleep(.01)
        o=has(); T.write(f'{time.time():.3f} === {i} open {o}\n'); wup(); until(lambda: not has(),2); time.sleep(.3); c=count(); lost+=c!=n; i+=1
        if not o or c!=n: print(f'TRACE {i-1} open while held {o}, tabs {n} -> {c}',flush=True)
    print('TRACE done',i,'holds,',lost,'lost tabs',flush=True)
