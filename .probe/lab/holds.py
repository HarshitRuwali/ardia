def typed(): return [__import__('urllib.parse').parse.unquote(h[7:]) for h in hits if h.startswith('/typed?')][-1:] or ['']
def littles(): return sum(1 for n,w in tops() if n not in('otherapp','thirdapp',BAR) and w.id!=MAIN.id and w.get_geometry().width>300)
def rate(a,b): sp.run(['xset','r','rate',str(a),str(b)],env=env)
def front(where):
    if where=='other app': return focus_other()
    g=MAIN.translate_coords(root,0,0); x,y=abs(g.x),abs(g.y)
    if wm not in('none','sway'): sp.run(['xdotool','windowactivate',str(MAIN.id)],env=env,stderr=sp.DEVNULL); time.sleep(.2)
    click(x+(95 if where=='sidebar' else 600),y+(700 if where=='sidebar' else 500))
    if where=='address bar': xdo('key','ctrl+l'); time.sleep(.4)
    return until(lambda: focus() not in('otherapp','thirdapp','root','none','pointer-root'),2)
def down(k='k'): xdo('keydown','ctrl','keydown','alt','keydown',k)
def up(k='k',mods_first=False): xdo(*[a for u in (('alt','ctrl',k) if mods_first else (k,'alt','ctrl')) for a in('keyup',u)])
def hold(secs,k='k',**o):
    was=bar(); down(k); until(lambda: bar()!=was,1.5); seen=''; e=time.time()+secs
    while time.time()<e: seen+='.x'[bar()]; time.sleep(.05)
    up(k,**o); time.sleep(.3); return seen+'|'+'.x'[bar()]
def close_littles():
    if wm in('none','sway'): return
    for _ in range(6):
        q=[x for t,x in tops() if t=='page' and x.id!=MAIN.id]
        if not q: return
        sp.run(['xdotool','windowactivate',str(q[0].id)],env=env,stderr=sp.DEVNULL); time.sleep(.2); xdo('key','ctrl+w'); time.sleep(.3)
def brief(s): return ''.join(c for i,c in enumerate(s) if i==0 or s[i-1]!=c)
def held_ok(what,where,secs,**o):
    close_bar(); f=front(where); t=typed()[0]; h=heard('otherapp'); s=hold(secs,**o); leak=typed()[0]!=t or heard('otherapp')!=h
    press(); c=until(lambda: not bar(),2)
    say(what,f and brief(s)=='x|x' and c and not leak,f'{brief(s)} leak {leak}, next press closes {c}'); close_bar()
def hold_closes(where):
    close_bar(); f=front(where); press(); o=until(bar,2); time.sleep(.3); s=hold(1.5); say('held to close, '+where,f and o and brief(s)=='.|.',f'opened {o}, then {brief(s)}'); close_bar()
def retap(where):
    close_bar(); f=front(where); r=[]; xdo('keydown','ctrl','keydown','alt')
    for _ in range(6): xdo('keydown','k','sleep','.15','keyup','k'); time.sleep(.2); r.append(bar())
    xdo('keyup','alt','keyup','ctrl'); say('letter tapped 6 times, modifiers kept down, '+where,f and r==[True,False]*3,''.join('.x'[x] for x in r)); close_bar()
def linger(where):
    close_bar(); f=front(where); t=typed()[0]; h=heard('otherapp'); down(); o=until(lambda: bar() and focus()==BAR,2); xdo('keyup','alt','keyup','ctrl','sleep','.6','keyup','k'); time.sleep(.2)
    u='/linger'+where.split()[0]; xdo('type','--delay','30',f'127.0.0.1:{P}{u}'); time.sleep(.3); shot('linger-'+where.split()[0]); xdo('key','Return'); ok=until(lambda:u in hits,3)
    say('letter let go last, '+where,f and o and ok and typed()[0]==t and heard('otherapp')==h,f'opened {o}, typed address arrived clean {ok}, page/app text unchanged {typed()[0]==t and heard("otherapp")==h}'); time.sleep(.5); close_bar(); close_littles()
