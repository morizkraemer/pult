//! pultd: the Pult engine daemon.

mod announce;
mod api;
mod decks;
mod engine;
mod hid;
mod input;
mod library;
mod link;
mod output;
mod output_switch;
mod rights;
mod station;
mod tls;

use clap::Parser;
use engine::{Engine, Shared};
use pult_core::sample::default_show;
use pult_core::showfile::{slug, ShowFileError, ShowStore};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Parser, Debug)]
#[command(version, about = "Pult lighting engine")]
struct Args {
    /// Address for the WebSocket API and debug page.
    #[arg(long, default_value = "0.0.0.0:7400")]
    listen: SocketAddr,
    /// Folder holding versioned show files.
    #[arg(long, default_value = "shows")]
    shows: PathBuf,
    /// Show to load (latest version), default "Pult". Starts with the
    /// standard show (ten Showtec Sunstrip Active, 10 Channel) if it has
    /// never been saved. Without --show, Pult comes back to the autosave
    /// of whatever show was loaded last.
    #[arg(long)]
    show: Option<String>,
    /// Load a specific saved version instead of the latest (skips the
    /// autosave).
    #[arg(long)]
    show_version: Option<u32>,
    /// Ignore the autosave and start from the saved show. The autosave is
    /// replaced within a second of starting.
    #[arg(long)]
    fresh: bool,
    /// Send all Art-Net here instead of the show's configured destinations,
    /// e.g. the node at 192.168.178.127.
    #[arg(long)]
    artnet_dest: Option<String>,
    /// Local IPv4 to send Art-Net and sACN from. Overrides the show's
    /// output interface setting.
    #[arg(long)]
    artnet_bind: Option<Ipv4Addr>,
    /// Turn off sACN output even if the show has sACN routes.
    #[arg(long)]
    no_sacn: bool,
    /// Folder with the built web UI (`ui/dist`, made by `npm run build` in
    /// `ui/`). Served at `/`; without it `/` shows the debug page.
    #[arg(long, default_value = "ui/dist")]
    ui: PathBuf,
    /// Folder for the local fixture library (downloaded and imported
    /// fixture types, GDTF Share login). Not part of any show.
    #[arg(long, default_value = "library")]
    library: PathBuf,
    /// HTTPS certificate (PEM), with --tls-key. Without it pultd makes its
    /// own self-signed one in certs/. Pult is always also served over HTTPS
    /// on --https-listen: browsers allow controllers (Web MIDI, WebHID),
    /// wake lock and app install only there.
    #[arg(long, requires = "tls_key")]
    tls_cert: Option<PathBuf>,
    /// HTTPS private key (PEM) for --tls-cert.
    #[arg(long, requires = "tls_cert")]
    tls_key: Option<PathBuf>,
    /// Address for HTTPS.
    #[arg(long, default_value = "0.0.0.0:7443")]
    https_listen: SocketAddr,
    /// Output frames per second. 30 like MA3's default DMX refresh rate:
    /// many fixtures misbehave at 44 Hz, and nodes set to 30 Hz pass every
    /// frame on instead of dropping one in three.
    #[arg(long, default_value_t = 30.0)]
    fps: f64,
    /// Don't serve HTTPS (and don't make a certificate).
    #[arg(long)]
    no_https: bool,
}

