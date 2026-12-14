use anyhow::Result;
use shiftgrid::api::{router, AppState};
use shiftgrid::{seed, store};
use std::env;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "shiftgrid=info,tower_http=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db = env::var("DATABASE_PATH").unwrap_or_else(|_| "data/roster.db".into());
    let pool = store::init_db(&db).await?;
    if seed::seed_if_empty(&pool).await? {
        tracing::info!("seeded the demo workspace");
    }
    let web = env::var("WEB_DIR").unwrap_or_else(|_| "web/dist".into());
    let demo_reset = env::var("DEMO_RESET")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if demo_reset {
        tracing::info!("demo mode: every page load resets the workspace");
    }
    let app = router(AppState {
        pool,
        web_dir: web,
        demo_reset,
    });
    let port: u16 = env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8787);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("shiftgrid listening on http://localhost:{}", port);
    axum::serve(listener, app).await?;
    Ok(())
}
