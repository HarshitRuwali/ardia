import sys,time
from Xlib import display,X
from Xlib.ext import record
from Xlib.protocol import rq
c=display.Display(); r=display.Display()
ctx=r.record_create_context(0,[record.AllClients],[dict(core_requests=(0,0),core_replies=(0,0),ext_requests=(0,0,0,0),ext_replies=(0,0,0,0),delivered_events=(X.KeyPress,X.KeyRelease),device_events=(0,0),errors=(0,0),client_started=False,client_died=False)])
def cb(p):
    data=p.data
    while len(data):
        e,data=rq.EventField(None).parse_binary_value(data,r.display,None,None)
        if e.type in(X.KeyPress,X.KeyRelease): print('%.4f %s client %x window %x key %d time %d state %d'%(time.time(),'DOWN' if e.type==X.KeyPress else 'up',p.id_base,e.event.id if hasattr(e,'event') and hasattr(e.event,'id') else getattr(e.window,'id',0),e.detail,e.time,e.state),flush=True)
r.record_enable_context(ctx,cb)
