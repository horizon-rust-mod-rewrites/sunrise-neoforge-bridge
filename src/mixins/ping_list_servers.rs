fn ping_list_servers(screen: &Screen) {
    let Screen::List {
        servers,
        pings,
        icons,
        ..
    } = screen
    else {
        return;
    };

    type StateMap = HashMap<String, Ping>;
    type Entry = (std::sync::Weak<Mutex<HashMap<String, Ping>>>, StateMap);
    static BRIDGE_PINGS: std::sync::OnceLock<Mutex<Vec<Entry>>> = std::sync::OnceLock::new();

    let state = BRIDGE_PINGS.get_or_init(|| Mutex::new(Vec::new()));
    let weak = Arc::downgrade(pings);
    let mut to_spawn: Vec<(String, String)> = Vec::new();
    let mut to_restore: Vec<(String, Ping)> = Vec::new();

    {
        let mut entries = state.lock().unwrap();
        entries.retain(|(w, _)| w.strong_count() > 0);
        let entry_idx = match entries.iter().position(|(w, _)| w.ptr_eq(&weak)) {
            Some(i) => i,
            None => {
                entries.push((weak.clone(), HashMap::new()));
                entries.len() - 1
            }
        };
        let tracked = &mut entries[entry_idx].1;
        let current = pings.lock().unwrap();

        for s in servers {
            let rewritten = mod_sunrise_neoforge_bridge::rewrite_join_address(&s.ip);
            if rewritten == s.ip.as_str() {
                continue;
            }
            match tracked.get(&s.ip) {
                None => {
                    tracked.insert(s.ip.clone(), Ping::Pinging);
                    to_spawn.push((s.ip.clone(), rewritten.to_owned()));
                }
                Some(bridge_ping) => {
                    // If the stock `sunrise-ping` thread overwrote our entry with
                    // `Ping::Failed(...)` for the raw `nf://` address, restore ours.
                    if matches!(current.get(&s.ip), Some(Ping::Failed(_)))
                        && !matches!(bridge_ping, Ping::Failed(_))
                    {
                        to_restore.push((s.ip.clone(), bridge_ping.clone()));
                    }
                }
            }
        }
    }

    if !to_restore.is_empty() || !to_spawn.is_empty() {
        let mut map = pings.lock().unwrap();
        for (addr, ping) in to_restore {
            map.insert(addr, ping);
        }
        for (addr, _) in &to_spawn {
            map.insert(addr.clone(), Ping::Pinging);
        }
    }

    for (address, ping_target) in to_spawn {
        let pings = pings.clone();
        let icons = icons.clone();
        let weak = weak.clone();
        let _ = std::thread::Builder::new()
            .name("sunrise-nf-ping".into())
            .spawn(move || {
                let result = match crate::net::ping(&ping_target, Duration::from_secs(5)) {
                    Ok((json, ms)) => {
                        let motd = crate::component::to_text(&json["description"], &mut |s| {
                            Text::literal(s)
                        });
                        let players = json["players"].as_object().map(|p| {
                            (
                                p.get("online").and_then(|n| n.as_i64()).unwrap_or(0),
                                p.get("max").and_then(|n| n.as_i64()).unwrap_or(0),
                            )
                        });
                        let player_list = players
                            .map(|(online, _)| player_list(&json["players"], online))
                            .unwrap_or_default();
                        let version = json["version"]["name"].as_str().unwrap_or("?").to_owned();
                        let protocol = json["version"]["protocol"].as_i64().unwrap_or(0);
                        let version_text = if json["version"].is_object() {
                            Text::literal(version.clone())
                        } else {
                            Text::translate("multiplayer.status.old", &[])
                        };
                        if let Some(png) = favicon_bytes(&json) {
                            let pixels = icon_pixels(&png);
                            match &pixels {
                                Some(p) => icons.lock().unwrap().insert(address.clone(), p.clone()),
                                None => icons.lock().unwrap().remove(&address),
                            };
                        }
                        if protocol == i64::from(sunrise_protocol::PROTOCOL_VERSION) {
                            Ping::Ok {
                                motd,
                                players,
                                player_list,
                                ms,
                                version,
                            }
                        } else {
                            Ping::Incompatible {
                                motd,
                                players,
                                player_list,
                                version: version_text,
                            }
                        }
                    }
                    Err(e) => Ping::Failed(e),
                };

                if let Some(state) = BRIDGE_PINGS.get() {
                    let mut entries = state.lock().unwrap();
                    if let Some((_, tracked)) = entries.iter_mut().find(|(w, _)| w.ptr_eq(&weak)) {
                        tracked.insert(address.clone(), result.clone());
                    }
                }
                pings.lock().unwrap().insert(address, result);
            });
    }
}
