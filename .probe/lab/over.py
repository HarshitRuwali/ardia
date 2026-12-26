SPOTS={'sidebar':(95,700),'page':(300,850),'bar':(800,300),'desktop':(1500,960),'other app':(1300,250)}
def go(where):
    ok=front(where)
    if wm=='none' and where!='other app' and focus()=='otherapp': MAIN.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync(); ok=until(lambda: focus() not in('otherapp','thirdapp'),2); time.sleep(.2)
    return ok
def at(spot): xdo('mousemove',*SPOTS[spot]); time.sleep(.25)
def rounds(n=4):
    r=''
    for i in range(n): press(); until(lambda: bar()==(i%2==0),.8); time.sleep(.12); r+='.x'[bar()]
    return r
def same(what,spot,n=4,want_r='x.x.'):
    close_bar(); at(spot); before=focus(); r=rounds(n); time.sleep(.25); a=focus(); say(what+', pointer on '+spot,r==want_r and a==before,f'{r} focus {before} -> {a}')
def grown(act,n=6):
    k=[w.id for _,w in tops()]; act(); until(lambda: any(w.id not in k for _,w in tops()),n); time.sleep(1); return [(t,w) for t,w in tops() if w.id not in k and w.get_geometry().width>300]
if want and 'rest-at' in want:
    for f in os.environ.get('FROM','sidebar,page field,address bar,other app').split(','):
        for spot in SPOTS: close_bar(); go(f); same(f,spot)
if want and 'end-at' in want:
    for f in ('sidebar','page field','other app'):
        for how in ('Escape','click'):
            close_bar(); go(f); at('sidebar'); b=focus(); press(); o=until(lambda: bar() and focus()==BAR,2); h=heard('otherapp'); t=typed()[0]; xdo('type','q'); time.sleep(.2); leak=heard('otherapp')!=h or typed()[0]!=t
            xdo('key','Escape') if how=='Escape' else click(95,700); c=until(lambda: not bar(),2); time.sleep(.4); a=focus(); xdo('type','z'); time.sleep(.3)
            back=how=='click' or f=='sidebar' or (heard('otherapp')[len(h):]=='z' if f=='other app' else typed()[0]!=t)
            say(f'{f}, pointer on sidebar, ends by {how}',o and c and not leak and back and (how=='click' or a==b),f'opened {o} closed {c} leak {leak} focus {b} -> {a} keys back {back}')
if want and 'grabs' in want:
    F=display.Display(); f9=F.keysym_to_keycode(0xffc6); F.screen().root.grab_key(f9,X.AnyModifier,False,X.GrabModeAsync,X.GrabModeAsync); F.sync()
    for f,spot in (('other app','sidebar'),('other app','desktop'),('sidebar','sidebar'),('page field','page'),('sidebar','desktop')):
        close_bar(); go(f); at(spot); w=f=='other app'; b=grab_held(); r=[]
        for _ in range(4): xdo('keydown','F9'); time.sleep(.3); r.append(grab_held()); xdo('keyup','F9'); time.sleep(.3); r.append(grab_held())
        after=[x for i,x in enumerate(r) if i%2]; during=[x for i,x in enumerate(r) if not i%2]
        say(f"another program's shortcut, {f}, pointer on {spot}",b==w and all(x==w for x in after) and (not w or all(during)),f'shortcut held back when idle {b}, during {during}, after {after}')
    if wm not in('none','i3','sway'):
        close_bar(); go('other app'); at('sidebar'); seen=[]
        for _ in range(4): xdo('keydown','alt','key','Tab'); time.sleep(.3); xdo('keyup','alt'); time.sleep(.5); q=focus(); seen.append((q,grab_held(),grab_held()==(q in('otherapp','thirdapp','root','none'))))
        say('Alt+Tab, pointer on sidebar',all(s[2] for s in seen),str([s[:2] for s in seen]))
        go('other app'); g=win('otherapp').translate_coords(root,0,0); x,y=abs(g.x)+60,abs(g.y)+60
        for mod in ('alt','super'): xdo('mousemove',x,y,'keydown',mod,'mousedown',1); [xdo('mousemove',x-i*60,y+i*20) for i in range(8)]; xdo('mouseup',1,'keyup',mod); time.sleep(.3); place('otherapp',AX,AY); time.sleep(.2)
        go('other app'); say('after moving a window',grab_held(),f'focus {focus()}'); same('after moving a window','sidebar')
    close_bar()
