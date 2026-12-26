import sys
from Xlib import display,X,XK
name,x,y,log=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),sys.argv[4]
d=display.Display(); s=d.screen()
w=s.root.create_window(x,y,300,160,0,s.root_depth,event_mask=X.KeyPressMask|X.ButtonPressMask|X.ExposureMask,background_pixel=0xffcc66)
w.set_wm_name(name); w.set_wm_class(name,name); w.set_wm_normal_hints(flags=1|2|4,min_width=300,min_height=160)
w.map(); g=w.create_gc(foreground=0); d.flush(); out=open(log,'a',buffering=1); buf=''
while True:
    e=d.next_event()
    if e.type==X.KeyPress:
        k=d.keycode_to_keysym(e.detail,0)
        if 32<=k<127: out.write(chr(k)); out.flush(); buf+=chr(k)
    w.clear_area(0,0,0,0); w.draw_text(g,10,40,(name+': '+buf[-30:]).encode()); d.flush()
