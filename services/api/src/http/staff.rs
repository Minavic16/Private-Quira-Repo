//! Authenticated staff content workflow.
//!
//! Staff routes are deliberately separate from learner routes. Every action
//! derives the actor from the authenticated account, requires a staff role, and
//! goes through the same Content Engine validation and lifecycle rules as the
//! CLI. A role check in the HTTP layer is not a substitute for those rules.

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{AuthError, AuthRole, SessionIdentity},
    content::{
        ContentService, DeliveryScope, PackageFilter, PackageRecord, ReleaseRecord, ReleaseRequest,
    },
    domain::content::{ActorRole, ContentActor, ContentPackage, PackageKind, PackageStatus},
    error::ApiError,
    http::auth::Authenticated,
    state::AppState,
};

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{get, post};

    axum::Router::new()
        .route(
            "/api/v1/staff/content/packages",
            get(list_packages).post(ingest_package),
        )
        .route(
            "/api/v1/staff/content/packages/{package_id}/versions/{version}",
            get(get_package),
        )
        .route(
            "/api/v1/staff/content/packages/{package_id}/versions/{version}/approve",
            post(approve),
        )
        .route(
            "/api/v1/staff/content/packages/{package_id}/versions/{version}/release",
            post(release),
        )
        .route(
            "/api/v1/staff/content/packages/{package_id}/versions/{version}/deprecate",
            post(deprecate),
        )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IngestRequest {
    package: ContentPackage,
    #[serde(default)]
    source_revision: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApproveRequest {
    expected_hash: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseBody {
    scope: DeliveryScope,
    #[serde(default)]
    git_revision: Option<String>,
    reason: String,
    #[serde(default)]
    release_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeprecateRequest {
    reason: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery {
    #[serde(default)]
    subject_id: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    package_kind: Option<String>,
    #[serde(default)]
    locale: Option<String>,
}

#[derive(Debug, Serialize)]
struct PackagesResponse {
    packages: Vec<PackageRecord>,
}

#[derive(Debug, Serialize)]
struct ReleasedResponse {
    release: ReleaseRecord,
}

fn content_service(
    state: &AppState,
) -> Result<ContentService<std::sync::Arc<dyn crate::content::ContentRepository>>, ApiError> {
    Ok(ContentService::new(state.content()?.clone()))
}

fn actor(
    identity: &SessionIdentity,
    allowed: &[AuthRole],
    role: ActorRole,
) -> Result<ContentActor, ApiError> {
    if !allowed.iter().any(|role| identity.has_role(*role)) {
        return Err(AuthError::Forbidden.into());
    }
    let actor_id = identity
        .account_id
        .as_ref()
        .map(|id| id.as_str().to_owned())
        .unwrap_or_else(|| identity.learner_id.as_str().to_owned());
    ContentActor::human(actor_id, role).map_err(|error| ApiError::Validation {
        field: "actor",
        reason: error.to_string(),
    })
}

fn author(identity: &SessionIdentity) -> Result<ContentActor, ApiError> {
    actor(
        identity,
        &[AuthRole::ContentAuthor, AuthRole::Administrator],
        ActorRole::Author,
    )
}

fn reviewer(identity: &SessionIdentity) -> Result<ContentActor, ApiError> {
    actor(
        identity,
        &[AuthRole::Reviewer, AuthRole::Administrator],
        ActorRole::Reviewer,
    )
}

fn publisher(identity: &SessionIdentity) -> Result<ContentActor, ApiError> {
    // A distinct publisher account role is not yet provisioned; administrators
    // are the only currently approved publishing role.
    actor(
        identity,
        &[AuthRole::Administrator],
        ActorRole::Administrator,
    )
}

async fn ingest_package(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Json(request): Json<IngestRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let actor = author(&identity)?;
    let service = content_service(&state)?;
    let occurred_at = crate::content::now_rfc3339();
    let (record, report) = service
        .ingest_and_validate(
            request.package,
            &actor,
            request.source_revision.as_deref(),
            &occurred_at,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "record": record,
            "validation": report,
        })),
    ))
}

