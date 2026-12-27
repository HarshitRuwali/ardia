import os,time,select,ctypes as C,subprocess as sp
D=os.environ['PRIVATE_DISPLAY']
if D in('',':0'): raise SystemExit('refusing display '+repr(D))
os.environ['DISPLAY']=D
from Xlib import display,X
x=C.CDLL('libxcb.so.1'); libc=C.CDLL('libc.so.6')
x.xcb_connect.restype=C.c_void_p; x.xcb_poll_for_event.restype=C.POINTER(C.c_uint8); x.xcb_poll_for_event.argtypes=[C.c_void_p]; x.xcb_get_file_descriptor.argtypes=[C.c_void_p]; x.xcb_flush.argtypes=[C.c_void_p]
x.xcb_generate_id.argtypes=[C.c_void_p]; x.xcb_generate_id.restype=C.c_uint32
libc.free.argtypes=[C.c_void_p]
d=display.Display(); s=d.screen(); w=s.root.create_window(0,0,200,100,0,s.root_depth); w.map(); d.sync()
c=x.xcb_connect(None,None); x.xcb_change_window_attributes.argtypes=[C.c_void_p,C.c_uint32,C.c_uint32,C.POINTER(C.c_uint32)]
x.xcb_change_window_attributes(c,w.id,2048,(C.c_uint32*1)(3)); x.xcb_flush(c); fd=x.xcb_get_file_descriptor(c)
if os.environ.get('DETECT'):
    k=C.CDLL('libxcb-xkb.so.1'); k.xcb_xkb_use_extension.argtypes=[C.c_void_p,C.c_uint16,C.c_uint16]; k.xcb_xkb_use_extension(c,1,0)
    k.xcb_xkb_per_client_flags.argtypes=[C.c_void_p,C.c_uint16]+[C.c_uint32]*5; k.xcb_xkb_per_client_flags(c,0x100,1,1,0,0,0); x.xcb_flush(c)
time.sleep(.4); w.set_input_focus(X.RevertToParent,X.CurrentTime); d.sync()
burn=[sp.Popen(['python3','-c','while 1: pass']) for _ in range(int(os.environ.get('BURN','3')))]
try:
    sp.run(['xset','r','rate','120','60']); sp.run(['xdotool','keydown','w']); end=time.time()+20; pairs=lone=presses=0; busy=float(os.environ.get('BUSY','.004'))
    while time.time()<end:
        select.select([fd],[],[],.2); last=None
        while True:
            e=x.xcb_poll_for_event(c)
            if not e: break
            t=e[0]&127; tm=int.from_bytes(bytes(e[4:8]),'little'); libc.free(e)
            if t==3: last=tm
            if t==2:
                presses+=1
                pairs+=last==tm; last=None
        if last is not None: lone+=1
        time.sleep(busy)
    print('detectable',bool(os.environ.get('DETECT')),'presses',presses,'xcb pairs',pairs,'release with no press in the same drain',lone,flush=True)
finally:
    sp.run(['xdotool','keyup','w']); [b.kill() for b in burn]
