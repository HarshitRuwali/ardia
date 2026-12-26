import sys
P='crates/ardia-state/src/actions/profile_moves.rs'
M={'nokey':(P,'&& taken.contains(','&& false && taken.contains('),
'parkedkeys':(P,'keys.extend(parked.tabs.iter().map(|t| t.id.clone()));','let _ = parked;'),
'unpinned':(P,'                && pinned.contains(id)\n',''),
'always':(P,'                && taken.contains(self.s.tabs[id].pin_key())\n','')}
if len(sys.argv)<2: print(' '.join(M)); sys.exit()
p,a,b=M[sys.argv[1]]; s=open(p).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(p,'w').write(s.replace(a,b))