async fn list_packages(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Query(query): Query<ListQuery>,
) -> Result<Json<PackagesResponse>, ApiError> {
    if !identity.is_staff() {
        return Err(AuthError::Forbidden.into());
    }
    let filter = PackageFilter {
        subject_id: query
            .subject_id
            .map(|value| {
                crate::domain::ids::EntityId::parse(value)
                    .map_err(|_| ApiError::invalid_request("subject_id", "expected a UUID"))
            })
            .transpose()?,
        status: query
            .status
            .map(|value| {
                PackageStatus::parse(&value)
                    .ok_or_else(|| ApiError::invalid_request("status", "unknown package status"))
            })
            .transpose()?,
        package_kind: query
            .package_kind
            .map(|value| {
                parse_package_kind(&value).ok_or_else(|| {
                    ApiError::invalid_request("package_kind", "unknown package kind")
                })
            })
            .transpose()?,
        locale: query.locale,
    };
    let packages = state.content()?.list_packages(&filter).await?;
    Ok(Json(PackagesResponse { packages }))
}

async fn get_package(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path((package_id, version)): Path<(String, String)>,
) -> Result<Json<PackageRecord>, ApiError> {
    if !identity.is_staff() {
        return Err(AuthError::Forbidden.into());
    }
    state
        .content()?
        .get_package(&package_id, &version)
        .await?
        .map(Json)
        .ok_or(ApiError::ResourceNotFound {
            resource: "content_package",
        })
}

async fn approve(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path((package_id, version)): Path<(String, String)>,
    Json(request): Json<ApproveRequest>,
) -> Result<Json<PackageRecord>, ApiError> {
    let actor = reviewer(&identity)?;
    let service = content_service(&state)?;
    let record = service
        .approve(
            &package_id,
            &version,
            &request.expected_hash,
            &actor,
            &crate::content::now_rfc3339(),
        )
        .await?;
    Ok(Json(record))
}

async fn release(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path((package_id, version)): Path<(String, String)>,
    Json(body): Json<ReleaseBody>,
) -> Result<(StatusCode, Json<ReleasedResponse>), ApiError> {
    let actor = publisher(&identity)?;
    body.scope.validate()?;
    let service = content_service(&state)?;
    let record = service
        .repository()
        .get_package(&package_id, &version)
        .await?
        .ok_or(ApiError::ResourceNotFound {
            resource: "content_package",
        })?;
    let release_id = match body.release_id {
        Some(value) => crate::domain::ids::EntityId::parse(value)
            .map_err(|_| ApiError::invalid_request("release_id", "expected a UUID"))?
            .into_string(),
        None => crate::domain::ids::EntityId::generate().into_string(),
    };
    let occurred_at = crate::content::now_rfc3339();
    let manifest = service
        .build_manifest(&release_id, &body.scope, &record.package, &occurred_at)
        .await?;
    let release = service
        .release(
            &ReleaseRequest {
                package_id,
                package_version: version,
                scope: body.scope,
                git_revision: body.git_revision,
                reason: body.reason,
                actor,
                occurred_at: occurred_at.clone(),
            },
            &manifest,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(ReleasedResponse { release })))
}

async fn deprecate(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path((package_id, version)): Path<(String, String)>,
    Json(request): Json<DeprecateRequest>,
) -> Result<Json<PackageRecord>, ApiError> {
    let actor = publisher(&identity)?;
    let service = content_service(&state)?;
    let record = service
        .deprecate(
            &package_id,
            &version,
            &actor,
            &request.reason,
            &crate::content::now_rfc3339(),
        )
        .await?;
    Ok(Json(record))
}

