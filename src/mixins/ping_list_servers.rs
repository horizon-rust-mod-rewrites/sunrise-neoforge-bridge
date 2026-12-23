fn ping_list_servers(screen: Screen, saves: &Path) -> Screen {
    let Screen::List {
        ref servers,
        ref pings,
        ref icons,
        ..
    } = screen
    else {
        return screen;
    };

    let mut bridge_targets: Vec<(String, ServerEntry)> = Vec::new();
    for s in servers {
        let rewritten = mod_sunrise_neoforge_bridge::rewrite_join_address(&s.ip);
        if rewritten != s.ip.as_str() {
            let mut entry = s.clone();
            entry.ip = rewritten.to_owned();
            bridge_targets.push((s.ip.clone(), entry));
        }
    }
    if bridge_targets.is_empty() {
        return screen;
    }

    let tmp_pings: Pings = Arc::default();
    let tmp_icons: Icons = Arc::default();
    let rewritten_entries: Vec<ServerEntry> =
        bridge_targets.iter().map(|(_, e)| e.clone()).collect();
    let file = servers_file(saves);

    ping_all(&rewritten_entries, &tmp_pings, &tmp_icons, &file);

    let mappings: Vec<(String, String)> = bridge_targets
        .into_iter()
        .map(|(orig, e)| (orig, e.ip))
        .collect();
    let pings = pings.clone();
    let icons = icons.clone();

    let _ = std::thread::Builder::new()
        .name("sunrise-nf-ping-mirror".into())
        .spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(7);
            let mut remaining = mappings;
            while !remaining.is_empty() && Instant::now() < deadline {
                let mut still_pending = Vec::new();
                for (orig, proxy) in remaining {
                    let state = tmp_pings.lock().unwrap().get(&proxy).cloned();
                    if let Some(icon) = tmp_icons.lock().unwrap().get(&proxy).cloned() {
                        icons.lock().unwrap().insert(orig.clone(), icon);
                    }
                    match state {
                        Some(Ping::Pinging) | None => {
                            let mut dst = pings.lock().unwrap();
                            if matches!(dst.get(&orig), Some(Ping::Failed(_)) | None) {
                                dst.insert(orig.clone(), Ping::Pinging);
                            }
                            still_pending.push((orig, proxy));
                        }
                        Some(done) => {
                            pings.lock().unwrap().insert(orig, done);
                        }
                    }
                }
                remaining = still_pending;
                if !remaining.is_empty() {
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
        });

    screen
}
