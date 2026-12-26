import os,sys,time,subprocess as sp,threading,http.server,shutil,json
wm,engine,out,num=sys.argv[1],sys.argv[2],sys.argv[3],int(sys.argv[4])
want=sys.argv[5].split(',') if len(sys.argv)>5 else None
os.makedirs(out,exist_ok=True); D=f':{num}'; P=9000+num
env=dict(os.environ,DISPLAY=D,HOME=f'/tmp/h{num}',XDG_RUNTIME_DIR=f'/tmp/r{num}',XDG_CONFIG_HOME=f'/tmp/h{num}/.config',XDG_SESSION_TYPE='x11')
for v in ('WAYLAND_DISPLAY','XAUTHORITY'): env.pop(v,None)
for p in (env['HOME'],env['XDG_RUNTIME_DIR'],env['XDG_CONFIG_HOME']+'/i3'): os.makedirs(p,0o700,exist_ok=True)
procs=[]
def run(name,*a,**k):
    p=sp.Popen(a,env={**env,**k},stdout=open(f'{out}/{name}.log','ab'),stderr=sp.STDOUT,start_new_session=True); procs.append(p); return p
hits=[]
EDIT=b'''<title>edit</title><body style="margin:0"><textarea style="width:100vw;height:95vh" oninput="fetch('/typed?'+encodeURIComponent(this.value))"></textarea>'''
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s):
        hits.append(s.path); s.send_response(200); s.send_header('content-type','text/html'); s.end_headers(); s.wfile.write(EDIT if s.path.startswith('/edit') else b'<title>page</title>page')
    def log_message(s,*a): pass
threading.Thread(target=http.server.ThreadingHTTPServer(('127.0.0.1',P),H).serve_forever,daemon=True).start()
LAB=os.path.dirname(os.path.abspath(__file__)); GIVEN=os.environ.get('PRIVATE_DISPLAY')
if GIVEN:
    if GIVEN in('',':0') : raise SystemExit('refusing display '+repr(GIVEN))
    D=GIVEN; env['DISPLAY']=D
else: run('xvfb','Xvfb',D,'-screen','0','1600x1000x24','-nolisten','tcp'); time.sleep(1)
os.environ['DISPLAY']=D
if wm=='i3': open(env['XDG_CONFIG_HOME']+'/i3/config','w').write('font pango:monospace 8\nfloating_modifier Mod4\nfor_window [class="."] floating enable\nbindsym Mod4+2 workspace 2\nbindsym Mod4+1 workspace 1\n')
WM={'kwin':['dbus-run-session','kwin_x11'],'i3':['i3'],'openbox':['openbox'],'xfwm4':['dbus-run-session','xfwm4','--compositor=off'],'metacity':['dbus-run-session','metacity','--no-composite'],'mutter':['dbus-run-session','mutter','--x11']}
if GIVEN: WM['openbox']=['bash',os.path.expanduser('~/.local/state/destroyed-focus/wm-openbox.sh')]
if wm=='sway':
    conf=f'/tmp/h{num}/sway.conf'; dp=f'/tmp/h{num}/disp'
    open(conf,'w').write(f'xwayland force\nfocus_follows_mouse no\nfor_window [all] floating enable\noutput * mode 1600x1000\nexec sh -c "echo $DISPLAY > {dp}"\n')
    run('sway','sway','-c',conf,WLR_BACKENDS='headless',WLR_LIBINPUT_NO_DEVICES='1',WLR_RENDERER='pixman')
    for _ in range(50):
        time.sleep(.2)
        if os.path.exists(dp) and open(dp).read().strip(): break
    env['DISPLAY']=os.environ['DISPLAY']=open(dp).read().strip()
elif wm!='none': run('wm',*WM[wm]); time.sleep(3 if wm=='kwin' else 1.5)
from Xlib import display,X
d=display.Display(); root=d.screen().root
def name(w):
    try: return w.get_wm_name() or ''
    except Exception: return ''