if want and 'places' in want:
    go('page field'); s=grown(lambda: xdo('key','ctrl+comma')); shot('settings'); print('settings window',[t for t,_ in s],'focus',focus(),flush=True); same('Settings',os.environ.get('PL','sidebar')); same('Settings','desktop')
    for t,w in s: xdo('key','ctrl+w'); time.sleep(.6)
    go('page field'); s=grown(lambda: xdo('key','ctrl+n')); shot('second'); print('second window',[t for t,_ in s],flush=True)
    if s and wm!='none':
        w=s[0][1]; xdo('windowsize',w.id,500,350); xdo('windowmove',w.id,20,600); time.sleep(.6)
        for spot in ('sidebar','page','desktop'): sp.run(['xdotool','windowactivate',str(w.id)],env=env,stderr=sp.DEVNULL); time.sleep(.3); same('two Ardia windows, second in front',spot)
        go('page field'); same('two Ardia windows, first in front',os.environ.get('PL','sidebar')); shot('first'); go('other app'); same('two Ardia windows, other app','sidebar')
        sp.run(['xdotool','windowactivate',str(w.id)],env=env,stderr=sp.DEVNULL); time.sleep(.3); xdo('key','ctrl+shift+w'); time.sleep(.8)
    if wm not in('none','sway','i3'):
        go('other app'); sp.run(['xdotool','windowminimize',str(MAIN.id)],env=env); time.sleep(.6); same('Ardia minimised, other app','sidebar'); sp.run(['xdotool','windowactivate',str(MAIN.id)],env=env); time.sleep(.6); go('page field'); same('Ardia back from minimised',os.environ.get('PL','sidebar')); shot('back')
    if wm=='i3':
        xdo('key','super+1'); time.sleep(.6); at('desktop'); r=rounds(); say('Ardia on another workspace',r=='x.x.',r); xdo('key','super+2'); time.sleep(.6)
if want and any(k.startswith('over-taps') for k in want):
    n=int(next(k for k in want if k.startswith('over-taps'))[9:] or 100)
    for f in os.environ.get('FROM','sidebar,other app').split(','):
        lost=[]; e=time.time()+float(os.environ.get('TAPS_S','400')); done=0
        for i in range(n):
            if time.time()>e: break
            done+=1; gap=0 if os.environ.get('INSTANT') else (0,.03,.1,.3)[i%4]
            if i%20==0: close_bar(); go(f); at(os.environ.get('SPOT','sidebar'))
            press(); o=until(bar,1.5); time.sleep(gap); press(); c=until(lambda: not bar(),1.5)
            if not(o and c): lost.append((i,gap,'open' if not o else 'close')); close_bar(); go(f); at(os.environ.get('SPOT','sidebar'))
        say(f'{done} double presses, {f}, pointer on {os.environ.get("SPOT","sidebar")}',not lost,f'{len(lost)} lost {lost[:6]}')

if want and 'over-film' in want:
    run('keys','python3',LAB+'/keys.py'); close_bar(); go('other app'); go('sidebar'); xdo('mousemove',60,820); time.sleep(.6); sp.run(os.environ['FILM'].split()); time.sleep(1); click(95,700); time.sleep(.8)
    slow=('keydown','ctrl','keydown','alt','keydown','k','sleep','.15','keyup','k','keyup','alt','keyup','ctrl'); r=''
    for _ in range(4): xdo(*slow); time.sleep(1.1); r+='.x'[bar()]
    shot('film-1'); print('film, after a click in the sidebar',r,flush=True)
    if bar(): xdo('key','Escape'); time.sleep(.5)
    click(AX+40,AY+30); time.sleep(.6); xdo('mousemove',95,700); time.sleep(.8); r=''
    for _ in range(2): xdo(*slow); time.sleep(1.1); r+='.x'[bar()]
    print('film, another app in front, pointer on Ardia',r,flush=True); time.sleep(.6)
