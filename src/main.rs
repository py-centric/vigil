//! Binary entrypoint for the Vigil distributed infrastructure TUI monitor.

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::signal;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};
use vigil::config::Config;
use vigil::tui;
use vigil::tui::app::App;

static SHUTDOWN: AtomicBool = AtomicBool::new(false);

#[tokio::main]
async fn main() -> Result<()> {
    // Parse CLI config + TOML config
    let config = Config::load();

    if config.snapshot {
        let snap = vigil::snapshot::collect_snapshot(&config).await;
        println!("{}", serde_json::to_string_pretty(&snap)?);
        return Ok(());
    }
    if config.prometheus {
        let snap = vigil::snapshot::collect_snapshot(&config).await;
        print!("{}", vigil::snapshot::format_prometheus(&snap));
        return Ok(());
    }

    // Setup logging
    let _guard = setup_logging(&config)?;

    tracing::info!("Starting Vigil...");

    // Setup graceful shutdown signal handler
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();
    tokio::spawn(async move {
        match signal::ctrl_c().await {
            Ok(()) => {
                tracing::info!("SIGINT received, initiating graceful shutdown...");
                shutdown_clone.store(true, Ordering::SeqCst);
                SHUTDOWN.store(true, Ordering::SeqCst);
            }
            Err(e) => {
                tracing::error!("Failed to install SIGINT handler: {}", e);
            }
        }
    });

    // Also handle SIGTERM
    #[cfg(unix)]
    {
        let shutdown_clone = shutdown.clone();
        tokio::spawn(async move {
            use tokio::signal::unix::{signal, SignalKind};
            let mut sigterm =
                signal(SignalKind::terminate()).expect("Failed to install SIGTERM handler");
            sigterm.recv().await;
            tracing::info!("SIGTERM received, initiating graceful shutdown...");
            shutdown_clone.store(true, Ordering::SeqCst);
            SHUTDOWN.store(true, Ordering::SeqCst);
        });
    }

    // TUI setup
    let mut terminal = tui::init()?;

    let mut app = App::new(config, shutdown.clone());
    let res = app.run(&mut terminal).await;

    tui::restore()?;

    if let Err(e) = res {
        eprintln!("Error running Vigil: {:?}", e);
    }

    Ok(())
}

/// Sets up non-blocking file logging based on the current timestamp
fn setup_logging(_config: &Config) -> Result<WorkerGuard> {
    let now = chrono::Local::now();
    let log_filename = format!("vigil_{}.log", now.format("%Y%m%d_%H%M%S"));

    let log_dir = std::path::Path::new("/tmp/vigil");
    std::fs::create_dir_all(log_dir)
        .map_err(|e| anyhow::anyhow!("Failed to create log directory: {}", e))?;

    // We only log to a file, omitting colored ANSI codes to keep the log clean
    let file_appender = tracing_appender::rolling::never(log_dir, log_filename);
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let format_layer = fmt::layer()
        .with_writer(non_blocking)
        .with_ansi(false) // No ANSI in the log file
        .with_thread_ids(true)
        .with_target(true);

    let filter_layer =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("debug"));

    tracing_subscriber::registry()
        .with(filter_layer)
        .with(format_layer)
        .init();

    Ok(guard)
}
