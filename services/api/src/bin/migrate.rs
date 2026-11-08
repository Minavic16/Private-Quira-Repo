use quira_api::{config::Config, db, telemetry};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    telemetry::init(config.environment)?;

    let Some(database_url) = &config.database_url else {
        return Err("DATABASE_URL is required to run migrations".into());
    };

    let pool = db::connect(database_url, config.database_max_connections).await?;
    let applied = db::run_migrations(&pool, &config.migrations_dir).await?;

    tracing::info!(applied, "database migrations complete");
    Ok(())
}