def walk(what,spot,n=4):
    close_bar(); at(spot); r=[focus()]
    for i in range(n): press(); time.sleep(.8); r.append('.x'[bar()]+' '+focus())
    print(f'WALK {what}, pointer on {spot}:',' | '.join(r),flush=True)
def geo(): print('WALK windows',[(t,g.x,g.y,w.get_geometry().width,w.get_geometry().height) for t,w in tops() for g in [w.translate_coords(root,0,0)]],flush=True)
if want and 'walk-settings' in want:
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); geo(); T=None
    s=win('Settings'); g=s.translate_coords(root,0,0); sx,sy=abs(g.x)+300,abs(g.y)+12
    for spot in ('desktop','sidebar'):
        click(sx,sy); walk('Settings',spot); shot('walk-'+spot)
if want and 'walk-ws' in want:
    for spot in ('desktop','page'):
        xdo('key','super+1'); time.sleep(.6); walk('empty workspace',spot,4); xdo('key','super+2'); time.sleep(.6)
if want and 'fast-settings' in want:
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); s=win('Settings'); g=s.translate_coords(root,0,0); sx,sy=abs(g.x)+300,abs(g.y)+12; res=[]
    for i in range(6): close_bar(); click(sx,sy); at('desktop'); b=focus(); r=rounds(); time.sleep(.4); res.append((r,b,focus()))
    print('WALK fast, Settings:',res,flush=True)
    run('trace','python3','-u',LAB+'/trace.py'); time.sleep(1.2); T=open(f'{out}/trace.log','a',buffering=1); close_bar(); click(sx,sy); at('desktop'); T.write('=== open\n'); press(); time.sleep(.5); T.write('=== close\n'); press(); time.sleep(.8)

if want and 'after-settings' in want:
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); s=win('Settings'); g=s.translate_coords(root,0,0); sx,sy=abs(g.x)+300,abs(g.y)+12
    def batch(k):
        res=[]
        for spot in ('desktop','sidebar')*3: close_bar(); click(sx,sy); at(spot); b=focus(); res.append((spot[:2],rounds(),b)); time.sleep(.3)
        print('WALK',k,res,flush=True)
    batch('Settings'); s2=grown(lambda: xdo('key','ctrl+n')); print('WALK new',[t for t,_ in s2],flush=True); batch('second window open')
    sp.run(['xdotool','windowactivate',str(s2[0][1].id)],env=env,stderr=sp.DEVNULL); time.sleep(.3); xdo('key','ctrl+shift+w'); time.sleep(.8); batch('second window closed')
if want and 'click-settings' in want:
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); s=win('Settings')
    for spot in os.environ.get('SPOTS','desktop,sidebar').split(','):
        for i in range(2): go('page field'); shot(f'cs-{spot[:2]}-{i}'); walk(f'clicked in Settings, round {i}',spot); go('page field'); at(spot); print('WALK quick',spot,i,rounds(),focus(),flush=True); shot(f'cs-{spot[:2]}-{i}-end')
if want and 'nobody' in want:
    def root_focus(spot): close_bar(); at(spot); d.set_input_focus(X.PointerRoot,X.RevertToPointerRoot,X.CurrentTime); d.sync(); time.sleep(.4)
    for i in range(2):
        root_focus('other app'); a=grab_held(); at('sidebar'); b=grab_held(); r=rounds(); time.sleep(.3); print('WALK nobody has focus, pointer from the other app onto Ardia: shortcut held',a,'after the move',b,'presses',r,'focus',focus(),'held after',grab_held(),flush=True)
        root_focus('sidebar'); a=grab_held(); at('other app'); b=grab_held(); r=rounds(); time.sleep(.3); print('WALK nobody has focus, pointer from Ardia onto the other app: shortcut held',a,'after the move',b,'presses',r,'focus',focus(),'held after',grab_held(),flush=True)
