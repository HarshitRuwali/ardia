import sys,time
from Xlib import display,X
from Xlib.ext import xinput
d=display.Display(); d.xinput_query_version() if hasattr(d,'xinput_query_version') else None
M=['Normal','Grab','Ungrab','WhileGrabbed','PassiveGrab','PassiveUngrab']; T=['Ancestor','Virtual','Inferior','Nonlinear','NonlinearVirtual','Pointer','PointerRoot','None']
names={}
def nm(w):
    try: return (w.get_wm_name() or '')[:24]
    except Exception: return ''
def watch(w):
    if w.id not in names:
        names[w.id]=nm(w)
        try: w.change_attributes(event_mask=X.FocusChangeMask|X.SubstructureNotifyMask,onerror=lambda *a:None); w.xinput_select_events([(1,xinput.FocusInMask|xinput.FocusOutMask)])
        except Exception as e: print('watch',repr(e),flush=True)
    elif not names[w.id]: names[w.id]=nm(w)
    try:
        for c in w.query_tree().children: watch(c)
    except Exception: pass
d.set_error_handler(lambda *a:None)
r=d.screen().root; watch(r); d.sync(); print('watching',len(names),[n for n in names.values() if n],flush=True); last=time.time()
def one(e):
    if e.type in(X.FocusIn,X.FocusOut): print('%.3f core %-3s %-24s %x %s/%s'%(time.time(),'IN' if e.type==X.FocusIn else 'OUT',names.get(e.window.id),e.window.id,M[e.mode],T[e.detail]),flush=True)
    elif e.type==35 and e.evtype in(9,10):
        dev,t,src,mode,det,rt,ev,ch=__import__('struct').unpack('<HIHBBIII',bytes(e.data)[:22]); print('%.3f XI   %-3s %-24s %x %s/%s t=%s'%(time.time(),'IN' if e.evtype==9 else 'OUT',names.get(ev),ev,M[mode],T[det],t),flush=True)
    elif e.type in(X.CreateNotify,X.MapNotify): watch(e.window)
while True:
    try:
        while d.pending_events(): one(d.next_event())
    except Exception as x: print('err',repr(x),flush=True)
    if time.time()-last>1: watch(r); d.sync(); last=time.time()
    time.sleep(.003)