fn parse_package_kind(value: &str) -> Option<PackageKind> {
    Some(match value {
        "topic_metadata" => PackageKind::TopicMetadata,
        "objective_set" => PackageKind::ObjectiveSet,
        "lesson" => PackageKind::Lesson,
        "assessment" => PackageKind::Assessment,
        "remediation" => PackageKind::Remediation,
        "asset_manifest" => PackageKind::AssetManifest,
        _ => return None,
    })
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
        http::router,
    };

    fn app() -> (
        axum::Router,
        Arc<MemoryAuthRepository>,
        Arc<MemoryContentRepository>,
    ) {
        let memory_auth = Arc::new(MemoryAuthRepository::new());
        let auth = AuthService::new(
            memory_auth.clone(),
            AuthConfig::for_tests(),
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(FixedClock::new(1_800_000_000)),
        )
        .expect("auth");
        let content = Arc::new(MemoryContentRepository::new());
        content.seed_source("01920000-0000-7000-8000-000000000013");
        content.seed_subject("01920000-0000-7000-8000-000000000010");
        content.seed_topic(
            "01920000-0000-7000-8000-000000000011",
            "01920000-0000-7000-8000-000000000010",
        );
        content.seed_objective(
            "01920000-0000-7000-8000-000000000012",
            "01920000-0000-7000-8000-000000000011",
            "01920000-0000-7000-8000-000000000010",
        );
        content.seed_question_version(
            "01920000-0000-7000-8000-000000000014",
            "01920000-0000-7000-8000-000000000012",
            "d".repeat(64),
        );
        content.seed_asset("fractions-halves-diagram", "c".repeat(64));
        (
            router::build(
                AppState::new(None)
                    .with_auth(auth)
                    .with_content(content.clone()),
            ),
            memory_auth,
            content,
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

    #[tokio::test]
    async fn staff_workflow_requires_roles_and_preserves_validation() {
        let (app, auth, _content) = app();
        let (status, _) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({
                "email": "staff@example.com",
                "password": "correct horse battery"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        let (status, signed_in) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/sign-in",
            None,
            Some(json!({
                "email": "staff@example.com",
                "password": "correct horse battery"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let token = signed_in["token"].as_str().expect("token").to_owned();
        let learner_id = signed_in["learner_id"]
            .as_str()
            .expect("learner")
            .to_owned();

        let package: Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/content/valid_lesson.quira.json"
        ))
        .expect("fixture");
        let (status, body) = call(
            app.clone(),
            "POST",
            "/api/v1/staff/content/packages",
            Some(&token),
            Some(json!({"package": package})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["code"], "forbidden");

        let learner = crate::domain::ids::EntityId::parse(learner_id).expect("learner id");
        auth.add_role(&learner, AuthRole::ContentAuthor);
        let (status, ingested) = call(
            app.clone(),
            "POST",
            "/api/v1/staff/content/packages",
            Some(&token),
            Some(json!({"package": package})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{ingested}");
        assert_eq!(ingested["validation"]["valid"], true);
        let hash = ingested["record"]["package"]["content_hash"]
            .as_str()
            .expect("hash")
            .to_owned();

        let approve_uri = "/api/v1/staff/content/packages/01920000-0000-7000-8000-000000000001/versions/1.0.0/approve";
        let (status, _) = call(
            app.clone(),
            "POST",
            approve_uri,
            Some(&token),
            Some(json!({"expected_hash": hash})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        auth.add_role(&learner, AuthRole::Reviewer);
        let (status, approved) = call(
            app.clone(),
            "POST",
            approve_uri,
            Some(&token),
            Some(json!({"expected_hash": hash})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{approved}");
        assert_eq!(approved["status"], "approved");

        let release_uri = "/api/v1/staff/content/packages/01920000-0000-7000-8000-000000000001/versions/1.0.0/release";
        let (status, _) = call(
            app.clone(),
            "POST",
            release_uri,
            Some(&token),
            Some(json!({
                "scope": {
                    "channel": "stable",
                    "subject_id": "01920000-0000-7000-8000-000000000010",
                    "locale": "en-NG",
                    "schema_version": "quira.delivery.v1"
                },
                "reason": "synthetic staff release"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);

        auth.add_role(&learner, AuthRole::Administrator);
        let (status, released) = call(
            app.clone(),
            "POST",
            release_uri,
            Some(&token),
            Some(json!({
                "scope": {
                    "channel": "stable",
                    "subject_id": "01920000-0000-7000-8000-000000000010",
                    "locale": "en-NG",
                    "schema_version": "quira.delivery.v1"
                },
                "reason": "synthetic staff release"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{released}");
        assert!(released["release"]["release_id"].as_str().is_some());

        let (status, listed) = call(
            app.clone(),
            "GET",
            "/api/v1/staff/content/packages?status=published",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed["packages"].as_array().unwrap().len(), 1);
    }
}
