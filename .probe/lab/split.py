import os,time,subprocess as sp
D=os.environ['PRIVATE_DISPLAY']
if D in('',':0'): raise SystemExit('refusing display '+repr(D))
os.environ['DISPLAY']=D
from Xlib import display,X
d=display.Display(); s=d.screen(); w=s.root.create_window(0,0,200,100,0,s.root_depth,event_mask=X.KeyPressMask|X.KeyReleaseMask|X.StructureNotifyMask); w.map(); d.sync(); time.sleep(.5); w.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync()
sp.run(['xset','r','rate','120','60']); sp.run(['xdotool','keydown','w']); end=time.time()+40; batches=pairs=split=0; gaps=[]; open_=None
while time.time()<end:
    n=d.pending_events(); b=[d.next_event() for _ in range(n)]; now=time.time()
    b=[e for e in b if e.type in(X.KeyPress,X.KeyRelease)]
    if b:
        batches+=1
        if open_ and b[0].type==X.KeyPress and b[0].time-open_[1]<=20: split+=1; gaps.append((round((now-open_[0])*1000,2),b[0].time-open_[1]))
        pairs+=sum(e.type==X.KeyRelease for e in b); open_=(now,b[-1].time) if b[-1].type==X.KeyRelease else None
sp.run(['xdotool','keyup','w']); print('repeats',pairs,'reads',batches,'release read without its press',split,'gap ms, server time difference',sorted(gaps)[-6:],flush=True)