def focus():
    w=d.get_input_focus().focus
    if isinstance(w,int): return {0:'none',1:'pointer-root'}[w]
    seen=w
    for _ in range(30):
        if w.id==root.id: return 'root'
        n=name(w)
        if n and not n.startswith('[i3 con]'): return n
        try: w=w.query_tree().parent
        except Exception: return 'gone'
        if isinstance(w,int): return 'root'
    return hex(seen.id)
def tops():
    r=[]
    def go(w,depth):
        try:
            if name(w) and not name(w).startswith('[i3 con]') and w.get_attributes().map_state==X.IsViewable: r.append((name(w),w)); return
            if depth<5:
                for c in w.query_tree().children: go(c,depth+1)
        except Exception: pass
    for c in root.query_tree().children: go(c,0)
    return r
BAR='Search with Little Ardia'
bar=lambda: any(n==BAR for n,_ in tops())
def until(f,t=4):
    e=time.time()+t
    while time.time()<e:
        if f(): return True
        time.sleep(.01)
    return bool(f())
def xdo(*a): sp.run(['xdotool',*map(str,a)],env=env,check=True)
KEYS=('keydown','ctrl','keydown','alt','keydown','k','sleep','.02','keyup','k','keyup','alt','keyup','ctrl')
def press(): xdo(*KEYS)
def shot(n): wm!='sway' and sp.run(['import','-window','root',f'{out}/{n}.png'],env=env)
def heard(n):
    try: s=open(f'{out}/{n}.keys').read()
    except FileNotFoundError: s=''
    return s
AX,AY,BX,BY=1150,120,1150,720
fails=0
def sway(*c): return sp.run(['swaymsg','-s',sorted(__import__('glob').glob(env['XDG_RUNTIME_DIR']+'/sway-ipc.*'))[0],*c],env=env,stdout=sp.DEVNULL)
def click(x,y):
    if wm=='sway': sway(f'seat - cursor set {x} {y}'); time.sleep(.1); sway('seat - cursor press button1'); sway('seat - cursor release button1'); time.sleep(.3); return
    xdo('mousemove',x,y); time.sleep(.05); xdo('click',1); time.sleep(.3)
def close_pages():
    for _ in range(6):
        w=[w for n,w in tops() if n=='page']
        if not w: return
        g=w[0].translate_coords(root,0,0); 
        if wm=='sway': sway(f'[id={w[0].id}] focus')
        elif wm=='none': click(abs(g.x)+300,abs(g.y)+300)
        else: sp.run(['xdotool','windowactivate',str(w[0].id)],env=env,stderr=sp.DEVNULL)
        until(lambda: focus()=='page',1); xdo('key','ctrl+w'); until(lambda: len([1 for n,_ in tops() if n=='page'])<len(w),2)
def focus_other(): 
    close_pages()
    if wm=='none': win('otherapp').set_input_focus(X.RevertToParent,X.CurrentTime); d.sync()
    if wm not in('none','sway'): sp.run(['xdotool','windowactivate',str(win('otherapp').id)],env=env,stderr=sp.DEVNULL); time.sleep(.2)
    click(AX+40,AY+30); return until(lambda: focus()=='otherapp')
MAIN=None
def win(n): return MAIN if MAIN is not None and n==main else next(w for m,w in tops() if m==n)
def say(k,ok,info=''):
    global fails; fails+=not ok; print(f"{wm:9} {k:34} {'ok  ' if ok else 'FAIL'} {info}",flush=True)
def close_bar():
    if bar(): press(); until(lambda: not bar(),2)
    if bar(): click(20,980); time.sleep(.3)
    if bar(): press(); until(lambda: not bar(),2)
def open_bar():
    t=time.time(); press(); ok=until(bar,2); a=time.time()-t; until(lambda: focus()==BAR,1); return ok,int(a*1000),int((time.time()-t)*1000)
def scenario(k):
    return want is None or k in want
