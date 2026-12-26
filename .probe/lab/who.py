import sys,time,struct
from Xlib import display,X
from Xlib.ext import record
d=display.Display(); c=display.Display(); out=open(sys.argv[1],'a',buffering=1)
act=c.intern_atom('_NET_ACTIVE_WINDOW')
ctx=d.record_create_context(0,[record.AllClients],[{'core_requests':(25,42),'core_replies':(0,0),'ext_requests':(0,0,0,0),'ext_replies':(0,0,0,0),'delivered_events':(0,0),'device_events':(0,0),'errors':(0,0),'client_started':False,'client_died':False}])
def cb(r):
    b=bytes(r.data)
    while r.category==record.FromClient and len(b)>=4:
        n=struct.unpack('<H',b[2:4])[0]*4 or len(b)
        if b[0]==42: w,t=struct.unpack('<II',b[4:12]); out.write('%.3f client %x SetInputFocus %x time %d\n'%(time.time(),r.id_base,w,t))
        elif b[0]==25 and b[12]&127==33:
            w,ty=struct.unpack('<II',b[16:24]); out.write('%.3f client %x ClientMessage %s window %x\n'%(time.time(),r.id_base,'_NET_ACTIVE_WINDOW' if ty==act else ty,w))
        elif b[0]==28 or b[0]==33: pass
        b=b[n:]
d.record_enable_context(ctx,cb)
