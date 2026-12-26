import array,os,socket,sys,threading,time
src,dst,delay=int(sys.argv[1]),int(sys.argv[2]),float(sys.argv[3])/1000
assert src>0 and dst>0
path=f'/tmp/.X11-unix/X{src}'
if os.path.exists(path): os.unlink(path)
L=socket.socket(socket.AF_UNIX); L.bind(path); L.listen(64)
split=[0]
def recv(s):
    data,anc,_,_=s.recvmsg(65536,socket.CMSG_SPACE(64)); fds=array.array('i')
    for lv,ty,d in anc:
        if lv==socket.SOL_SOCKET and ty==socket.SCM_RIGHTS: fds.frombytes(d[:len(d)-len(d)%4])
    return data,list(fds)
def send(s,data,fds):
    while data:
        n=s.sendmsg([data],[(socket.SOL_SOCKET,socket.SCM_RIGHTS,array.array('i',fds))] if fds else [])
        for f in fds: os.close(f)
        fds=[]; data=data[n:]
def up(c,x):
    try:
        while True:
            d,f=recv(c)
            if not d: break
            send(x,d,f)
    except OSError: pass
    for s in (c,x):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
def down(x,c):
    buf=b''; setup=True; skip=0
    try:
        while True:
            d,f=recv(x)
            if not d: break
            buf+=d; at=0; cut=0
            while True:
                if skip:
                    n=min(skip,len(buf)-at); at+=n; skip-=n
                    if skip: break
                if len(buf)-at<(8 if setup else 32): break
                if setup: skip=8+4*int.from_bytes(buf[at+6:at+8],'little'); setup=False; continue
                t=buf[at]&127; at+=32
                if t in(1,35): skip=4*int.from_bytes(buf[at-28:at-24],'little')
                if t==3: send(c,buf[cut:at],f); f=[]; cut=at; split[0]+=1; time.sleep(delay)
            if at>cut or f: send(c,buf[cut:at],f)
            buf=buf[at:]
    except OSError: pass
    for s in (c,x):
        try: s.shutdown(socket.SHUT_RDWR)
        except OSError: pass
print('ready',flush=True)
while True:
    c,_=L.accept(); x=socket.socket(socket.AF_UNIX); x.connect(f'/tmp/.X11-unix/X{dst}')
    threading.Thread(target=up,args=(c,x),daemon=True).start(); threading.Thread(target=down,args=(x,c),daemon=True).start()