WHERE=('page field','sidebar','address bar','other app')
if want and 'hold' in want:
    rate(300,25)
    for w in WHERE: held_ok('held 2 s, '+w,w,2)
    for w in ('page field','other app'): hold_closes(w)
    for w in ('page field','sidebar','other app'): retap(w)
    for w in ('page field','other app') if wm!='none' else ('other app',): linger(w)
if want and 'hold-more' in want:
    for w in WHERE:
        rate(300,25); held_ok('held .4 s, '+w,w,.4); held_ok('modifiers up first, '+w,w,1,mods_first=True)
        rate(120,60); held_ok('short delay, fast repeat, '+w,w,1.5)
        rate(1000,5); held_ok('long delay, slow repeat, '+w,w,2)
    sp.run(['xset','r','off'],env=env); held_ok('repeat off','page field',1); sp.run(['xset','r','on'],env=env); rate(300,25)
if want and 'hold-long' in want:
    rate(300,25)
    for w in ('page field','other app'): held_ok('held 10 s, '+w,w,10)
if want and 'hold-little' in want:
    rate(300,25)
    for w in ('page field','sidebar'):
        n=littles(); front(w); down('j'); time.sleep(2); up('j'); time.sleep(1.5); m=littles(); say('New Little Ardia held, '+w,m-n==1,f'{m-n} windows opened'); shot('little-'+w.split()[0])
        for _ in range(60):
            q=[x for t,x in tops() if t not in('otherapp','thirdapp',BAR) and x.id!=MAIN.id and x.get_geometry().width>300]
            if not q: break
            if wm in('none','sway'): break
            sp.run(['xdotool','windowactivate',str(q[0].id)],env=env,stderr=sp.DEVNULL); time.sleep(.15); xdo('key','ctrl+w'); time.sleep(.25)
        if littles(): break
if want and any(k.startswith('hold-taps') for k in want):
    rate(300,25); n=int(next(k for k in want if k.startswith('hold-taps'))[9:] or 200)
    for w in ('page field','other app'):
        lost=[]
        for i in range(n):
            gap=(0,.03,.1,.3)[i%4]
            if i%20==0: close_bar(); front(w)
            press(); o=until(bar,2); time.sleep(gap); press(); c=until(lambda: not bar(),2)
            if not(o and c): lost.append((i,gap,'open' if not o else 'close')); close_bar(); front(w)
        say(f'{n} double taps, '+w,not lost,f'{len(lost)} lost {lost[:6]}')
if want and 'hold-sidebar' in want:
    from PIL import Image
    import io
    rate(300,25); front('page field'); g=MAIN.translate_coords(root,0,0); x,y=abs(g.x),abs(g.y); r=[]
    def px():
        im=Image.open(io.BytesIO(sp.run(['import','-window','root','-crop',f'160x300+{x+10}+{y+500}','ppm:-'],env=env,capture_output=True).stdout)).convert("L").resize((8,8)); return sum(im.tobytes())//64
    sp.run(['xdotool','key','ctrl+s'],env=env); time.sleep(1); hid=px(); shot('sidebar-hidden'); xdo('key','ctrl+s'); time.sleep(1); shown=px()
    xdo('keydown','ctrl','keydown','s'); e=time.time()+3
    while time.time()<e: r.append(px())
    xdo('keyup','s','keyup','ctrl'); print('sidebar held: shown',shown,'hidden',hid,'samples',r,flush=True)

if want and 'probe-sidebar' in want:
    for w in ('page field','sidebar'):
        close_bar(); front(w); print(w,'before',focus(),flush=True)
        for i in range(4):
            press(); time.sleep(.6); print(w,i,'bar','.x'[bar()],'focus',focus(),flush=True); shot(f'probe-{w[:4]}-{i}')
if want and 'probe-linger' in want:
    for lag in (.05,.6):
        for w in ('page field','sidebar'):
            close_bar(); front(w); down(); until(bar,2); xdo('keyup','alt','keyup','ctrl','sleep',lag,'keyup','k'); time.sleep(.3); shot(f'lag-{lag}-{w[:4]}'); a=hits[:]; xdo('type','--delay','30',f'127.0.0.1:{P}/z{int(lag*100)}{w[0]}'); time.sleep(.4); shot(f'typed-{lag}-{w[:4]}'); xdo('key','Return'); time.sleep(1.2); shot(f'sent-{lag}-{w[:4]}'); print(w,lag,hits[len(a):],'focus',focus(),flush=True); close_bar(); close_littles()
