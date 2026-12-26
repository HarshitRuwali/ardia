import os,sys
p='third_party/gpui/gpui_platform/tests/attached_linux.rs'; s=open(p).read(); here=os.path.dirname(os.path.abspath(__file__))
def cut(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
cut('    fn focus_window(host: &PollLoop,',open(here+'/probe.rs').read()+'    fn focus_window(host: &PollLoop,')
w='        wayland_only_sessions_are_refused(&display);\n'
k='        page_follows_the_scene_and_takes_routed_input(&host, &platform, &engine, page);\n'
assert s.count(k)==1
i=s.index('        let host = Rc::new(PollLoop::default());\n',s.index('    pub fn run() {')); j=s.index(k); setup=s[i:j]
print(setup[:1500],file=sys.stderr)
cut('        an_attached_application_runs_embedded();\n        a_page_slot','        if std::env::var_os("KEYPROBE").is_some() { return probe_run(); }\n        an_attached_application_runs_embedded();\n        a_page_slot')
cut('    pub fn run() {','    fn probe_run() {\n        let required = false;\n        let _ = required;\n'+setup+'        let _ = page;\n        if std::env::var_os("ONLYNEW").is_some() { a_release_waits_for_what_the_server_sends_after_it(&host, &platform, &engine); eprintln!("RESULT new test pass"); std::process::exit(0); }\n        probe(&host, &platform, &engine);\n        std::process::exit(0);\n    }\n\n    pub fn run() {')
open(p,'w').write(s)
