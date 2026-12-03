use axum::{Router, routing::get};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    trace::TraceLayer,
};

use crate::{error::ApiError, state::AppState};

/// Builds the complete API router. Kept separate from the process entry point so
/// tests and future server adapters share exactly the same middleware.
pub fn build(state: AppState) -> Router {
    Router::new()
        .merge(crate::http::auth::routes())
        .merge(crate::http::learning::routes())
        .merge(crate::http::learning::delivery_routes())
        .merge(crate::http::staff::routes())
        .route("/health/live", get(crate::http::health::live))
        .route("/health/ready", get(crate::http::health::ready))
        .route("/api/v1/meta", get(crate::http::meta::get))
        .route(
            "/api/v1/curriculum/subjects",
            get(crate::http::curriculum::list_subjects),
        )
        .route(
            "/api/v1/curriculum/subjects/{subject_id}",
            get(crate::http::curriculum::get_subject),
        )
        .route(
            "/api/v1/curriculum/topics/{topic_id}",
            get(crate::http::curriculum::get_topic),
        )
        .route(
            "/api/v1/curriculum/objectives/{objective_id}",
            get(crate::http::curriculum::get_objective),
        )
        .route(
            "/api/v1/curriculum/competencies",
            get(crate::http::curriculum::list_competencies),
        )
        .fallback(not_found)
        .with_state(state)
        // Tower HTTP layers for request ID and tracing.
        .layer(TraceLayer::new_for_http())
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

async fn not_found() -> ApiError {
    ApiError::NotFound
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    async fn request(uri: &str) -> (StatusCode, Option<String>, serde_json::Value) {
        let app = build(AppState::new(None));
        let response = app
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        let status = response.status();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let body = serde_json::from_slice(&bytes).expect("response should be JSON");

        (status, content_type, body)
    }

    #[tokio::test]
    async fn liveness_does_not_require_a_database() {
        let (status, _, body) = request("/health/live").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
        assert_eq!(body["service"], "quira-api");
    }

    #[tokio::test]
    async fn readiness_fails_closed_without_a_database() {
        let (status, content_type, body) = request("/health/ready").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(content_type.as_deref(), Some("application/problem+json"));
        assert_eq!(body["code"], "service_unavailable");
    }

    #[tokio::test]
    async fn meta_reports_the_api_version() {
        let (status, _, body) = request("/api/v1/meta").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["service"], "quira-api");
        assert_eq!(body["api_version"], "v1");
    }

    #[tokio::test]
    async fn unknown_routes_use_problem_details() {
        let (status, content_type, body) = request("/missing").await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(content_type.as_deref(), Some("application/problem+json"));
        assert_eq!(body["code"], "not_found");
        assert_eq!(body["status"], 404);
    }

    #[tokio::test]
    async fn request_ids_are_generated_and_returned() {
        let app = build(AppState::new(None));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health/live")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        let request_id = response
            .headers()
            .get("x-request-id")
            .expect("a request id should be returned");
        assert!(!request_id.is_empty());
    }

    #[tokio::test]
    async fn supplied_request_ids_are_preserved() {
        let app = build(AppState::new(None));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/health/live")
                    .header("x-request-id", "test-request-id")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        assert_eq!(
            response
                .headers()
                .get("x-request-id")
                .and_then(|value| value.to_str().ok()),
            Some("test-request-id")
        );
    }

    #[tokio::test]
    async fn curriculum_endpoints_are_public() {
        // Read-only curriculum endpoints are publicly accessible once a
        // repository is installed. Public here means no authentication is
        // required; the endpoint still fails closed with 503 when the backing
        // store is unavailable (covered by curriculum_routes_fail_closed).
        let fixture = crate::http::curriculum::tests::fixture();
        let app =
            build(AppState::new(None).with_curriculum(std::sync::Arc::new(fixture.repository)));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/curriculum/subjects")
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        assert_eq!(response.status(), StatusCode::OK);
    }
}
