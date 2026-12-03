use std::{net::SocketAddr, sync::Arc};

use quira_api::{
    auth::{AuthConfig, AuthService, SystemClock, UnconfiguredResetTokenSender},
    config::Config,
    content::ContentRepository,
    db, http,
    learning::LearningService,
    repository::{
        CurriculumRepository, PostgresAuthRepository, PostgresContentRepository,
        PostgresCurriculumRepository, PostgresLearningRepository,
    },
    state::AppState,
    telemetry,
};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env()?;
    telemetry::init(config.environment)?;

    tracing::info!(
        environment = ?config.environment,
        bind_addr = %config.bind_addr,
        "starting quira-api"
    );

    let db = match &config.database_url {
        Some(database_url) => Some(
            db::connect(database_url, config.database_max_connections)
                .await
                .map_err(|error| {
                    tracing::error!(error = %error, "database connection failed");
                    error
                })?,
        ),
        None => {
            tracing::warn!(
                "DATABASE_URL is not set; the API will serve liveness but readiness will fail"
            );
            None
        }
    };

    let mut state = AppState::new(db.clone());
    if let Some(pool) = &db {
        let curriculum: Arc<dyn CurriculumRepository> =
            Arc::new(PostgresCurriculumRepository::new(pool.clone()));
        state = state.with_curriculum(curriculum);

        let content: Arc<dyn ContentRepository> =
            Arc::new(PostgresContentRepository::new(pool.clone()));
        state = state.with_content(content.clone());

        let learning = LearningService::new(
            Arc::new(PostgresLearningRepository::new(pool.clone())),
            content,
            Arc::new(SystemClock),
        );
        state = state.with_learning(learning);

        let auth = AuthService::new(
            Arc::new(PostgresAuthRepository::new(pool.clone())),
            AuthConfig::default(),
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(SystemClock),
        )
        .map_err(|error| -> Box<dyn std::error::Error> { Box::new(error) })?;
        state = state.with_auth(auth);
    }

    let router = http::router::build(state);
    let listener = TcpListener::bind(config.bind_addr).await?;

    tracing::info!("quira-api is accepting connections");
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    Ok(())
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
        () = ctrl_c => {},
        () = terminate => {},
    }

    tracing::info!("shutdown signal received");
}