if want and 'probe-leak' in want:
    n=0; T=12
    for i in range(T):
        close_bar(); w=('page field','sidebar')[i%2]; front(w); down(); until(bar,2); xdo('keyup','alt','keyup','ctrl','sleep','.6','keyup','k'); time.sleep(.2); shot(f'leak-{i}'); im=sp.run(['convert',f'{out}/leak-{i}.png','-crop','90x20+527+238','-format','%[fx:standard_deviation]','info:'],capture_output=True,text=True).stdout; print(i,w,im,flush=True); close_bar()
if want and 'hold-film' in want:
    rate(300,25); run('keys','python3',LAB+'/keys.py'); close_bar(); front('page field'); time.sleep(.5); sp.run(os.environ['FILM'].split()); time.sleep(1.2)
    print('film held:',brief(hold(3)),flush=True); time.sleep(1.3); shot('film-held'); xdo('keydown','ctrl','keydown','alt','keydown','k','sleep','.12','keyup','k','keyup','alt','keyup','ctrl'); time.sleep(1.3); print('after the next press','.x'[bar()],flush=True)
if want and 'hold-linger' in want: rate(300,25); linger('page field')
if want and 'hold-instant' in want:
    rate(300,25); lost=[]; T=150; close_bar(); front('page field'); late=[]
    for i in range(T):
        press(); o=until(bar,2); f=True; press(); c=until(lambda: not bar(),1)
        if not(o and c): lost.append((i,'open' if not o else 'close','bar had keyboard' if f else 'bar had no keyboard yet')); close_bar(); front('page field')
        late.append(f)
        if i%25==24: close_bar(); front('page field')
    say(f'{T} instant double taps, page field',not lost,f'{len(lost)} lost {lost[:8]}, keyboard already in the bar {sum(late)} of {T}')
if want and 'hold-mini' in want:
    bad=[]; T=30; sp.run(['xdotool','windowminimize',str(MAIN.id)],env=env); time.sleep(.6)
    for i in range(T):
        focus_other(); open_bar(); xdo('key','Escape'); c=until(lambda: not bar(),2); time.sleep(.35); f=focus()
        if not c or f!='otherapp': bad.append((i,c,f))
        close_bar()
    say(f'{T} times Escape, back to the other app',not bad,f'{len(bad)} wrong {bad[:5]}')
if want and 'hold-button' in want:
    from PIL import Image,ImageChops
    import io
    rate(*map(int,os.environ.get('RATE','120,60').split(','))); front('page field'); xdo('key','ctrl+comma'); time.sleep(3)
    def full(): return Image.open(io.BytesIO(sp.run(['import','-window','root','ppm:-'],env=env,capture_output=True).stdout)).convert('L')
    def diff(a,b): return ImageChops.difference(a,b).point(lambda v:255 if v>40 else 0).getbbox()
    def level(b):
        r=root.get_image(b[0],b[1],max(1,b[2]-b[0]),max(1,b[3]-b[1]),X.ZPixmap,0xffffff).data; return sum(r[::4])//max(1,len(r[::4]))
    for n in range(1,9):
        xdo('key','Tab'); time.sleep(.3); a=full(); xdo('key','space'); time.sleep(.6); b=full(); box=diff(a,b)
        if focus()!='Settings': break
        if not box or (box[2]-box[0])*(box[3]-box[1])>30000: xdo('key','Escape'); time.sleep(.2); continue
        on=level(box); xdo('key','space'); time.sleep(.6); off=level(box)
        if abs(on-off)<6: continue
        for KEY in ('space','Return'):
          xdo('keydown',KEY); v=[]; e=time.time()+2
          while time.time()<e: v.append(level(box)); time.sleep(.004)
          xdo('keyup',KEY); time.sleep(.6); end=level(box); st=[abs(x-on)<abs(x-off) for x in v]; flips=sum(x!=y for x,y in zip(st,st[1:]))
          print('control',n,KEY,box,'levels on',on,'off',off,'| 2 s hold: flips',flips,'in',len(v),'samples, after release','on' if abs(end-on)<abs(end-off) else 'off',flush=True); shot(f'button-{n}')

