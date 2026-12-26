    fn probe(host: &PollLoop, platform: &Rc<dyn Platform>, engine: &RustConnection) {
        const CTRL: u8 = 37;
        let ms = Duration::from_millis;
        let tag = std::env::var("KEYPROBE").unwrap();
        let part = std::env::var("PART").unwrap();
        let elsewhere = create_page(engine);
        engine.map_window(elsewhere).unwrap();
        let (window, xid) = open_window(platform, 9301);
        host.pump_until(|| is_viewable(engine, xid), "the window to map");
        let heard: Rc<RefCell<Vec<(bool, String, Instant)>>> = Rc::default();
        window.on_input(Box::new({
            let heard = heard.clone();
            move |input| {
                match input {
                    PlatformInput::KeyDown(e) => heard.borrow_mut().push((true, e.keystroke.key.clone(), Instant::now())),
                    PlatformInput::KeyUp(e) => heard.borrow_mut().push((false, e.keystroke.key.clone(), Instant::now())),
                    _ => {}
                }
                DispatchEventResult::default()
            }
        }));
        let down = |k: u8| fake_pointer(engine, xproto::KEY_PRESS_EVENT, k, None);
        let up = |k: u8| fake_pointer(engine, xproto::KEY_RELEASE_EVENT, k, None);
        let count = |d: bool| heard.borrow().iter().filter(|h| h.0 == d).count();
        let clear = || { host.pump_for(ms(80)); heard.borrow_mut().clear(); };
        let rate = |a: u32, b: u32| { std::process::Command::new("xset").args(["r", "rate", &a.to_string(), &b.to_string()]).status().unwrap(); };
        for _ in 0..40 {
            focus_window(host, engine, xid);
            heard.borrow_mut().clear();
            down(38); host.pump_for(ms(30)); up(38); host.pump_for(ms(100));
            if count(true) > 0 { break; }
        }
        assert!(count(true) > 0, "RESULT the probe window gets no keys");
        if part == "holds" {
        for (a, b) in [(660, 25), (300, 25), (200, 40), (120, 60), (600, 60)] {
            rate(a, b);
            let (mut downs, mut fake, mut last) = (0, 0, 0);
            for key in [65, 36, 113, 38, 22] {
                clear();
                down(key);
                host.pump_for(ms(2000));
                fake += count(false);
                downs += count(true);
                let before = count(false);
                up(key);
                host.pump_for(ms(200));
                last += count(false) - before;
            }
            eprintln!("RESULT {tag} rate {a}/{b}: presses {downs}, key-ups while held {fake}, on release {last} of 5");
        }
        rate(200, 40);
        clear(); down(38); host.pump_for(ms(100)); down(39); host.pump_for(ms(1000)); up(38); host.pump_for(ms(500)); up(39); host.pump_for(ms(200));
        let each = |k: &str| heard.borrow().iter().filter(|h| !h.0 && h.1 == k).count();
        eprintln!("RESULT {tag} two keys: ups a {} s {}, presses {}", each("a"), each("s"), count(true));
        clear(); down(CTRL); down(38); host.pump_for(ms(1000)); up(CTRL); host.pump_for(ms(300)); up(38); host.pump_for(ms(200));
        eprintln!("RESULT {tag} modifier first: ups {}, presses {}", count(false), count(true));
        clear(); down(38); host.pump_for(ms(600)); focus_window(host, engine, elsewhere); host.pump_for(ms(400)); let away = count(false); focus_window(host, engine, xid); host.pump_for(ms(500)); let back = count(false); up(38); host.pump_for(ms(200));
        eprintln!("RESULT {tag} focus away and back: ups before leaving {away}, after coming back {back}, at the end {}", count(false));
        clear(); down(38); host.pump_for(ms(600)); focus_window(host, engine, elsewhere); up(38); host.pump_for(ms(200)); focus_window(host, engine, xid); let lost = count(false); down(38); host.pump_for(ms(20)); up(38); host.pump_for(ms(200));
        eprintln!("RESULT {tag} let go elsewhere: ups {lost}, then a tap gives {}", count(false) - lost);
        }
        if part == "taps" {
        for gap in [0u64, 500, 1000, 2000, 4000, 8000, 15000, 25000, 60000] {
            clear();
            let taps = 300;
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let sender = std::thread::spawn({
                let done = done.clone();
                move || {
                    let (other, _) = x11rb::connect(None).unwrap();
                    let us = Duration::from_micros;
                    for _ in 0..taps {
                        for tap in 0..2 {
                            fake_pointer(&other, xproto::KEY_PRESS_EVENT, 65, None);
                            std::thread::sleep(us(6000));
                            fake_pointer(&other, xproto::KEY_RELEASE_EVENT, 65, None);
                            if tap == 0 && gap > 0 { std::thread::sleep(us(gap)); }
                        }
                        std::thread::sleep(us(30000));
                    }
                    done.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            });
            while !done.load(std::sync::atomic::Ordering::SeqCst) { host.turn(ms(5)); }
            sender.join().unwrap();
            host.pump_for(ms(200));
            eprintln!("RESULT {tag} double taps {gap} us apart: presses {} ups {} of {}", count(true), count(false), 2 * taps);
        }
        }
        if part == "progs" {
            let spin = |args: &[&str]| {
                clear();
                for _ in 0..200 {
                    let mut child = std::process::Command::new("xdotool").args(args).spawn().unwrap();
                    while child.try_wait().unwrap().is_none() { host.turn(ms(2)); }
                    host.pump_for(ms(20));
                }
                host.pump_for(ms(200));
                eprintln!("RESULT {tag} xdotool {}: presses {} ups {} of 400", args.join(" "), count(true), count(false));
            };
            spin(&["key", "space", "space"]);
            spin(&["key", "--delay", "0", "space", "space"]);
            spin(&["key", "--repeat", "2", "space"]);
            spin(&["type", "aa"]);
            spin(&["type", "--delay", "0", "aa"]);
            spin(&["type", "--delay", "1", "aa"]);
        }
        if part != "waits" { return; }
        let mut waits = Vec::new();
        for _ in 0..500 {
            clear2(&heard); down(65); host.pump_for(ms(8)); clear2(&heard);
            let at = Instant::now(); up(65);
            while count(false) == 0 && at.elapsed() < ms(1000) { host.turn(ms(5)); }
            waits.push(heard.borrow().last().map_or(1_000_000, |h| h.2.duration_since(at).as_micros()));
            host.pump_for(ms(5));
        }
        waits.sort();
        eprintln!("RESULT {tag} key-up after a tap, us: median {} p95 {} p99 {} max {}", waits[250], waits[475], waits[495], waits[499]);
    }

    fn clear2(heard: &RefCell<Vec<(bool, String, Instant)>>) { heard.borrow_mut().clear(); }