if want and 'client-grab' in want:
    K=display.Display(); kw=K.create_resource_object('window',win('thirdapp').id)
    for i in range(3):
        close_bar(); at('sidebar'); d.set_input_focus(X.PointerRoot,X.RevertToPointerRoot,X.CurrentTime); d.sync(); time.sleep(.4); a=grab_held(); fa=focus()
        st=kw.grab_keyboard(False,X.GrabModeAsync,X.GrabModeAsync,X.CurrentTime); K.sync(); time.sleep(.3); at('other app'); K.ungrab_keyboard(X.CurrentTime); K.sync(); time.sleep(.4); b=grab_held(); fb=focus(); r=rounds()
        print(f'WALK client grab {st}: before focus {fa} Ardia in front {not a}; after focus {fb} Ardia in front {not b}; presses {r}',flush=True)
if want and 'who' in want:
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); s=win('Settings'); g=s.translate_coords(root,0,0); sx,sy=abs(g.x)+300,abs(g.y)+12; geo()
    click(sx,sy); at('desktop'); b=focus(); run('who','python3','-u',LAB+'/who.py',f'{out}/who.txt'); run('trace','python3','-u',LAB+'/trace.py'); time.sleep(1.5)
    T=open(f'{out}/who.txt','a',buffering=1); T.write('%.3f === press, focus %s\n'%(time.time(),b)); press(); time.sleep(.8); T.write('%.3f === opened, focus %s, press\n'%(time.time(),focus())); press(); time.sleep(.8); T.write('%.3f === closed, focus %s\n'%(time.time(),focus())); time.sleep(.3)
    print(open(f'{out}/who.txt').read()); print('main',hex(MAIN.id),'settings',hex(s.id))
def quit_window(w):
    from Xlib.protocol import event
    w.send_event(event.ClientMessage(window=w,client_type=d.intern_atom('WM_PROTOCOLS'),data=(32,[d.intern_atom('WM_DELETE_WINDOW'),X.CurrentTime,0,0,0])),event_mask=0); d.sync()
def raw_focus():
    w=d.get_input_focus().focus; return w if isinstance(w,int) else w.id
def open_settings():
    go('page field'); grown(lambda: xdo('key','ctrl+comma')); s=win('Settings'); at('desktop'); return s
def in_settings(s,x=300,y=12):
    if wm not in('none','sway'): sp.run(['xdotool','windowactivate',str(s.id)],env=env,stderr=sp.DEVNULL); time.sleep(.15)
    if wm=='none': s.configure(stack_mode=X.Above); s.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync(); time.sleep(.2)
    if wm=='sway': sway(f'[id={s.id}] focus'); time.sleep(.2)
    g=s.translate_coords(root,0,0); click(abs(g.x)+x,abs(g.y)+y); at('desktop'); return until(lambda: focus()=='Settings',1.5)
def stack():
    p=root.get_full_property(d.intern_atom('_NET_CLIENT_LIST_STACKING'),X.AnyPropertyType); return list(p.value) if p else []
def cycle(what,s,shut,expect='Settings',n=3):
    r=[]
    for _ in range(n):
        ok=in_settings(s); st=stack(); press(); o=until(lambda: bar() and focus()==BAR,2); up=stack()==st; time.sleep(.2); shut(); c=until(lambda: not bar(),2); until(lambda: focus()==expect,1); time.sleep(.3); r.append((ok,o,c,up,focus()))
    say(what,all(a and b and c and u and f==expect for a,b,c,u,f in r),str(r)); close_bar()
if want and 'set' in want:
    s=open_settings(); shot('set-start')
    cycle('Settings, shortcut again',s,press); cycle('Settings, Escape',s,lambda: xdo('key','Escape')); shot('set-closed')
    cycle('Settings, click in the other app',s,lambda: (click(AX+40,AY+30),at('desktop')),('Settings' if wm=='none' else 'otherapp'),1)
    in_settings(s); xdo('key','ctrl+f'); time.sleep(.3); xdo('type','--delay','40','do'); press(); o=until(lambda: bar() and focus()==BAR,2); time.sleep(.2); xdo('key','Escape'); until(lambda: not bar(),2); time.sleep(.4); t=typed()[0]; xdo('type','--delay','40','wnloads'); time.sleep(.6); shot('set-field'); say('Settings search field typed into after closing',o and focus()=='Settings' and typed()[0]==t,f'opened {o} focus {focus()} page text changed {typed()[0]!=t}')
    in_settings(s); press(); until(lambda: bar() and focus()==BAR,2); xdo('type','--delay','30',f'127.0.0.1:{P}/fromset'); time.sleep(.4); xdo('key','Return'); ok=until(lambda:'/fromset' in hits,4); time.sleep(1); say('Settings, a result opens and has the keyboard',ok and focus()=='page',f'opened {ok} focus {focus()}'); close_bar(); close_littles()