#[tokio::main]
async fn main() -> anyhow_free::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let args = Args::parse();
    if !(1.0..=60.0).contains(&args.fps) {
        return Err("--fps must be between 1 and 60".into());
    }

    let store = ShowStore::new(&args.shows);
    let autosave = if args.fresh || args.show_version.is_some() {
        None
    } else {
        match store.read_autosave() {
            Ok(a) => a.filter(|a| {
                let wanted = args
                    .show
                    .as_deref()
                    .is_none_or(|s| slug(s) == slug(&a.show.name));
                let current = store.autosave_is_current(a);
                if wanted && !current {
                    tracing::warn!(
                        "autosave of {} is older than its latest saved version; loading that",
                        a.show.name
                    );
                }
                wanted && current
            }),
            Err(e) => {
                tracing::warn!("cannot read the autosave, ignoring it: {e}");
                None
            }
        }
    };
    let show_name = match (&args.show, &autosave) {
        (Some(s), _) => s.clone(),
        (None, Some(a)) => a.show.name.clone(),
        (None, None) => "Pult".to_string(),
    };
    let (show, version) = match store.load(&show_name, args.show_version) {
        Ok((show, info)) => {
            tracing::info!(
                "loaded {} v{} from {}",
                show.name,
                info.version,
                info.path.display()
            );
            (show, Some(info.version))
        }
        Err(ShowFileError::NoVersions(_)) if args.show_version.is_none() => {
            tracing::info!(
                "no saved show {:?}; starting with the standard show, 10 Showtec Sunstrip Active (unsaved)",
                show_name
            );
            let mut s = default_show();
            s.name = show_name.clone();
            (s, None)
        }
        Err(e) => return Err(format!("cannot load show {show_name:?}: {e}").into()),
    };

    let mut engine = Engine::new(show, store, version);
    if let Some(a) = autosave {
        tracing::info!(
            "restored the autosave of {} ({}): programmer, running cues and unsaved changes are back (start with --fresh to skip)",
            a.show.name,
            match a.based_on {
                Some(v) => format!("based on v{v}"),
                None => "never saved".into(),
            }
        );
        engine.restore(a);
    }
    let engine: Shared = Arc::new(Mutex::new(engine));
    engine::spawn_autosave(engine.clone(), ShowStore::new(&args.shows));

    if let Some(d) = &args.artnet_dest {
        tracing::info!("sending all Art-Net to {d}");
    }
    let cid = output::machine_cid();
    {
        let mut e = crate::engine::lock(&engine);
        e.stats.sacn_cid = output::uuid_string(&cid);
        e.stats.overrides = engine::OutputOverrides {
            artnet_dest: args.artnet_dest.clone(),
            interface: args.artnet_bind.map(|ip| ip.to_string()),
            no_sacn: args.no_sacn,
        };
    }
    let (frames, _) = tokio::sync::broadcast::channel(output::FRAMES_KEPT);
    output::spawn_output(
        engine.clone(),
        output::OutputConfig {
            fps: args.fps,
            destination_override: args.artnet_dest.clone(),
            interface_override: args.artnet_bind,
            poll_port: pult_artnet::PORT,
            sacn_off: args.no_sacn,
            sacn_cid: cid,
        },
        frames.clone(),
    );

    let (events, _) = tokio::sync::broadcast::channel(64);
    let ui_dir = args
        .ui
        .join("index.html")
        .is_file()
        .then(|| args.ui.clone());
    match &ui_dir {
        Some(d) => tracing::info!("serving the UI from {}", d.display()),
        None => tracing::warn!(
            "no UI build at {} (run `npm run build` in ui/); / shows the debug page",
            args.ui.display()
        ),
    }
    let library = Arc::new(pult_library::Library::new(&args.library));
    crate::engine::lock(&engine).set_library(library.clone());
    {
        // Every type the loaded show uses, and the types Pult ships with,
        // become available offline.
        let e = crate::engine::lock(&engine);
        let builtin = pult_core::sample::builtin_types();
        for ft in e.show.fixture_types.iter().chain(&builtin) {
            if let Err(err) = library.remember(ft) {
                tracing::warn!("fixture library {}: {err}", args.library.display());
                break;
            }
        }
    }
    let app_state = api::AppState {
        snapshot: Default::default(),
        changed: Default::default(),
        frames,
        engine: engine.clone(),
        clients: Default::default(),
        events,
        library,
        decks: decks::Decks::new(),
        ui: ui_dir.clone(),
    };
    input::spawn(app_state.engine.clone(), app_state.events.clone());
    link::spawn(app_state.engine.clone());
    decks::spawn(app_state.engine.clone(), app_state.decks.clone());
    tokio::spawn(api::broadcaster(app_state.clone()));

    let tls = match (&args.tls_cert, &args.tls_key) {
        _ if args.no_https => None,
        (Some(c), Some(k)) => Some((c.clone(), k.clone())),
        _ => match tls::own_cert() {
            Ok(p) => Some(p),
            Err(e) => {
                tracing::warn!("no HTTPS: {e}");
                None
            }
        },
    };
    // Only reachable from this machine: nothing to announce.
    if !args.listen.ip().is_loopback() {
        announce::spawn(
            app_state.engine.clone(),
            args.listen.port(),
            tls.as_ref().map(|_| args.https_listen.port()),
        );
    }
    let mut router = api::router(app_state, ui_dir);
    if let Some((cert, key)) = &tls {
        // The certificate, for screens that want to trust it for good.
        let pem = std::fs::read(cert).unwrap_or_default();
        router = router.route(
            "/pult.crt",
            axum::routing::get(move || async move {
                (
                    [(
                        axum::http::header::CONTENT_TYPE,
                        "application/x-x509-ca-cert",
                    )],
                    pem,
                )
            }),
        );
        let config = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key)
            .await
            .map_err(|e| format!("cannot read TLS certificate or key: {e}"))?;
        // TCP_NODELAY: small fader and reply messages go out at once.
        let acceptor = axum_server::tls_rustls::RustlsAcceptor::new(config)
            .acceptor(axum_server::accept::NoDelayAcceptor::new());
        let server = axum_server::bind(args.https_listen)
            .acceptor(acceptor)
            .serve(
                router
                    .clone()
                    .into_make_service_with_connect_info::<std::net::SocketAddr>(),
            );
        tracing::info!(
            "UI also on https://{}/ (controllers need this)",
            args.https_listen
        );
        tokio::spawn(async move {
            if let Err(e) = server.await {
                tracing::error!("HTTPS server stopped: {e}");
            }
        });
    }

    // TCP_NODELAY so small messages are not held back by Nagle's algorithm.
    use axum::serve::ListenerExt;
    let listener = tokio::net::TcpListener::bind(args.listen)
        .await?
        .tap_io(|tcp| {
            let _ = tcp.set_nodelay(true);
        });
    tracing::info!(
        "API on ws://{}/ws, UI on http://{}/, debug page on http://{}/debug",
        args.listen,
        args.listen,
        args.listen
    );
    // Screens stay connected, so this does not wait for them to leave.
    let serve = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    );
    tokio::select! {
        r = serve => r?,
        _ = stop_asked() => {}
    }
    // Asked to stop (Pult Engine quits, Ctrl-C): what the autosave has not
    // written yet goes to disk first, so nothing from the last second is lost.
    if let Some(json) = crate::engine::lock(&engine).autosave_json() {
        if let Err(e) = ShowStore::new(&args.shows).write_autosave(&json) {
            tracing::error!("last autosave failed: {e}");
        }
    }
    tracing::info!("stopped");
    Ok(())
}

/// SIGTERM or Ctrl-C.
async fn stop_asked() {
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("stopping");
}

#[cfg(test)]
#[test]
fn cli_is_well_formed() {
    use clap::CommandFactory;
    Args::command().debug_assert();
}

/// Tiny error alias so main can use `?` on anything without pulling in anyhow.
mod anyhow_free {
    pub type Result = std::result::Result<(), Box<dyn std::error::Error>>;
}
