import time
from Xlib import display,X
d=display.Display(); s=d.screen(); r=s.root; k=d.keysym_to_keycode(ord('k'))
w=r.create_window(1080,330,420,90,0,s.root_depth,override_redirect=1,background_pixel=0x202020); w.map(); f=d.open_font('10x20') if '10x20' in d.list_fonts('10x20',1) else None
a=dict(foreground=0xffffff); 
if f: a['font']=f
g=w.create_gc(**a); since=None; last=None
while True:
    m=d.query_keymap(); down=bool(m[k//8]&(1<<(k%8)))
    if down and since is None: since=time.time()
    if not down: since=None
    t='Ctrl+Alt+K: '+(f'held for {time.time()-since:.1f} s' if down else 'up')
    if t!=last: w.change_attributes(background_pixel=0x7a3340 if down else 0x202020); w.clear_area(0,0,0,0); w.draw_text(g,20,52,t.encode()); d.flush(); last=t
    time.sleep(.03)