if want and 'hold-close' in want and wm!='none':
    rate(300,25); front('page field')
    def browsers(): return [w for n,w in tops() if n not in('otherapp','thirdapp',BAR) and w.get_geometry().width>300]
    for _ in range(3):
        n=len(browsers()); xdo('key','ctrl+n'); until(lambda: len(browsers())>n,5); time.sleep(1)
    n=len(browsers()); xdo('keydown','ctrl','keydown','shift','keydown','w'); time.sleep(2.5); xdo('keyup','w','keyup','shift','keyup','ctrl'); time.sleep(1); m=len(browsers())
    say('held Ctrl+Shift+W closes one window',n>=3 and n-m==1,f'{n} windows before, {m} after')
if want and 'hold-then-tap' in want:
    rate(200,40)
    for where in ('page field','sidebar'):
        bad=[]; T=24
        for i in range(T):
            gap=(.0,.05,.12,.2)[i%4]; close_bar(); front(where); down(); o=until(bar,2); time.sleep(.5); still=bar(); up(); time.sleep(gap); press(); c=until(lambda: not bar(),1.5)
            if not(o and still and c): bad.append((i,gap,o,still,c))
        say(f'{T} holds, then a press at once, {where}',not bad,f'{len(bad)} lost {bad[:5]}')
        bad=[]
        for i in range(T):
            gap=(.0,.05,.12,.2)[i%4]; close_bar(); front(where); down(); o=until(bar,2); time.sleep(.5); up(); xdo('key','Escape'); c=until(lambda: not bar(),1.5); time.sleep(gap); press(); a=until(bar,1.5)
            if not(o and c and a): bad.append((i,gap,o,c,a))
        say(f'{T} holds, Escape, then a press at once, {where}',not bad,f'{len(bad)} lost {bad[:5]}')
if want and 'film-button' in want:
    from PIL import Image,ImageDraw,ImageFont
    rate(120,60); front('page field'); xdo('key','ctrl+comma'); time.sleep(3); xdo('key','Tab'); time.sleep(.3); xdo('key','Tab'); time.sleep(.6)
    w=win('Settings'); g=w.get_geometry(); o=w.translate_coords(root,0,0); x,y=abs(o.x),abs(o.y); W=min(g.width,1600-x)//2*2; H=min(g.height,1000-y)//2*2
    font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf',26)
    def sign(text,color):
        im=Image.new('RGB',(W,48),color); ImageDraw.Draw(im).text((16,8),text,fill='white',font=font)
        p=root.create_pixmap(W,48,d.screen().root_depth); p.put_pil_image(p.create_gc(),0,0,im)
        s=root.create_window(x,y+H-48,W,48,0,d.screen().root_depth,background_pixmap=p,override_redirect=True); s.map(); s.configure(stack_mode=X.Above); d.sync(); return s
    title=os.environ['TITLE']; a=sign(f'{title}: Space is up','#555555')
    rec=sp.Popen(['ffmpeg','-y','-loglevel','error','-f','x11grab','-framerate','30','-video_size',f'{W}x{H}','-i',f'{D}+{x},{y}','-c:v','libx264','-preset','ultrafast','-pix_fmt','yuv420p',f'{out}/film.mp4'],env=env,stdin=sp.PIPE)
    time.sleep(2); b=sign(f'{title}: Space is held down','#b3261e'); xdo('keydown','space'); time.sleep(4); xdo('keyup','space'); b.destroy(); d.sync(); time.sleep(2)
    rec.communicate(b'q',timeout=20); print('control film',W,H,os.path.getsize(f'{out}/film.mp4'),flush=True)

def begin():
    if 'ibus' in want and 'bar' not in want: front('address bar')
    else: close_bar(); focus_other(); open_bar()
    hits.clear()
