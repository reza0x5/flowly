use std::{error::Error, io::Write, time::Duration};

use flowly::{
    MIGRATOR,
    config::{AppEnv, Config},
    routes,
    services::auth,
    state::AppState,
};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("Flowly failed to start: {error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn Error>> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Config::from_env()?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await?;

    MIGRATOR.run(&db).await?;
    tracing::info!("database migrations applied");

    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {}
        ["reset-password", email] => return reset_password(&db, email).await,
        _ => return Err("usage: flowly [reset-password <email>]".into()),
    }

    if config.app_env == AppEnv::Production && !config.session_cookie_secure {
        tracing::warn!(
            "running without HTTPS: passwords and financial data can be read on the network"
        );
    }

    let listener = TcpListener::bind((config.host.as_str(), config.port)).await?;
    tracing::info!("Flowly API listening on http://{}", listener.local_addr()?);

    axum::serve(listener, routes::router(AppState::new(db, config)))
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn reset_password(db: &sqlx::PgPool, email: &str) -> Result<(), Box<dyn Error>> {
    print!("New password for {email}: ");
    std::io::stdout().flush()?;
    let mut password = String::new();
    std::io::stdin().read_line(&mut password)?;
    let password = password.trim_end_matches(['\r', '\n']).to_string();
    auth::reset_password(db, email, password).await?;
    println!("Password changed. All devices were signed out.");
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
