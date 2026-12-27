import glob,sys,collections
def load(v):
    d={}
    for f in glob.glob(v+'-*.txt'):
        for l in open(f):
            if l.startswith('KP D '):
                p=l[5:].rstrip('\n').split('\t'); d[int(p[0])]=p[1:]
    return d
S=lambda x:set(eval(x)) if x!='{}' else set()
main,again=load('main'),load('again')
show='-v' in sys.argv; names=[a for a in sys.argv[1:] if a!='-v']
for start in ('same pins on both, never renamed','old keys swapped'):
    print('##',start)
    for v in names:
        g=load(v); assert len(g)>=1000, f'{v}: only {len(g)} sequences, no comparison'; c=collections.Counter(); ex=collections.defaultdict(list); n=0
        base=main if v!='main' else again
        others=[m for m in ((main,again) if v not in('main','again') else ([again] if v=='main' else [main]))]
        for s,x in g.items():
            if (x[0][0]=='0')!=(start[0]=='o') or len(x)<3: continue
            n+=1; ms=[m[s] for m in others]
            for i,k in ((1,'lost pin'),(2,'closed by itself'),(3,'shared key')):
                a,b=S(x[i]),set().union(*[S(m[i]) for m in ms])
                if a and not b: c[k]+=1; ex[k].append(s)
            clean=all(not S(m[1]) and not S(m[2]) and not S(m[3]) for m in ms)
            if clean and int(x[5])>max(int(m[5]) for m in ms): c['more tabs, main clean']+=1; ex['more tabs, main clean'].append(s)
            if clean and int(x[5])<min(int(m[5]) for m in ms): c['fewer tabs, main clean']+=1
        print(f'  {v:8} of {n}: worse than main ->',dict(sorted(c.items())))
        if show:
            for k,l in ex.items():
                for s in sorted(l,key=lambda s:len(g[s][-1]))[:2]: print('      ',k,s,g[s][1:7],g[s][7],'\n          main',main[s][1:7],main[s][7],'\n          ',g[s][-1][:330])
