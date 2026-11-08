use axum::Json;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ServiceMetadata {
    pub service: &'static str,
    pub version: &'static str,
    pub api_version: &'static str,
}

pub async fn get() -> Json<ServiceMetadata> {
    Json(ServiceMetadata {
        service: "quira-api",
        version: env!("CARGO_PKG_VERSION"),
        api_version: "v1",
    })
}