if want and 'taps-button' in want:
    rate(300,25); front('page field'); xdo('key','ctrl+comma'); time.sleep(3); g=None
    def level(b):
        r=root.get_image(b[0],b[1],b[2]-b[0],b[3]-b[1],X.ZPixmap,0xffffff).data; return sum(r)//len(r)
    o=MAIN.translate_coords(root,0,0); ox,oy=abs(o.x),abs(o.y); boxes=[(ox+1018,oy+244,ox+1056,oy+262)]; print('control window at',ox,oy,flush=True)
    def settled(b):
        time.sleep(.25); a=level(b); e=time.time()+2
        while time.time()<e:
            time.sleep(.1); c=level(b)
            if c==a: return c
            a=c
        return a
    b=boxes[0]
    for n in range(1,14):
        xdo('key','Tab'); time.sleep(.3)
        if n<3: continue
        was=settled(b); xdo('key','space'); now=settled(b)
        if abs(now-was)<=4: shot(f'tab-{n}'); xdo('key','Escape'); time.sleep(.8); continue
        xdo('key','space'); back=settled(b)
        if abs(back-was)<3: g,on,off=b,now,was; break
    shot('switch'); print('control switch',n,g,on if g else '',off if g else '',flush=True)
    st=lambda: abs(settled(g)-on)<abs(settled(g)-off)
    t=lambda ms: ('keydown','space','sleep','.02','keyup','space','sleep',str(ms/1000),'keydown','space','sleep','.02','keyup','space')
    many='many' in want; pairs=150 if many else 50
    for what,args in ([('xdotool key space space',('key','space','space')),('30 ms apart',t(30))] if many else [('2 ms apart',t(2)),('30 ms apart',t(30)),('100 ms apart',t(100)),('xdotool key space space',('key','space','space')),('xdotool key --delay 0 space space',('key','--delay','0','space','space'))]):
        if not g: print('control double taps NO SWITCH FOUND'); break
        lost=one=0; was=st()
        for i in range(pairs):
            xdo(*args); now=st(); lost+=now!=was; was=now
            if i%10==0: xdo('key','space'); now=st(); one+=now==was; was=now
        print('control double taps',what+': one tap lost',lost,f'of {pairs}, single taps lost',one,'of 5',flush=True)
if want and 'held-text' in want:
    rate(300,25); begin(); time.sleep(1); xdo('key','Escape')
    for i in range(4):
        begin(); xdo('type','--delay','40',f'127.0.0.1:{P}/'); xdo('keydown','a','sleep','1.5','keyup','a'); time.sleep(.3); xdo('keydown','BackSpace','sleep','.6','keyup','BackSpace'); time.sleep(.3); xdo('type','--delay','40','b'); xdo('key','Return'); until(lambda:hits,3)
        print('control held text a left',[h.count('a') for h in hits if h.startswith('/a')][:1],'then b' if any(h[-1:]=='b' for h in hits) else 'no b',flush=True)
if want and ('compose' in want or 'remap' in want):
    if 'compose' in want: sp.run(['setxkbmap','-layout','us','-variant','intl'],env=env); time.sleep(1)
    got=[]
    for i in range(40):
        begin(); xdo('type','--delay','40',f'127.0.0.1:{P}/'); xdo('key','dead_acute'); time.sleep(.2); xdo('key','e'); time.sleep(.2); xdo('key','Return'); until(lambda:hits,3); got.append(hits[0] if hits else 'nothing')
    print('control composing',{x:got.count(x) for x in set(got)},flush=True)
if want and 'pinyin' in want:
    got=[]
    begin(); sp.run(['ibus','engine','libpinyin'],env=env); time.sleep(2); xdo('key','Escape')
    for i in range(20):
        begin(); time.sleep(.3); xdo('key','Shift_L'); time.sleep(.2); xdo('type','--delay','40',f'127.0.0.1:{P}/'); time.sleep(.3); xdo('key','Shift_L'); time.sleep(.2); xdo('type','--delay','60','nihao'); time.sleep(.8)
        if i==0: print('ibus engine',sp.run(['ibus','engine'],env=env,capture_output=True,text=True).stdout.strip(),flush=True); shot('pinyin')
        xdo('key','space'); time.sleep(.4)
        if i==0: shot('picked')
        xdo('key','Return'); until(lambda:hits,3); got.append(__import__('urllib.parse').parse.unquote(hits[0]) if hits else 'nothing')
        if got[-1]!='/你好' and got.count(got[-1])==1: shot(f'odd-{i}')
    print('control pinyin composing',{x:got.count(x) for x in set(got)},flush=True)
if want: xim('at the end')
