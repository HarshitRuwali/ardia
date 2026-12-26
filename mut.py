import sys
A='crates/ardia-state/src/actions/'; P=A+'profile_moves.rs'
M={'late':(P,'        let left = windows_moved_out(self.s, prev);\n        self.mirror_tabs(prev);\n','        self.mirror_tabs(prev);\n        let left = windows_moved_out(self.s, prev);\n'),
'keep':(P,'        self.record_left_pages(behind);\n','        let _: Vec<Arc<Tab>> = behind;\n'),
'carried':(P,'&& !carried.contains(&(&t.profile_id, t.url.as_str()))','&& carried.len() < usize::MAX'),
'carriedprofile':(P,'if let Some(from) = was.filter(|from| **from != t.profile_id) {','for from in self.s.profiles.keys().filter(|_| was.is_some_and(|from| *from != t.profile_id)) {'),
'carriedhome':(P,'                carried.extend(t.pinned_url.as_deref().map(|home| (from, home)));\n',''),
'nokey':(P,'&& taken.contains(','&& false && taken.contains('),
'parkedkeys':(P,'keys.extend(parked.tabs.iter().map(|t| t.id.clone()));','let _ = parked;'),
'noleft':(P,'    if Arc::ptr_eq(&s.windows, &prev.windows) {','    if true {'),
'unpinned':(P,'                && pinned.contains(id)\n',''),
'sharedapp':(P,'let list = if still_there { &mut sharing } else { &mut out };','let list = if still_there && false { &mut sharing } else { &mut out };'),
'sharedrow':(P,'    out.retain(|left| !sharing.contains(left));\n','    let _ = &sharing;\n'),
'leftregular':(P,'            || !is_regular(s.windows.get(&was.window_id))\n',''),
'stillshown':(P,'            || shows_profile(s, &was.window_id, &was.profile_id)\n',''),
'guard':(A+'pin_mirror.rs','if sigs[i] != want && shows_profile(self.s, id, profile) {','if sigs[i] != want {'),
'nopin':(A+'pin_mirror.rs','for (profile, id) in windows_moved_out(self.s, prev) {','for (profile, id) in windows_moved_out(self.s, prev).into_iter().take(0) {'),
'resort':(P,'        self.restore_splits(&kept_splits, &window);\n        self.reorder_window(&window);\n','        self.restore_splits(&kept_splits, &window);\n'),
'swap':('crates/ardia-state/src/pin_share.rs','        frozen.take_pinned_place(&holder);\n',''),
'icon':('crates/ardia-state/src/tabs/pins.rs','        if self.pin != place.pin || self.pinned_url != place.pinned_url {','        if false {'),
'iconsettle':('crates/ardia-state/src/pin_share.rs','    if into.pinned_url == from.pinned_url {','    if true {')}
if len(sys.argv)<2: print(' '.join(M)); sys.exit()
p,a,b=M[sys.argv[1]]; s=open(p).read(); assert s.count(a)==1,(sys.argv[1],s.count(a)); open(p,'w').write(s.replace(a,b))