if want and 'gone' in want:
    s=open_settings(); in_settings(s); press(); until(lambda: bar() and focus()==BAR,2); quit_window(s); gone=until(lambda: not any(n=='Settings' for n,_ in tops()),2); time.sleep(.5); b=bar(); press() if b else None; until(lambda: not bar(),2); time.sleep(.5); alive=any(w.id==MAIN.id for _,w in tops()); say('Settings closed while the bar is open',gone and alive and not bar(),f'Settings gone {gone} bar stayed {b} focus {focus()} app alive {alive}'); close_bar()
    if wm not in('none','i3','sway'):
        s=open_settings(); in_settings(s); st=stack(); press(); until(lambda: bar() and focus()==BAR,2); sp.run(['xdotool','windowminimize',str(s.id)],env=env); time.sleep(.6); b=bar(); press() if b else None; until(lambda: not bar(),2); time.sleep(.5); mini=not any(n=='Settings' for n,_ in tops()); say('Settings minimised while the bar is open',mini and not bar(),f'bar stayed {b} focus {focus()} still minimised {mini}'); close_bar(); sp.run(['xdotool','windowactivate',str(s.id)],env=env); time.sleep(.5)
    if wm=='i3':
        s=open_settings(); in_settings(s); press(); until(lambda: bar() and focus()==BAR,2); xdo('key','super+1'); time.sleep(.6); f=(focus(),bar()); xdo('key','super+2'); time.sleep(.6); say('workspace switch while the bar is open',not f[1] and focus()!='Search with Little Ardia',f'{f} then {focus()}'); close_bar()
if want and 'alone' in want:
    s=open_settings(); in_settings(s); quit_window(MAIN); left=until(lambda: not any(w.id==MAIN.id for _,w in tops()),3); time.sleep(1); print('windows left',[n for n,_ in tops()],flush=True); r=[]
    for _ in range(3): in_settings(s); press(); o=until(lambda: bar() and focus()==BAR,2); press(); until(lambda: not bar(),2); time.sleep(.3); r.append((o,focus()))
    say('Settings with no browser window',left and all(o and f=='Settings' for o,f in r),str(r)); shot('alone')
if want and 'minall' in want:
    def minall(): xdo('keydown','ctrl','keydown','alt','keydown','m','sleep','.03','keyup','m','keyup','alt','keyup','ctrl'); time.sleep(1); return [n for n,_ in tops()]
    go('page field'); print('WALK minimise all, control from the browser window, leaves',minall(),flush=True); sp.run(['xdotool','windowactivate',str(MAIN.id)],env=env); time.sleep(.6)
    s=open_settings(); in_settings(s); print('WALK minimise all from Settings leaves',minall(),focus(),flush=True); shot('minall')
if want and any(k.startswith('pairs') for k in want):
    n=int(next(k for k in want if k.startswith('pairs'))[5:] or 100); s=open_settings(); lost=[]; wrong=0; in_settings(s); e=time.time()+float(os.environ.get('TAPS_S','400')); done=0
    for i in range(n):
        if time.time()>e: break
        done+=1; gap=(0,.03,.1,.3)[i%4]; press(); o=until(bar,1.5); time.sleep(gap); press(); c=until(lambda: not bar(),1.5); back=until(lambda: focus()=='Settings',1)
        if not(o and c): lost.append((i,gap,'open' if not o else 'close'))
        elif not back: wrong+=1
        if not(o and c and back): close_bar(); in_settings(s)
    say(f'{done} double presses in Settings',not lost and not wrong,f'{len(lost)} lost {lost[:5]}, {wrong} went elsewhere')
    raw=raw_focus(); k=0; e=time.time()+3
    while time.time()<e:
        r=raw_focus(); k+=r!=raw; raw=r
    say('focus changes at rest, Settings in front',k==0,f'{k} in 3 s')
