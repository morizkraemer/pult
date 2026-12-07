//! pultd: the Pult engine daemon.

mod api;
mod engine;
mod output;

use clap::Parser;
use engine::{Engine, Shared};
use pult_core::sample::sample_show;
use pult_core::showfile::{ShowFileError, ShowStore};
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
    /// Show to load (latest version). Starts with the built-in sample show if
    /// it has never been saved.
    #[arg(long, default_value = "Sample")]
    show: String,
    /// Load a specific saved version instead of the latest.
    #[arg(long)]
    show_version: Option<u32>,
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
    /// Output frames per second.
    #[arg(long, default_value_t = 44.0)]
    fps: f64,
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
    let (show, version) = match store.load(&args.show, args.show_version) {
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
                "no saved show {:?}; starting with the sample show (unsaved)",
                args.show
            );
            let mut s = sample_show();
            s.name = args.show.clone();
            (s, None)
        }
        Err(e) => return Err(format!("cannot load show {:?}: {e}", args.show).into()),
    };

    let engine: Shared = Arc::new(Mutex::new(Engine::new(show, store, version)));

    // Start on the interface the command line or the show asks for; the
    // output loop follows later changes and reports what it uses.
    let wanted = args.artnet_bind.or_else(|| {
        let e = engine.lock().unwrap();
        e.show
            .output
            .interface
            .as_deref()
            .and_then(|s| s.parse().ok())
    });
    let (socket, on_6454) = match wanted.map(output::bind_socket) {
        Some(Ok(s)) => s,
        Some(Err(err)) => {
            tracing::warn!(
                "cannot send from {:?} ({err}); using the OS default",
                wanted
            );
            output::bind_socket(Ipv4Addr::UNSPECIFIED)?
        }
        None => output::bind_socket(Ipv4Addr::UNSPECIFIED)?,
    };
    if on_6454 {
        output::spawn_poll_responder(engine.clone(), socket.try_clone()?);
    }
    if let Some(d) = &args.artnet_dest {
        tracing::info!("sending all Art-Net to {d}");
    }
    let cid = output::machine_cid();
    {
        let mut e = engine.lock().unwrap();
        e.stats.sacn_cid = output::uuid_string(&cid);
        e.stats.overrides = engine::OutputOverrides {
            artnet_dest: args.artnet_dest.clone(),
            interface: args.artnet_bind.map(|ip| ip.to_string()),
            no_sacn: args.no_sacn,
        };
    }
    output::spawn_output(
        engine.clone(),
        socket,
        output::OutputConfig {
            fps: args.fps,
            destination_override: args.artnet_dest.clone(),
            interface_override: args.artnet_bind,
            sacn_off: args.no_sacn,
            sacn_cid: cid,
        },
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
    let app_state = api::AppState { engine, events };
    tokio::spawn(api::broadcaster(app_state.clone()));

    let listener = tokio::net::TcpListener::bind(args.listen).await?;
    tracing::info!(
        "API on ws://{}/ws, UI on http://{}/, debug page on http://{}/debug",
        args.listen,
        args.listen,
        args.listen
    );
    axum::serve(listener, api::router(app_state, ui_dir)).await?;
    Ok(())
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
