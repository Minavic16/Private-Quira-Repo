//! Learner-facing Learning Engine HTTP surface.
//!
//! Every route requires an authenticated session and derives the learner id
//! from that session. A client never supplies or changes learner identity.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

use crate::{
    content::DeliveryScope,
    domain::ids::EntityId,
    error::ApiError,
    http::auth::Authenticated,
    learning::{LearningService, StartLessonRequest},
    state::AppState,
};

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};

    axum::Router::new()
        .route("/api/v1/learning/sessions", post(start_session))
        .route("/api/v1/learning/sessions/{session_id}", get(get_session))
        .route(
            "/api/v1/learning/sessions/{session_id}/baseline",
            post(submit_baseline),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/next",
            get(next_step),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/responses",
            post(submit_response),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/steps/{step_id}/complete",
            post(complete_step),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/pause",
            post(pause_session),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/resume",
            post(resume_session),
        )
        .route(
            "/api/v1/learning/sessions/{session_id}/complete",
            post(complete_session),
        )
        .route("/api/v1/learning/progress", get(progress))
}

fn service(state: &AppState) -> Result<&LearningService, ApiError> {
    state.learning()
}

fn parse_session_id(value: String) -> Result<EntityId, ApiError> {
    EntityId::parse(value).map_err(|_| ApiError::invalid_request("session_id", "expected a UUID"))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BaselineRequest {
    #[serde(default)]
    question_version_ids: Vec<String>,
    #[serde(default)]
    skipped: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ResponseRequest {
    step_id: String,
    #[serde(default)]
    response_text: Option<String>,
    #[serde(default)]
    selected_options: Vec<String>,
    #[serde(default)]
    self_reported_confidence: Option<u8>,
    idempotency_key: String,
}

#[derive(Debug, Serialize)]
struct ProgressResponse {
    objectives: Vec<crate::learning::ObjectiveProgress>,
    note: String,
}

async fn start_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Json(request): Json<StartLessonRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let view = service(&state)?
        .start(&identity.learner_id, request)
        .await?;
    Ok((StatusCode::CREATED, Json(view)))
}

async fn get_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<Json<crate::learning::LessonSessionView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .get(&identity.learner_id, &session_id)
            .await?,
    ))
}

async fn submit_baseline(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
    Json(request): Json<BaselineRequest>,
) -> Result<Json<crate::learning::BaselineView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .baseline(
                &identity.learner_id,
                &session_id,
                request.question_version_ids,
                request.skipped,
            )
            .await?,
    ))
}

async fn next_step(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<Json<crate::learning::NextStepView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .next(&identity.learner_id, &session_id)
            .await?,
    ))
}

async fn submit_response(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
    Json(request): Json<ResponseRequest>,
) -> Result<Json<crate::learning::SubmissionView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .submit_response(
                &identity.learner_id,
                &session_id,
                &request.step_id,
                request.response_text,
                request.selected_options,
                request.self_reported_confidence,
                &request.idempotency_key,
            )
            .await?,
    ))
}

async fn complete_step(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path((session_id, step_id)): Path<(String, String)>,
) -> Result<Json<crate::learning::NextStepView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .complete_step(&identity.learner_id, &session_id, &step_id)
            .await?,
    ))
}

async fn pause_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<Json<crate::learning::LessonSessionView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .pause(&identity.learner_id, &session_id)
            .await?,
    ))
}

async fn resume_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<Json<crate::learning::LessonSessionView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .resume(&identity.learner_id, &session_id)
            .await?,
    ))
}

async fn complete_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<Json<crate::learning::LessonSessionView>, ApiError> {
    let session_id = parse_session_id(session_id)?;
    Ok(Json(
        service(&state)?
            .complete(&identity.learner_id, &session_id)
            .await?,
    ))
}

