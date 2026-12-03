//! Authentication and session HTTP surface.
//!
//! Handlers never accept a client-supplied learner id. The authenticated
//! session is the only source of learner identity.

use std::{convert::Infallible, net::SocketAddr};

use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, Path, State},
    http::{StatusCode, header, request::Parts},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{AuthError, AuthRole, SessionGrant, SessionIdentity, SessionSummary},
    domain::ids::EntityId,
    error::ApiError,
    state::AppState,
};

/// Coarse client address for rate limiting. Missing connection information is
/// treated as an unknown bucket rather than trusting a client-supplied header.
pub struct ClientIp(pub Option<String>);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map(|ConnectInfo(address)| address.ip().to_string()),
        ))
    }
}

/// Extracts a bearer session from the `Authorization` header.
pub struct Authenticated(pub SessionIdentity);

impl FromRequestParts<AppState> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let value = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or(ApiError::Unauthenticated)?;
        let token = value
            .strip_prefix("Bearer ")
            .or_else(|| value.strip_prefix("bearer "))
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .ok_or(ApiError::Unauthenticated)?;

        let identity = state.auth()?.authenticate(token).await?;
        Ok(Self(identity))
    }
}

pub fn routes() -> axum::Router<AppState> {
    use axum::routing::{delete, get, post};

    axum::Router::new()
        .route("/api/v1/auth/guest", post(create_guest))
        .route("/api/v1/auth/register", post(register))
        .route("/api/v1/auth/sign-in", post(sign_in))
        .route("/api/v1/auth/sign-out", post(sign_out))
        .route("/api/v1/auth/session", get(current_session))
        .route("/api/v1/auth/sessions", get(list_sessions))
        .route("/api/v1/auth/sessions/{session_id}", delete(revoke_session))
        .route("/api/v1/auth/guest/convert", post(convert_guest))
        .route("/api/v1/auth/password/forgot", post(forgot_password))
        .route("/api/v1/auth/password/reset", post(reset_password))
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct GuestRequest {
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CredentialsRequest {
    email: String,
    password: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConvertRequest {
    email: String,
    password: String,
    idempotency_key: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForgotRequest {
    email: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ResetRequest {
    token: String,
    password: String,
}

#[derive(Debug, Serialize)]
struct AcceptedResponse {
    status: &'static str,
}

#[derive(Debug, Serialize)]
struct SessionResponse {
    learner_id: String,
    session_id: String,
    email: Option<String>,
    guest: bool,
    roles: Vec<&'static str>,
    expires_at: String,
}

impl From<SessionIdentity> for SessionResponse {
    fn from(identity: SessionIdentity) -> Self {
        Self {
            learner_id: identity.learner_id.into_string(),
            session_id: identity.session_id.into_string(),
            email: identity.email,
            guest: identity.guest,
            roles: identity.roles.into_iter().map(AuthRole::as_str).collect(),
            expires_at: identity.expires_at,
        }
    }
}

#[derive(Debug, Serialize)]
struct SessionsResponse {
    sessions: Vec<SessionSummary>,
}

#[derive(Debug, Serialize)]
struct SignedOutResponse {
    status: &'static str,
}

async fn create_guest(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(request): Json<GuestRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let display_name = request.display_name;
    let grant: SessionGrant = state
        .auth()?
        .create_guest(display_name, client_ip.as_deref())
        .await?;
    Ok((StatusCode::CREATED, Json(grant)))
}

async fn register(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(request): Json<CredentialsRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .auth()?
        .register(&request.email, &request.password, client_ip.as_deref())
        .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(AcceptedResponse { status: "accepted" }),
    ))
}

async fn sign_in(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(request): Json<CredentialsRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let grant = state
        .auth()?
        .sign_in(&request.email, &request.password, client_ip.as_deref())
        .await?;
    Ok((StatusCode::OK, Json(grant)))
}

async fn sign_out(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
) -> Result<impl IntoResponse, ApiError> {
    state.auth()?.sign_out(&identity).await?;
    Ok((
        StatusCode::OK,
        Json(SignedOutResponse {
            status: "signed_out",
        }),
    ))
}

async fn current_session(Authenticated(identity): Authenticated) -> Json<SessionResponse> {
    Json(identity.into())
}

async fn list_sessions(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
) -> Result<Json<SessionsResponse>, ApiError> {
    let sessions = state.auth()?.sessions(&identity).await?;
    Ok(Json(SessionsResponse { sessions }))
}

async fn revoke_session(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Path(session_id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let session_id = EntityId::parse(session_id.clone())
        .map_err(|_| ApiError::invalid_request("session_id", "expected a UUID"))?;
    state.auth()?.revoke_session(&identity, &session_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn convert_guest(
    State(state): State<AppState>,
    Authenticated(identity): Authenticated,
    Json(request): Json<ConvertRequest>,
) -> Result<impl IntoResponse, ApiError> {
    let converted = state
        .auth()?
        .convert_guest(
            &identity,
            &request.email,
            &request.password,
            &request.idempotency_key,
        )
        .await?;
    Ok((StatusCode::OK, Json(converted)))
}

async fn forgot_password(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(request): Json<ForgotRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .auth()?
        .forgot_password(&request.email, client_ip.as_deref())
        .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(AcceptedResponse { status: "accepted" }),
    ))
}

async fn reset_password(
    State(state): State<AppState>,
    ClientIp(client_ip): ClientIp,
    Json(request): Json<ResetRequest>,
) -> Result<impl IntoResponse, ApiError> {
    state
        .auth()?
        .reset_password(&request.token, &request.password, client_ip.as_deref())
        .await?;
    Ok((
        StatusCode::OK,
        Json(AcceptedResponse {
            status: "password_reset",
        }),
    ))
}

/// Maps a missing auth service to 503 rather than pretending the API is ready.
impl AppState {
    pub fn require_auth(&self) -> Result<&crate::auth::AuthService, ApiError> {
        self.auth()
    }
}

#[allow(dead_code)]
fn _assert_error_conversion(error: AuthError) -> ApiError {
    error.into()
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
        http::router,
    };

    fn app(repository: Arc<MemoryAuthRepository>, config: AuthConfig) -> axum::Router {
        let auth = AuthService::new(
            repository,
            config,
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(FixedClock::new(1_790_000_000)),
        )
        .expect("auth service");
        router::build(AppState::new(None).with_auth(auth))
    }

    async fn call(
        app: axum::Router,
        method: &str,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> (StatusCode, header::HeaderMap, Value) {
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
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, headers, value)
    }

    #[tokio::test]
    async fn guest_session_is_created_and_revoked() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let app = app(repository.clone(), AuthConfig::for_tests());
        let (status, _, body) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({"display_name": "Ada"})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(body["guest"], true);
        let token = body["token"].as_str().expect("token").to_owned();
        let learner_id = body["learner_id"].as_str().expect("learner").to_owned();
        let session_id = body["session_id"].as_str().expect("session").to_owned();
        assert_eq!(
            repository.stored_token_hash(&session_id).as_deref(),
            Some(crate::auth::hash_token(&token).as_str())
        );
        assert_ne!(
            repository.stored_token_hash(&session_id).as_deref(),
            Some(token.as_str())
        );

        let (status, _, identity) = call(
            app.clone(),
            "GET",
            "/api/v1/auth/session",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(identity["learner_id"], learner_id);
        assert_eq!(identity["guest"], true);

        let (status, _, _) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/sign-out",
            Some(&token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, headers, body) =
            call(app, "GET", "/api/v1/auth/session", Some(&token), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "unauthenticated");
        assert_eq!(
            headers
                .get(header::WWW_AUTHENTICATE)
                .and_then(|v| v.to_str().ok()),
            Some("Bearer")
        );
    }

    #[tokio::test]
    async fn a_guest_cannot_revoke_another_learners_session() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let app = app(repository, AuthConfig::for_tests());
        let (_, _, first) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({})),
        )
        .await;
        let (_, _, second) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({})),
        )
        .await;
        let token = first["token"].as_str().expect("token");
        let other_session = second["session_id"].as_str().expect("session");
        let (status, _, _) = call(
            app,
            "DELETE",
            &format!("/api/v1/auth/sessions/{other_session}"),
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn registration_is_generic_and_conversion_preserves_the_learner() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let app = app(repository, AuthConfig::for_tests());
        let (status, _, body) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"email": "ada@example.com", "password": "correct horse battery"})),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body["status"], "accepted");
        let (status, _, body) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"email": "ADA@example.com", "password": "correct horse battery"})),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body["status"], "accepted");

        let (_, _, guest) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({})),
        )
        .await;
        let token = guest["token"].as_str().expect("token");
        let learner_id = guest["learner_id"].as_str().expect("learner");
        let (status, _, converted) = call(
            app,
            "POST",
            "/api/v1/auth/guest/convert",
            Some(token),
            Some(json!({
                "email": "grace@example.com",
                "password": "correct horse battery",
                "idempotency_key": "convert-request-0001"
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(converted["learner_id"], learner_id);
        assert_eq!(converted["guest"], false);
    }

    #[tokio::test]
    async fn rate_limits_return_retry_after() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let mut config = AuthConfig::for_tests();
        config.rate_limits.guest_per_hour = 1;
        let app = app(repository, config);
        let (status, _, _) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/guest",
            None,
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let (status, headers, body) =
            call(app, "POST", "/api/v1/auth/guest", None, Some(json!({}))).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(body["code"], "too_many_requests");
        assert!(headers.get(header::RETRY_AFTER).is_some());
    }

    #[tokio::test]
    async fn malformed_credentials_are_rejected_without_leaking() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let app = app(repository, AuthConfig::for_tests());
        let (status, _, body) = call(
            app.clone(),
            "POST",
            "/api/v1/auth/sign-in",
            None,
            Some(json!({"email": "nobody@example.com", "password": "wrong password value"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "unauthenticated");

        let (status, _, body) = call(
            app,
            "POST",
            "/api/v1/auth/register",
            None,
            Some(json!({"email": "not-an-email", "password": "correct horse battery"})),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["code"], "validation_failed");
    }
}
