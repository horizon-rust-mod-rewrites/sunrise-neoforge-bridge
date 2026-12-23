fn ping_list_servers(saves: &Path) -> ::core::ops::ControlFlow<Screen> {
    let file = servers_file(saves);
    let servers = servers::load(&file);
    let has_bridge = servers
        .iter()
        .any(|s| mod_sunrise_neoforge_bridge::rewrite_join_address(&s.ip) != s.ip.as_str());
    if !has_bridge {
        return ::core::ops::ControlFlow::Continue(());
    }

    let pings: Pings = Arc::default();
    let icons: Icons = Arc::default();
    let mut passthrough = Vec::new();

    for s in &servers {
        let rewritten = mod_sunrise_neoforge_bridge::rewrite_join_address(&s.ip);
        if rewritten == s.ip.as_str() {
            passthrough.push(s.clone());
            continue;
        }
        let address = s.ip.clone();
        let ping_target = rewritten.to_owned();
        pings.lock().unwrap().insert(address.clone(), Ping::Pinging);
        let saved = s.icon.clone();
        if let Some(pixels) = saved
            .as_deref()
            .and_then(crate::skins::base64_decode)
            .and_then(|png| icon_pixels(&png))
        {
            icons.lock().unwrap().insert(address.clone(), pixels);
        }
        let (pings, icons, file) = (pings.clone(), icons.clone(), file.clone());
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
                            let encoded = crate::lan::base64(&png);
                            let pixels = icon_pixels(&png);
                            match &pixels {
                                Some(p) => icons.lock().unwrap().insert(address.clone(), p.clone()),
                                None => icons.lock().unwrap().remove(&address),
                            };
                            let icon = valid_icon(&png).then_some(encoded);
                            if icon != saved {
                                save_icon(&file, &address, icon);
                            }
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
                pings.lock().unwrap().insert(address, result);
            });
    }

    if !passthrough.is_empty() {
        ping_all(&passthrough, &pings, &icons, &file);
    }

    #[cfg(test)]
    let lan = Scanner::for_tests(Vec::new());
    #[cfg(not(test))]
    let lan = Scanner::start();

    ::core::ops::ControlFlow::Break(Screen::List {
        servers,
        selected: None,
        pings,
        icons,
        lan,
        scroll: crate::ui::Scroll::default(),
        held: None,
    })
}