try:
    run('other','python3',LAB+'/other.py','otherapp',str(AX),str(AY),f'{out}/otherapp.keys'); run('third','python3',LAB+'/other.py','thirdapp',str(BX),str(BY),f'{out}/thirdapp.keys')
    if want and 'ime' in want:
        sp.run(['setxkbmap','-layout','us','-variant','intl'],env=env); c=env['XDG_CONFIG_HOME']+'/fcitx5'; os.makedirs(c,exist_ok=True)
        open(c+'/profile','w').write('[Groups/0]\nName=Default\nDefault Layout=us-intl\nDefaultIM=keyboard-us-intl\n\n[Groups/0/Items/0]\nName=keyboard-us-intl\nLayout=\n\n[Groups/0/Items/1]\nName=pinyin\nLayout=\n\n[GroupOrder]\n0=Default\n')
        env['DBUS_SESSION_BUS_ADDRESS']=sp.run(['dbus-daemon','--session','--fork','--print-address'],env=env,capture_output=True,text=True).stdout.strip(); run('fcitx','fcitx5','--disable=wayland,waylandim'); env['XMODIFIERS']='@im=fcitx'; time.sleep(3)
    if want and 'ibus' in want:
        sp.run(['setxkbmap','-layout','us','-variant','intl'],env=env); env['DBUS_SESSION_BUS_ADDRESS']=sp.run(['dbus-daemon','--session','--fork','--print-address'],env=env,capture_output=True,text=True).stdout.strip()
        run('ibus','ibus-daemon','--panel','disable','--verbose'); time.sleep(2); run('ibusx11','sh','-c','/usr/libexec/ibus-x11; echo ibus-x11 ended with $?'); env['XMODIFIERS']='@im=ibus'; time.sleep(3); print('ibus engine set',sp.run(['ibus','engine','xkb:us:intl:eng'],env=env,capture_output=True,text=True),flush=True); sp.run(['setxkbmap','-layout','us','-variant','intl'],env=env)
        print('control xim server',sp.run(['xprop','-root','XIM_SERVERS'],env=env,capture_output=True,text=True).stdout.strip(),flush=True)
    data=f'/tmp/d{num}'; shutil.rmtree(data,ignore_errors=True); os.makedirs(data,0o700)
    for f in ('session.json','onboarding.json'): shutil.copy(LAB+'/'+f,data)
    if want and any(k.startswith('hold') for k in want):
        j=json.load(open(data+'/session.json')); j['tabs'][0].update(url=f'http://127.0.0.1:{P}/edit',title='edit'); j['settings']['littleArdiaShortcutFromAnyApp']=True; j['settings']['shortcuts']['newLittleArdia']=['j','command','option']; json.dump(j,open(data+'/session.json','w'))
    app={}; extra=[]
    if want and 'extkey' in want:
        j=json.load(open(data+'/session.json')); j['tabs'][0].update(url=f'http://127.0.0.1:{P}/edit',title='edit'); json.dump(j,open(data+'/session.json','w'))
        x=f'/tmp/x{num}'; os.makedirs(x,exist_ok=True)
        json.dump({'manifest_version':3,'name':'Key counter','version':'1.0','permissions':['tabs'],'host_permissions':['http://127.0.0.1/*'],'background':{'service_worker':'sw.js'},'action':{'default_title':'Key counter'},'commands':{'go':{'suggested_key':{'default':'Ctrl+Shift+Y'},'description':'count'},'_execute_action':{'suggested_key':{'default':'Ctrl+Shift+9'}}}},open(x+'/manifest.json','w'))
        open(x+'/sw.js','w').write(f"const t=k=>fetch('http://127.0.0.1:{P}/ran-'+k+'?'+Math.random());chrome.commands.onCommand.addListener(()=>t('command'));chrome.action.onClicked.addListener(()=>t('action'));")
        extra=['--load-extension='+x,'--disable-features=DisableLoadExtensionCommandLineSwitch']
    if os.environ.get('SPLIT'): run('proxy','python3',LAB+'/xproxy.py',str(num+500),D[1:].split('.')[0],os.environ['SPLIT']); time.sleep(1); app={'DISPLAY':f':{num+500}'}
    run('ardia',engine+'/chrome','--no-onboarding','--ozone-platform=x11','--no-sandbox','--password-store=basic',*extra,ARDIA_DATA_DIR=data,RUST_LOG='info',**app)
    if not until(lambda: any(n not in('otherapp','thirdapp',BAR) and w.get_geometry().width>500 for n,w in tops()),40): say('start',False,str([n for n,_ in tops()])); raise SystemExit(1)
    time.sleep(4); main=next(n for n,w in tops() if n not in('otherapp','thirdapp') and w.get_geometry().width>500)
    MAIN=next(w for n,w in tops() if n==main and w.get_geometry().width>500)
    def place(n,*g):
        if wm=='sway':
            q=f'[id={win(n).id}]'; sway(f'{q} floating enable, move absolute position {g[0]} {g[1]}'+(f', resize set {g[2]} {g[3]}' if len(g)>2 else '')); return
        i=str(win(n).id)
        if len(g)>2: xdo('windowsize',i,*g[2:])
        xdo('windowmove',i,*g[:2])
    place(main,0,0,1000,900); place('otherapp',AX,AY); place('thirdapp',BX,BY); time.sleep(.6); shot('start')
    say('start',focus_other(),f'windows {[(n,g.x,g.y) for n,w in tops() for g in [w.translate_coords(root,0,0)]]} '+f'main window "{main}", focus {focus()}')
    chk=root.get_full_property(d.intern_atom('_NET_SUPPORTING_WM_CHECK'),X.AnyPropertyType); nm=d.create_resource_object('window',chk.value[0]).get_full_property(d.intern_atom('_NET_WM_NAME'),X.AnyPropertyType).value if chk else None
    say('window manager running',(nm is None)==(wm=='none'),str(nm))
    def xim(when):
        if want and 'ibus' in want: print('control xim',when,'| ibus-x11 running',sp.run(['pgrep','-c','ibus-x11'],capture_output=True,text=True).stdout.strip(),'version',sp.run(['ibus','version'],capture_output=True,text=True).stdout.strip(),'| connection lost',open(f'{out}/ardia.log',errors='replace').read().count("Can't connect xim"),'|',open(f'{out}/ibusx11.log',errors='replace').read()[-300:].strip().replace('\n',' / '),flush=True)
    xim('at the start')
    if not (want and 'ibus' in want) or 'bar' in want:
        for i in range(5):
            focus_other(); press()
            if until(bar,2): break
        say('shortcut ready',bar(),f'after {i+1} presses'); xim('with the small window open'); close_bar(); time.sleep(1); xim('after closing it'); focus_other()
    if want and 'extkey' in want:
        ran=lambda k: sum(x.startswith('/ran-'+k) for x in hits)
        sp.run(['xdotool','windowactivate',str(win(main).id)],env=env); time.sleep(.5); g=win(main).translate_coords(root,0,0); click(abs(g.x)+500,abs(g.y)+500); time.sleep(.3)
        xdo('type','k'); inpage=until(lambda: any(x.startswith('/typed') for x in hits),3); xdo('key','ctrl+l'); time.sleep(.8); hits.clear(); xdo('type','q'); time.sleep(1); inbar=not any(x.startswith('/typed') for x in hits); shot('extkey')
        for what,key in (('action','9'),('command','y')):
            taps=[]; holds=[]
            for i in range(10):
                n=ran(what); xdo('keydown','ctrl','keydown','shift','keydown',key,'sleep','.05','keyup',key,'keyup','shift','keyup','ctrl'); time.sleep(.7); taps.append(ran(what)-n)
            for i in range(10):
                n=ran(what); xdo('keydown','ctrl','keydown','shift','keydown',key,'sleep','2','keyup',key,'keyup','shift','keyup','ctrl'); time.sleep(1); holds.append(ran(what)-n)
            fails+=not(inpage and inbar and all(taps)); print(f'EXTKEY {what}: page typed {inpage}, address bar has the keys {inbar}, runs per tap {taps}, runs per 2 s hold {holds}',flush=True)
        xdo('type','w'); time.sleep(.5); print('EXTKEY keys still in the address bar',not any(x.startswith('/typed') for x in hits),flush=True); shot('extkey-end')
    if want and 'film' in want:
        focus_other(); sp.run(os.environ['FILM'].split()); time.sleep(1.5); xdo('type','--delay','90','hello'); time.sleep(.8); press(); time.sleep(1); xdo('type','--delay','90',f'127.0.0.1:{P}/film'); time.sleep(1.5); shot('film'); xdo('key','Escape'); time.sleep(1.2); xdo('type','--delay','90',' again'); time.sleep(1.5); shot('film-end')
    if scenario('type'):
        h=heard('otherapp'); o=open_bar(); xdo('type','--delay','30',f'127.0.0.1:{P}/one'); time.sleep(.6); shot('type'); leak=heard('otherapp')[len(h):]
        xdo('key','Return'); got=until(lambda:'/one' in hits,4); time.sleep(1); shot('submitted')
        say('typing goes into the bar',o[0] and got and not leak,f'open {o[1]} ms, keyboard {o[2]} ms, other app heard "{leak}"'); say('  the opened page has the keyboard',got and focus() not in('otherapp','root','none','pointer-root',BAR),f'focus {focus()}')
        close_bar()
    if scenario('fast'):
        lost=[]
        for i in range(3):
            focus_other(); h=heard('otherapp'); u=f'/f{i}abc'; xdo(*KEYS,'type','--delay','40',f'127.0.0.1:{P}{u}'); time.sleep(.4); xdo('key','Return'); ok=until(lambda:u in hits,2); lost.append((ok,heard('otherapp')[len(h):])); close_bar(); ok and until(lambda: any(n=='page' for n,_ in tops()),4); time.sleep(.5)
        say('typing with no pause',all(a and not b for a,b in lost),str(lost))
    def closes(k,act,expect,also=lambda:True):
        focus_other(); h=heard('otherapp'); open_bar(); act(); c=until(lambda: not bar(),2); time.sleep(.8); f=focus(); again=bar(); n=len(heard('otherapp')); xdo('type','z'); time.sleep(.2)
        t=heard(expect)[-1:]=='z' if expect in('otherapp','thirdapp') else True
        say(k,c and not again and f==expect and t,f'closed {c}, reopened {again}, focus {f}, typed there {t}'); close_bar()
    if want and 'again40' in want:
        lost=[]; n=40
        for i in range(n):
            gap=(0,.03,.1,.3)[i%4]; focus_other(); press(); o=until(bar,2); time.sleep(gap); press(); c=until(lambda: not bar(),2)
            if not o or not c: lost.append((i,gap,'open' if not o else 'close'))
            close_bar()
        say('shortcut twice, repeated',not lost,f'{len(lost)} of {n} lost {lost}'); raise SystemExit(0)
    if want and 'presses' in want:
        focus_other(); r=[]
        def four(ups):
            r=[]
            for i in range(4): xdo('keydown','ctrl','keydown','alt','sleep','.05','keydown','k','sleep','.08',*[x for u in ups for x in ('keyup',u,'sleep','.05')]); time.sleep(.8); r.append(bar())
            return r
        a=four(('k','alt','ctrl')); say('four presses, K let go first',a==[True,False]*2,str(a))
        if bar(): press()
        time.sleep(.5); a=four(('ctrl','alt','k')); say('four presses, Ctrl let go first',a==[True,False]*2,str(a))
    if scenario('escape'): closes('Escape closes it',lambda: xdo('key','Escape'),'otherapp')
    if scenario('click'): closes('a click in the other app closes it',lambda: click(AX+40,AY+30),'otherapp')
    if scenario('third'):
        focus_other(); click(BX+40,BY+30); say('control: a click in a third app, no bar',focus()==('otherapp' if wm=='none' else 'thirdapp'),f'focus {focus()}'); shot('third')
    if scenario('third'): closes('a click in a third app closes it',lambda: click(BX+40,BY+30),'otherapp' if wm=='none' else 'thirdapp')
    if scenario('again'): closes('the shortcut again closes it',lambda: press(),'otherapp')
    if scenario('held'):
        focus_other(); h=heard('otherapp'); xdo('keydown','ctrl','keydown','alt','keydown','k'); until(bar); time.sleep(.7); still=bar(); xdo('keyup','k','keyup','alt','keyup','ctrl'); time.sleep(.4); xdo('type','q'); time.sleep(.2)
        say('shortcut held while it opens',still and bar() and focus()==BAR and not heard('otherapp')[len(h):],f'focus {focus()}, other heard "{heard("otherapp")[len(h):]}"'); close_bar()
    if scenario('rest'):
        focus_other(); open_bar(); n=0; last=d.get_input_focus().focus; e=time.time()+3
        while time.time()<e:
            f=d.get_input_focus().focus
            if f!=last: n+=1; last=f
        say('at rest with the bar open',n==0 and bar(),f'{n} focus changes in 3 s, bar open {bar()}'); close_bar()
    if scenario('main'):
        close_pages(); w=win(main); g=w.translate_coords(root,0,0); click(abs(g.x)+500,abs(g.y)+500); before=focus(); h=heard('otherapp'); o=open_bar(); xdo('type','127.0.0.1:%d/main'%P); time.sleep(.4); shot('main'); xdo('key','Escape'); c=until(lambda: not bar(),2); time.sleep(.5)
        say('with Ardia in front, Escape',before not in('otherapp','thirdapp') and c and focus()==before,f'focus before {before}, after {focus()}, closed {c}'); close_bar()
        o=open_bar(); xdo('type',f'127.0.0.1:{P}/main'); xdo('key','Return'); say('with Ardia in front, typing',until(lambda:'/main' in hits,3)); close_bar()
    if scenario('mainheld'):
        close_pages(); w=win(main); g=w.translate_coords(root,0,0); click(abs(g.x)+500,abs(g.y)+500); xdo('keydown','ctrl','keydown','alt','keydown','k'); o=until(bar,2); seen=[]
        for _ in range(12): time.sleep(.2); seen.append(bar())
        xdo('keyup','k','keyup','alt','keyup','ctrl'); say('with Ardia in front, shortcut held',o and all(seen),'open while held: '+''.join('.x'[s] for s in seen)); close_bar()
    if want and 'ime' in want:
        F=display.Display(); k=F.keysym_to_keycode(0xffc6); F.screen().root.grab_key(k,X.AnyModifier,False,X.GrabModeAsync,X.GrabModeAsync); F.sync()
        def compose(mid):
            focus_other(); hits.clear(); open_bar(); xdo('type','--delay','40',f'127.0.0.1:{P}/'); xdo('key','dead_acute'); time.sleep(.3); shot('ime'); mid(); still=bar(); xdo('key','e'); time.sleep(.3); xdo('key','Return'); until(lambda:hits,3); return still,list(hits)
        for what,mid in (('',lambda:None),(' across a grabbed key',lambda:(xdo('key','F9'),time.sleep(.3)))):
            r=compose(mid); say('composing'+what,r[0] and any('%C3%A9' in x.upper() for x in r[1]),str(r)); close_bar()
        if 'many' in want:
            def engine(k):
                q=lambda: sp.run(['fcitx5-remote','-n'],env=env,capture_output=True,text=True).stdout.strip()
                for i in range(1,21):
                    sp.run(['fcitx5-remote','-s',k],env=env); time.sleep(.15)
                    if q()==k: return i
                return 0
            box=lambda: next((w for n,w in tops() if 'itx' in n),None)
            c={'accent':0,'pinyin on':0,'candidates shown':0,'picked':0}; tries=[]; odd=[]
            for i in range(20):
                focus_other(); hits.clear(); open_bar(); engine('keyboard-us-intl'); xdo('type','--delay','40',f'127.0.0.1:{P}/a'); xdo('key','dead_acute'); time.sleep(.1); xdo('key','e'); time.sleep(.2); xdo('key','Return'); until(lambda:hits,3)
                c['accent']+=any(x.upper().endswith('/A%C3%A9') for x in hits); hits or odd.append(f'accent {i} nothing'); close_bar()
                focus_other(); hits.clear(); open_bar(); engine('keyboard-us-intl'); xdo('type','--delay','40',f'127.0.0.1:{P}/p'); time.sleep(1.2); n=engine('pinyin'); tries.append(n)
                if not n: close_bar(); continue
                c['pinyin on']+=1; xdo('type','--delay','80','nihao')
                if not until(box,4): odd.append(f'candidates {i}'); shot(f'odd{i}'); close_bar(); continue
                time.sleep(.3); w=box(); c['candidates shown']+=1; g=w.get_geometry(); o=w.translate_coords(root,0,0); click(abs(o.x)+30,abs(o.y)+g.height-14); gone=until(lambda: not box(),4); gone or odd.append(f'still open {i}'); time.sleep(.6); xdo('key','Return'); until(lambda:hits,3)
                ok=any(x.upper().endswith('/P%E4%BD%A0%E5%A5%BD') for x in hits); c['picked']+=ok; ok or (odd.append(f'picked {i} {list(hits)}'),shot(f'odd{i}')); close_bar()
            print('FCITX of 20',c,'switch tries',tries,'odd',odd,flush=True); fails+=min(c.values())<20
        else:
            focus_other(); open_bar(); sp.run(['fcitx5-remote','-s','pinyin'],env=env); time.sleep(.5); xdo('type','--delay','80','nihao'); time.sleep(1); shot('pinyin')
            im=[w for n,w in tops() if 'itx' in n]; print('input method windows',[(name(w),w.get_geometry().width,w.get_geometry().height) for w in im],flush=True)
            g=im[0].get_geometry(); o=im[0].translate_coords(root,0,0); click(abs(o.x)+30,abs(o.y)+g.height-14); time.sleep(.5); shot('picked'); say('a click on a candidate while composing',bar() and focus()==BAR,f'bar open {bar()}, focus {focus()}'); close_bar()
    if scenario('mini') and wm not in('none','sway'):
        sp.run(['xdotool','windowminimize',str(win(main).id)],env=env); time.sleep(.6); closes('Ardia minimized, Escape',lambda: xdo('key','Escape'),'otherapp')
        focus_other(); open_bar(); xdo('type','--delay','30',f'127.0.0.1:{P}/mini'); time.sleep(.3); xdo('key','Return'); ok=until(lambda:'/mini' in hits,3); time.sleep(.8); say('Ardia minimized, typing',ok,f'focus {focus()}')
    if wm=='i3' and scenario('ws'):
        def trip():
            xdo('key','super+1'); time.sleep(.6); r=(focus(),bar()); xdo('key','super+2'); time.sleep(.6); return r+(focus(),)
        focus_other(); r=trip(); say('control: workspace without the bar',r[2]=='otherapp',str(r))
        focus_other(); open_bar(); r=trip(); say('switching workspace closes it',not r[1] and r[2]=='otherapp',str(r))
    exec(open(LAB+'/holds.py').read())
    print(f'{wm:9} done, {fails} failed',flush=True)
finally:
    for p in reversed(procs):
        try: os.killpg(p.pid,15)
        except Exception: pass
