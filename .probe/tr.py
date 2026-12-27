p='crates/ardia-state/src/actions/closing.rs'; s=open(p).read()
a="        let gone: HashSet<TabId> = ids\n            .iter()\n            .filter(|id| self.s.tabs.contains_key(*id))\n            .cloned()\n            .collect();\n        if gone.is_empty() {\n            return Vec::new();"
assert s.count(a)==1
b="""        if std::env::var("TR").is_ok() { for t in ids.iter().filter_map(|id| self.s.tabs.get(id)) { let bt = std::backtrace::Backtrace::force_capture().to_string(); let at: Vec<&str> = bt.lines().map(str::trim).filter(|l| l.contains("ardia_state::") && !l.contains("closure")).take(7).collect(); println!("PROBE trace remove {} pin={:?} key={} in_pinned={} record={record} by {}", t.id, t.pin, t.pin_key(), self.s.in_pinned_container(t.id.as_str()), at.join(" < ")); } }
"""
open(p,'w').write(s.replace(a,b+a))