async fn progress(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
) -> Result<Json<ProgressResponse>, ApiError> {
    let progress = service(&state)?.progress(&identity.learner_id).await?;
    Ok(Json(ProgressResponse {
        objectives: progress.objectives,
        note: progress.note,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryQuery {
    channel: String,
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    topic_id: Option<String>,
    #[serde(default)]
    objective_id: Option<String>,
    locale: String,
    schema_version: String,
    #[serde(default)]
    platform: Option<String>,
}

pub fn delivery_routes() -> axum::Router<AppState> {
    axum::Router::new().route("/api/v1/content/delivery", axum::routing::get(deliver))
}

async fn deliver(
    State(state): State<AppState>,
    Authenticated(_identity): Authenticated,
    Query(query): Query<DeliveryQuery>,
) -> Result<Json<crate::content::DeliveryManifest>, ApiError> {
    let scope = DeliveryScope {
        channel: query.channel,
        subject_id: parse_optional_id(query.subject_id, "subject_id")?,
        topic_id: parse_optional_id(query.topic_id, "topic_id")?,
        objective_id: parse_optional_id(query.objective_id, "objective_id")?,
        locale: query.locale,
        schema_version: query.schema_version,
        platform: query.platform,
    };
    let manifest = state
        .content()?
        .resolve_delivery(&scope)
        .await
        .map_err(ApiError::from)?;
    manifest.map(Json).ok_or(ApiError::ResourceNotFound {
        resource: "content_delivery",
    })
}

fn parse_optional_id(
    value: Option<String>,
    field: &'static str,
) -> Result<Option<EntityId>, ApiError> {
    value
        .map(|value| {
            EntityId::parse(value).map_err(|_| ApiError::invalid_request(field, "expected a UUID"))
        })
        .transpose()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::{
        auth::{
            AuthConfig, AuthService, FixedClock, MemoryAuthRepository, UnconfiguredResetTokenSender,
        },
        content::memory::MemoryContentRepository,
        domain::content::ContentPackage,
        http::router,
        learning::{LearningService, memory::MemoryLearningRepository},
    };

    fn app() -> axum::Router {
        let auth = AuthService::new(
            Arc::new(MemoryAuthRepository::new()),
            AuthConfig::for_tests(),
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(FixedClock::new(1_800_000_000)),
        )
        .expect("auth");
        let content = Arc::new(MemoryContentRepository::new());
        let mut package: ContentPackage = serde_json::from_str(include_str!(
            "../../tests/fixtures/content/valid_lesson.quira.json"
        ))
        .expect("synthetic package");
        package.seal().expect("seal");
        content.seed_published(package).expect("seed published");
        let learning = LearningService::new(
            Arc::new(MemoryLearningRepository::new()),
            content.clone(),
            Arc::new(FixedClock::new(1_800_000_000)),
        );
        router::build(
            AppState::new(None)
                .with_auth(auth)
                .with_content(content)
                .with_learning(learning),
        )
    }

    async fn call(
        app: axum::Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let body = match body {
            Some(value) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = app
            .oneshot(builder.body(body).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    async fn guest(app: &axum::Router) -> String {
        let (status, body) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        body["token"].as_str().expect("token").to_owned()
    }

    #[tokio::test]
    async fn learning_routes_require_auth_and_never_expose_answer_keys() {
        let app = app();
        let (status, body) = call(
            app.clone(),
            "POST",
            "/api/v1/learning/sessions",
            None,
            Some(json!({
                "package_id": "01920000-0000-7000-8000-000000000001",
                "package_version": "1.0.0",
                "lesson_id": "lesson-fractions-halves"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "unauthenticated");

        let token = guest(&app).await;
        let (status, session) = call(
            app.clone(),
            "POST",
            "/api/v1/learning/sessions",
            Some(&token),
            Some(json!({
                "package_id": "01920000-0000-7000-8000-000000000001",
                "package_version": "1.0.0",
                "lesson_id": "lesson-fractions-halves"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let session_id = session["session_id"].as_str().expect("session").to_owned();

        let (status, baseline) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/learning/sessions/{session_id}/baseline"),
            Some(&token),
            Some(json!({"skipped": true})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(baseline["result"], "skipped");

        let (status, next) = call(
            app.clone(),
            "GET",
            &format!("/api/v1/learning/sessions/{session_id}/next"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(next["step"]["step_id"], "orient-1");

        let (status, _) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/learning/sessions/{session_id}/steps/orient-1/complete"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/learning/sessions/{session_id}/steps/visual-1/complete"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/learning/sessions/{session_id}/steps/explain-1/complete"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, next) = call(
            app.clone(),
            "GET",
            &format!("/api/v1/learning/sessions/{session_id}/next"),
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(next["step"]["step_id"], "check-1");
        let serialized = next.to_string();
        assert!(!serialized.contains("answer_key"));
        assert!(!serialized.contains("acceptable_answers"));

        let (status, result) = call(
            app.clone(),
            "POST",
            &format!("/api/v1/learning/sessions/{session_id}/responses"),
            Some(&token),
            Some(json!({
                "step_id": "check-1",
                "response_text": "1/2",
                "idempotency_key": "http-learning-check-1"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(result["feedback"]["answer_class"], "correct");
        assert_eq!(result["next_step_id"], "practice-1");

        let (status, progress) = call(
            app.clone(),
            "GET",
            "/api/v1/learning/progress",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(progress["objectives"].as_array().unwrap().len(), 1);

        let other = guest(&app).await;
        let (status, _) = call(
            app.clone(),
            "GET",
            &format!("/api/v1/learning/sessions/{session_id}"),
            Some(&other),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        let (status, body) = call(
            app,
            "GET",
            "/api/v1/content/delivery?channel=stable&locale=en-NG&schema_version=1.0.0",
            None,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "unauthenticated");
    }
}
