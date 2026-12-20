//! Announces this pultd on the local network (mDNS `_pult._tcp`), so the
//! Pult app can list it. TXT: `show` (current show name), `https` (port of
//! the HTTPS UI, if any), `version`.

use std::time::Duration;

pub const SERVICE: &str = "_pult._tcp.local.";

pub fn spawn(engine: crate::engine::Shared, port: u16, https: Option<u16>) {
    std::thread::Builder::new()
        .name("announce".into())
        .spawn(move || run(engine, port, https))
        .expect("announce thread");
}

fn host() -> String {
    std::process::Command::new("hostname")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .trim_end_matches(".local")
                .to_string()
        })
        .filter(|h| {
            !h.is_empty()
                && h.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
        })
        .unwrap_or_else(|| "pultd".into())
}

fn run(engine: crate::engine::Shared, port: u16, https: Option<u16>) {
    let Ok(daemon) = mdns_sd::ServiceDaemon::new() else {
        tracing::warn!("cannot announce pultd on the network (mDNS)");
        return;
    };
    let host = host();
    let mut shown: Option<String> = None;
    loop {
        // Re-announced when the show's name changes.
        let show = crate::engine::lock(&engine).show.name.clone();
        if shown.as_ref() != Some(&show) {
            let mut txt = vec![
                ("show", show.clone()),
                ("version", env!("CARGO_PKG_VERSION").to_string()),
            ];
            if let Some(p) = https {
                txt.push(("https", p.to_string()));
            }
            match mdns_sd::ServiceInfo::new(
                SERVICE,
                &host,
                &format!("{host}.local."),
                "",
                port,
                &txt[..],
            ) {
                Ok(info) => {
                    if let Err(e) = daemon.register(info.enable_addr_auto()) {
                        tracing::warn!("mDNS announce: {e}");
                    }
                }
                Err(e) => tracing::warn!("mDNS announce: {e}"),
            }
            shown = Some(show);
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}
