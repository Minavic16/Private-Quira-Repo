use std::time::Duration;

use axum::{Json, extract::State};
use serde::Serialize;

use crate::{db, error::ApiError, state::AppState};

#[derive(Debug, Serialize)]
pub struct Liveness {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Readiness {
    pub status: &'static str,
    pub database: &'static str,
}

pub async fn live() -> Json<Liveness> {
    Json(Liveness {
        status: "ok",
        service: "quira-api",
        version: env!("CARGO_PKG_VERSION"),
    })
}

pub async fn ready(State(state): State<AppState>) -> Result<Json<Readiness>, ApiError> {
    let Some(pool) = state.db() else {
        return Err(ApiError::Unavailable);
    };

    match tokio::time::timeout(Duration::from_secs(2), db::ping(pool)).await {
        Ok(Ok(())) => Ok(Json(Readiness {
            status: "ready",
            database: "ok",
        })),
        Ok(Err(error)) => {
            tracing::warn!(error = %error, "database readiness check failed");
            Err(ApiError::Unavailable)
        }
        Err(_) => {
            tracing::warn!("database readiness check timed out");
            Err(ApiError::Unavailable)
        }
    }
}
