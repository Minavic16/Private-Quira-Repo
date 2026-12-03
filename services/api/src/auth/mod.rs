//! Native guest-first authentication and identity.
//!
//! The module owns learner ids, accounts, opaque bearer sessions, password
//! recovery and authentication audit events. It deliberately has no dependency
//! on the Learning Engine or AI. HTTP handlers consume [`SessionIdentity`]; no
//! handler may accept a client-supplied learner id for authorization.

use std::{
    collections::{BTreeSet, HashMap},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::domain::{
    audit::{ActorType, AuditEvent},
    ids::EntityId,
};

mod password;
mod token;

pub use password::{PasswordHasher, PasswordPolicy};
pub use token::{digest_key, generate_token, hash_token};

/// Authentication failures are intentionally coarse at the API boundary.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("authentication required")]
    Unauthenticated,
    #[error("not permitted")]
    Forbidden,
    #[error("invalid reset token")]
    InvalidResetToken,
    #[error("{field}: {reason}")]
    Validation { field: &'static str, reason: String },
    #[error("identity conflict: {0}")]
    Conflict(&'static str),
    #[error("rate limit exceeded; retry after {retry_after_seconds} seconds")]
    RateLimited { retry_after_seconds: i64 },
    #[error("authentication store is unavailable")]
    Unavailable,
    #[error("authentication operation failed: {0}")]
    Internal(String),
}

impl AuthError {
    pub fn validation(field: &'static str, reason: impl Into<String>) -> Self {
        Self::Validation {
            field,
            reason: reason.into(),
        }
    }
}

/// Repository failures are kept separate from user-facing auth errors.
#[derive(Debug, thiserror::Error)]
pub enum AuthStoreError {
    #[error("authentication store is unavailable: {0}")]
    Unavailable(String),
    #[error("authentication store failed: {0}")]
    Internal(String),
}

pub type AuthStoreResult<T> = Result<T, AuthStoreError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatus {
    Active,
    Suspended,
    Closed,
}

impl AccountStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Closed => "closed",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "suspended" => Some(Self::Suspended),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthRole {
    Learner,
    ContentAuthor,
    Reviewer,
    Administrator,
}

impl AuthRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Learner => "learner",
            Self::ContentAuthor => "content_author",
            Self::Reviewer => "reviewer",
            Self::Administrator => "administrator",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "learner" => Some(Self::Learner),
            "content_author" => Some(Self::ContentAuthor),
            "reviewer" => Some(Self::Reviewer),
            "administrator" => Some(Self::Administrator),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRecord {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub email_normalized: String,
    pub email_display: String,
    pub password_hash: String,
    pub status: AccountStatus,
    pub email_verified_at: Option<String>,
    pub last_signed_in_at: Option<String>,
    pub created_at: String,
}

impl AccountRecord {
    pub fn is_active(&self) -> bool {
        self.status == AccountStatus::Active
    }
}

#[derive(Debug, Clone)]
pub struct NewAccount {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub email_normalized: String,
    pub email_display: String,
    pub password_hash: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewSession {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub account_id: Option<EntityId>,
    pub is_guest: bool,
    pub token_hash: String,
    pub created_at: String,
    pub last_seen_at: String,
    pub idle_expires_at: String,
    pub absolute_expires_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIdentity {
    pub session_id: EntityId,
    pub learner_id: EntityId,
    pub account_id: Option<EntityId>,
    pub email: Option<String>,
    pub guest: bool,
    pub roles: Vec<AuthRole>,
    pub expires_at: String,
}

impl SessionIdentity {
    pub fn has_role(&self, role: AuthRole) -> bool {
        self.roles.contains(&role)
    }

    pub fn require_role(&self, role: AuthRole) -> Result<(), AuthError> {
        if self.has_role(role) {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }

    pub fn is_staff(&self) -> bool {
        self.roles.iter().any(|role| {
            matches!(
                role,
                AuthRole::ContentAuthor | AuthRole::Reviewer | AuthRole::Administrator
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub created_at: String,
    pub last_seen_at: String,
    pub expires_at: String,
    pub guest: bool,
}

#[derive(Debug, Clone)]
pub struct NewResetToken {
    pub id: EntityId,
    pub account_id: EntityId,
    pub token_hash: String,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone)]
pub struct ConsumedResetToken {
    pub account_id: EntityId,
    pub learner_id: EntityId,
    pub used_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateLimitDecision {
    Allowed,
    Denied { retry_after_seconds: i64 },
}

#[derive(Debug, Clone)]
pub enum ConvertResult {
    /// The guest was converted by this call.
    Converted(AccountRecord),
    /// The same idempotency key already completed this conversion.
    AlreadyConverted(AccountRecord),
    /// The email belongs to a different learner. No merge is attempted.
    EmailConflict,
    /// This learner already has an account but the operation key does not match.
    AlreadyRegistered,
}

#[async_trait]
pub trait AuthRepository: Send + Sync {
    async fn register_account(
        &self,
        account: &NewAccount,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool>;

    async fn find_account_by_email(
        &self,
        email_normalized: &str,
    ) -> AuthStoreResult<Option<AccountRecord>>;

    async fn find_account_by_learner(
        &self,
        learner_id: &EntityId,
    ) -> AuthStoreResult<Option<AccountRecord>>;

    async fn update_password_hash(
        &self,
        account_id: &EntityId,
        password_hash: &str,
    ) -> AuthStoreResult<()>;

    async fn create_guest(
        &self,
        learner_id: &EntityId,
        display_name: Option<&str>,
        session: &NewSession,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()>;

    async fn issue_session(&self, session: &NewSession, audit: &AuditEvent) -> AuthStoreResult<()>;

    /// Looks up an active session and updates its idle activity timestamp.
    /// `next_idle_expires_at` is clamped to the absolute expiry by the store.
    async fn authenticate_session(
        &self,
        token_hash: &str,
        now: &str,
        next_idle_expires_at: &str,
    ) -> AuthStoreResult<Option<SessionIdentity>>;

    async fn list_sessions(
        &self,
        learner_id: &EntityId,
        now: &str,
    ) -> AuthStoreResult<Vec<SessionSummary>>;

    /// Revokes one session owned by the learner. Returns false when the session
    /// does not belong to that learner or is already revoked.
    async fn revoke_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        reason: &str,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool>;

    async fn revoke_all_sessions(
        &self,
        learner_id: &EntityId,
        except_session_id: Option<&EntityId>,
        reason: &str,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<u64>;

    #[allow(clippy::too_many_arguments)]
    async fn convert_guest(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        idempotency_key: &str,
        account: &NewAccount,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<ConvertResult>;

    async fn create_reset_token(
        &self,
        token: &NewResetToken,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()>;

    /// Marks the token used, updates the password and revokes all sessions in
    /// one transaction. Returns `None` for unknown, expired or used tokens.
    async fn consume_reset_and_set_password(
        &self,
        token_hash: &str,
        new_password_hash: &str,
        now: &str,
    ) -> AuthStoreResult<Option<ConsumedResetToken>>;

    async fn hit_rate_limit(
        &self,
        scope: &str,
        key_hash: &str,
        limit: u32,
        window_seconds: i64,
        now_epoch_seconds: i64,
    ) -> AuthStoreResult<RateLimitDecision>;

    async fn record_audit(&self, audit: &AuditEvent) -> AuthStoreResult<()>;
}

/// Password-reset delivery is a port. No provider credentials are embedded in
/// the repository, and the token is never written to logs or ordinary storage.
#[async_trait]
pub trait ResetTokenSender: Send + Sync {
    async fn send_reset_token(
        &self,
        email: &str,
        token: &str,
        expires_at: &str,
    ) -> Result<(), String>;
}

/// Fails closed. Production must install a provider before recovery works.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnconfiguredResetTokenSender;

#[async_trait]
impl ResetTokenSender for UnconfiguredResetTokenSender {
    async fn send_reset_token(
        &self,
        _email: &str,
        _token: &str,
        _expires_at: &str,
    ) -> Result<(), String> {
        Err("password reset delivery is not configured".to_owned())
    }
}

pub trait Clock: Send + Sync {
    fn now_epoch_seconds(&self) -> i64;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_epoch_seconds(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub struct RateLimitPolicy {
    pub guest_per_hour: u32,
    pub register_per_hour: u32,
    pub sign_in_per_15_minutes: u32,
    pub recovery_per_hour: u32,
    pub reset_per_hour: u32,
}

impl Default for RateLimitPolicy {
    fn default() -> Self {
        Self {
            guest_per_hour: 10,
            register_per_hour: 5,
            sign_in_per_15_minutes: 10,
            recovery_per_hour: 5,
            reset_per_hour: 5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AuthConfig {
    pub idle_seconds: i64,
    pub absolute_seconds: i64,
    pub guest_idle_seconds: i64,
    pub reset_seconds: i64,
    pub password: PasswordPolicy,
    pub rate_limits: RateLimitPolicy,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            idle_seconds: 30 * 24 * 60 * 60,
            absolute_seconds: 90 * 24 * 60 * 60,
            guest_idle_seconds: 30 * 24 * 60 * 60,
            reset_seconds: 30 * 60,
            password: PasswordPolicy::production(),
            rate_limits: RateLimitPolicy::default(),
        }
    }
}

impl AuthConfig {
    /// Lower-cost Argon2 parameters for tests only. Production defaults to the
    /// recorded OWASP starting point.
    pub fn for_tests() -> Self {
        Self {
            password: PasswordPolicy::testing(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionGrant {
    pub learner_id: String,
    pub session_id: String,
    pub token: String,
    pub expires_at: String,
    pub guest: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionRecord {
    pub learner_id: String,
    pub account_id: String,
    pub email: String,
    pub guest: bool,
}

#[derive(Debug, Clone)]
pub struct Accepted {
    pub status: &'static str,
}

#[derive(Clone)]
pub struct AuthService {
    repository: Arc<dyn AuthRepository>,
    config: AuthConfig,
    hasher: PasswordHasher,
    dummy_hash: String,
    reset_sender: Arc<dyn ResetTokenSender>,
    clock: Arc<dyn Clock>,
}

impl AuthService {
    pub fn new(
        repository: Arc<dyn AuthRepository>,
        config: AuthConfig,
        reset_sender: Arc<dyn ResetTokenSender>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, AuthError> {
        let hasher = PasswordHasher::new(&config.password)
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let dummy_hash = hasher
            .hash("quira-dummy-password-value")
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        Ok(Self {
            repository,
            config,
            hasher,
            dummy_hash,
            reset_sender,
            clock,
        })
    }

    pub fn repository(&self) -> &Arc<dyn AuthRepository> {
        &self.repository
    }

    pub fn config(&self) -> &AuthConfig {
        &self.config
    }

    fn now_epoch(&self) -> i64 {
        self.clock.now_epoch_seconds()
    }

    fn now(&self) -> String {
        format_epoch(self.now_epoch())
    }

    fn expires_after(&self, seconds: i64) -> String {
        format_epoch(self.now_epoch().saturating_add(seconds))
    }

    async fn enforce_rate_limit(
        &self,
        scope: &str,
        key: &str,
        limit: u32,
        window_seconds: i64,
    ) -> Result<(), AuthError> {
        let decision = self
            .repository
            .hit_rate_limit(
                scope,
                &digest_key(key),
                limit,
                window_seconds,
                self.now_epoch(),
            )
            .await
            .map_err(map_store_error)?;
        match decision {
            RateLimitDecision::Allowed => Ok(()),
            RateLimitDecision::Denied {
                retry_after_seconds,
            } => Err(AuthError::RateLimited {
                retry_after_seconds,
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn audit(
        &self,
        action: &str,
        actor_type: ActorType,
        actor_id: Option<&str>,
        entity_type: &str,
        entity_id: &str,
        request_id: Option<&str>,
        summary: &str,
        details: serde_json::Value,
    ) -> Result<AuditEvent, AuthError> {
        AuditEvent::new(
            EntityId::generate(),
            self.now(),
            actor_type,
            actor_id.map(str::to_owned),
            action,
            entity_type,
            entity_id,
            request_id.map(str::to_owned),
            summary,
            details,
        )
        .map_err(|error| AuthError::Internal(error.to_string()))
    }

    async fn audit_or_log(&self, event: &AuditEvent) {
        if let Err(error) = self.repository.record_audit(event).await {
            tracing::error!(error = %error, action = %event.action, "auth audit write failed");
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_guest(
        &self,
        display_name: Option<String>,
        client_ip: Option<&str>,
    ) -> Result<SessionGrant, AuthError> {
        self.enforce_rate_limit(
            "guest_ip",
            client_ip.unwrap_or("unknown"),
            self.config.rate_limits.guest_per_hour,
            3_600,
        )
        .await?;

        let display_name = match display_name {
            Some(name) => {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    None
                } else if trimmed.chars().count() > 120 {
                    return Err(AuthError::validation(
                        "display_name",
                        "must contain at most 120 characters",
                    ));
                } else {
                    Some(trimmed.to_owned())
                }
            }
            None => None,
        };

        let now = self.now();
        let learner_id = EntityId::generate();
        let (token, token_hash) = generate_token();
        let session = NewSession {
            id: EntityId::generate(),
            learner_id: learner_id.clone(),
            account_id: None,
            is_guest: true,
            token_hash,
            created_at: now.clone(),
            last_seen_at: now,
            idle_expires_at: self.expires_after(self.config.guest_idle_seconds),
            absolute_expires_at: self.expires_after(self.config.absolute_seconds),
        };
        let audit = self.audit(
            "auth.guest_created",
            ActorType::Learner,
            Some(learner_id.as_str()),
            "learner",
            learner_id.as_str(),
            None,
            "Guest learner created.",
            serde_json::json!({"guest": true}),
        )?;
        self.repository
            .create_guest(&learner_id, display_name.as_deref(), &session, &audit)
            .await
            .map_err(map_store_error)?;
        let expires_at = session.effective_expiry(&self.config)?;
        Ok(SessionGrant {
            learner_id: learner_id.into_string(),
            session_id: session.id.into_string(),
            token,
            expires_at,
            guest: true,
        })
    }

    /// Registration is deliberately generic. It never returns a session and
    /// never reveals whether the email already exists.
    pub async fn register(
        &self,
        email: &str,
        password: &str,
        client_ip: Option<&str>,
    ) -> Result<Accepted, AuthError> {
        self.enforce_rate_limit(
            "register_ip",
            client_ip.unwrap_or("unknown"),
            self.config.rate_limits.register_per_hour,
            3_600,
        )
        .await?;
        let identity = normalize_email(email)?;
        self.hasher.validate_password(password)?;
        let hash = self
            .hasher
            .hash_async(password.to_owned())
            .await
            .map_err(|error| AuthError::Internal(error.to_string()))?;

        let account = NewAccount {
            id: EntityId::generate(),
            learner_id: EntityId::generate(),
            email_normalized: identity.normalized,
            email_display: identity.display,
            password_hash: hash,
            created_at: self.now(),
        };
        let audit = self.audit(
            "auth.account_registered",
            ActorType::Learner,
            Some(account.learner_id.as_str()),
            "learner",
            account.learner_id.as_str(),
            None,
            "Account registered.",
            serde_json::json!({"status": "active"}),
        )?;
        let created = self
            .repository
            .register_account(&account, &audit)
            .await
            .map_err(map_store_error)?;
        if !created {
            tracing::info!("registration request suppressed because the email already exists");
        }
        Ok(Accepted { status: "accepted" })
    }

    pub async fn sign_in(
        &self,
        email: &str,
        password: &str,
        client_ip: Option<&str>,
    ) -> Result<SessionGrant, AuthError> {
        let normalized = normalize_email(email)
            .map(|identity| identity.normalized)
            .unwrap_or_else(|_| email.trim().to_ascii_lowercase());
        self.enforce_rate_limit(
            "sign_in_ip",
            client_ip.unwrap_or("unknown"),
            self.config.rate_limits.sign_in_per_15_minutes,
            900,
        )
        .await?;
        self.enforce_rate_limit(
            "sign_in_email",
            &normalized,
            self.config.rate_limits.sign_in_per_15_minutes,
            900,
        )
        .await?;

        let account = self
            .repository
            .find_account_by_email(&normalized)
            .await
            .map_err(map_store_error)?;

        let password = password.to_owned();
        let (verified, needs_rehash) = if let Some(account) = &account {
            let hash = account.password_hash.clone();
            let hasher = self.hasher.clone();
            let password_for_check = password.clone();
            let valid =
                tokio::task::spawn_blocking(move || hasher.verify(&password_for_check, &hash))
                    .await
                    .map_err(|error| AuthError::Internal(error.to_string()))?;
            let rehash = valid && self.hasher.needs_rehash(&account.password_hash);
            (valid, rehash)
        } else {
            let hasher = self.hasher.clone();
            let dummy = self.dummy_hash.clone();
            let password = password.clone();
            let _ = tokio::task::spawn_blocking(move || hasher.verify(&password, &dummy))
                .await
                .map_err(|error| AuthError::Internal(error.to_string()))?;
            (false, false)
        };

        let Some(account) = account else {
            let audit = self.audit(
                "auth.sign_in_failed",
                ActorType::System,
                None,
                "account",
                "unknown",
                None,
                "Sign-in failed.",
                serde_json::json!({"reason": "invalid_credentials"}),
            )?;
            self.audit_or_log(&audit).await;
            return Err(AuthError::InvalidCredentials);
        };

        if !verified || !account.is_active() {
            let audit = self.audit(
                "auth.sign_in_failed",
                ActorType::Learner,
                Some(account.learner_id.as_str()),
                "account",
                account.id.as_str(),
                None,
                "Sign-in failed.",
                serde_json::json!({"reason": "invalid_credentials"}),
            )?;
            self.audit_or_log(&audit).await;
            return Err(AuthError::InvalidCredentials);
        }

        if needs_rehash {
            let password = password.clone();
            let hasher = self.hasher.clone();
            let account_id = account.id.clone();
            let new_hash =
                tokio::task::spawn_blocking(move || hasher.hash_async_blocking(&password))
                    .await
                    .map_err(|error| AuthError::Internal(error.to_string()))??;
            self.repository
                .update_password_hash(&account_id, &new_hash)
                .await
                .map_err(map_store_error)?;
        }

        let now = self.now();
        let (token, token_hash) = generate_token();
        let session = NewSession {
            id: EntityId::generate(),
            learner_id: account.learner_id.clone(),
            account_id: Some(account.id.clone()),
            is_guest: false,
            token_hash,
            created_at: now.clone(),
            last_seen_at: now,
            idle_expires_at: self.expires_after(self.config.idle_seconds),
            absolute_expires_at: self.expires_after(self.config.absolute_seconds),
        };
        let audit = self.audit(
            "auth.sign_in_succeeded",
            ActorType::Learner,
            Some(account.learner_id.as_str()),
            "session",
            session.id.as_str(),
            None,
            "Sign-in succeeded.",
            serde_json::json!({"account_id": account.id.as_str()}),
        )?;
        self.repository
            .issue_session(&session, &audit)
            .await
            .map_err(map_store_error)?;
        let expires_at = session.effective_expiry(&self.config)?;
        Ok(SessionGrant {
            learner_id: account.learner_id.into_string(),
            session_id: session.id.into_string(),
            token,
            expires_at,
            guest: false,
        })
    }

    pub async fn authenticate(&self, token: &str) -> Result<SessionIdentity, AuthError> {
        if token.len() < 32 || token.len() > 512 {
            return Err(AuthError::Unauthenticated);
        }
        let now = self.now();
        let next_idle = self.expires_after(self.config.idle_seconds);
        self.repository
            .authenticate_session(&hash_token(token), &now, &next_idle)
            .await
            .map_err(map_store_error)?
            .ok_or(AuthError::Unauthenticated)
    }

    pub async fn sign_out(&self, identity: &SessionIdentity) -> Result<(), AuthError> {
        let audit = self.audit(
            "auth.sign_out",
            ActorType::Learner,
            Some(identity.learner_id.as_str()),
            "session",
            identity.session_id.as_str(),
            None,
            "Session signed out.",
            serde_json::json!({}),
        )?;
        let revoked = self
            .repository
            .revoke_session(
                &identity.learner_id,
                &identity.session_id,
                "signed out",
                &self.now(),
                &audit,
            )
            .await
            .map_err(map_store_error)?;
        if !revoked {
            return Err(AuthError::Unauthenticated);
        }
        Ok(())
    }

    pub async fn sessions(
        &self,
        identity: &SessionIdentity,
    ) -> Result<Vec<SessionSummary>, AuthError> {
        self.repository
            .list_sessions(&identity.learner_id, &self.now())
            .await
            .map_err(map_store_error)
    }

    pub async fn revoke_session(
        &self,
        identity: &SessionIdentity,
        session_id: &EntityId,
    ) -> Result<(), AuthError> {
        let audit = self.audit(
            "auth.session_revoked",
            ActorType::Learner,
            Some(identity.learner_id.as_str()),
            "session",
            session_id.as_str(),
            None,
            "Session revoked by its learner.",
            serde_json::json!({}),
        )?;
        let revoked = self
            .repository
            .revoke_session(
                &identity.learner_id,
                session_id,
                "revoked by learner",
                &self.now(),
                &audit,
            )
            .await
            .map_err(map_store_error)?;
        if !revoked {
            return Err(AuthError::Unauthenticated);
        }
        Ok(())
    }

    pub async fn convert_guest(
        &self,
        identity: &SessionIdentity,
        email: &str,
        password: &str,
        idempotency_key: &str,
    ) -> Result<ConversionRecord, AuthError> {
        if idempotency_key.trim().len() < 8 || idempotency_key.trim().len() > 200 {
            return Err(AuthError::validation(
                "idempotency_key",
                "must contain between 8 and 200 characters",
            ));
        }
        if !identity.guest {
            return Err(AuthError::Conflict(
                "the current learner is already registered",
            ));
        }
        let identity_email = normalize_email(email)?;
        self.hasher.validate_password(password)?;
        let password_hash = self
            .hasher
            .hash_async(password.to_owned())
            .await
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let account = NewAccount {
            id: EntityId::generate(),
            learner_id: identity.learner_id.clone(),
            email_normalized: identity_email.normalized,
            email_display: identity_email.display,
            password_hash,
            created_at: self.now(),
        };
        let audit = self.audit(
            "auth.guest_converted",
            ActorType::Learner,
            Some(identity.learner_id.as_str()),
            "learner",
            identity.learner_id.as_str(),
            None,
            "Guest learner converted to an account.",
            serde_json::json!({"account_id": account.id.as_str()}),
        )?;
        let result = self
            .repository
            .convert_guest(
                &identity.learner_id,
                &identity.session_id,
                idempotency_key.trim(),
                &account,
                &self.now(),
                &audit,
            )
            .await
            .map_err(map_store_error)?;
        match result {
            ConvertResult::Converted(account) | ConvertResult::AlreadyConverted(account) => {
                Ok(ConversionRecord {
                    learner_id: account.learner_id.into_string(),
                    account_id: account.id.into_string(),
                    email: account.email_display,
                    guest: false,
                })
            }
            ConvertResult::EmailConflict => Err(AuthError::Conflict(
                "this email already belongs to another learner; sign in instead",
            )),
            ConvertResult::AlreadyRegistered => {
                Err(AuthError::Conflict("this learner already has an account"))
            }
        }
    }

    /// Always returns the same accepted response. Delivery is best-effort and
    /// never reported to the caller because that would reveal account existence.
    pub async fn forgot_password(
        &self,
        email: &str,
        client_ip: Option<&str>,
    ) -> Result<Accepted, AuthError> {
        self.enforce_rate_limit(
            "recovery_ip",
            client_ip.unwrap_or("unknown"),
            self.config.rate_limits.recovery_per_hour,
            3_600,
        )
        .await?;
        let normalized = normalize_email(email)
            .map(|identity| identity.normalized)
            .unwrap_or_else(|_| email.trim().to_ascii_lowercase());
        self.enforce_rate_limit(
            "recovery_email",
            &normalized,
            self.config.rate_limits.recovery_per_hour,
            3_600,
        )
        .await?;

        if let Some(account) = self
            .repository
            .find_account_by_email(&normalized)
            .await
            .map_err(map_store_error)?
        {
            let (token, token_hash) = generate_token();
            let reset = NewResetToken {
                id: EntityId::generate(),
                account_id: account.id.clone(),
                token_hash,
                created_at: self.now(),
                expires_at: self.expires_after(self.config.reset_seconds),
            };
            let audit = self.audit(
                "auth.password_recovery_requested",
                ActorType::System,
                Some(account.learner_id.as_str()),
                "account",
                account.id.as_str(),
                None,
                "Password recovery requested.",
                serde_json::json!({"delivery": "attempted"}),
            )?;
            self.repository
                .create_reset_token(&reset, &audit)
                .await
                .map_err(map_store_error)?;
            if let Err(error) = self
                .reset_sender
                .send_reset_token(&account.email_display, &token, &reset.expires_at)
                .await
            {
                tracing::error!(error = %error, "password reset delivery failed");
            }
        }
        Ok(Accepted { status: "accepted" })
    }

    pub async fn reset_password(
        &self,
        token: &str,
        new_password: &str,
        client_ip: Option<&str>,
    ) -> Result<(), AuthError> {
        self.enforce_rate_limit(
            "reset_ip",
            client_ip.unwrap_or("unknown"),
            self.config.rate_limits.reset_per_hour,
            3_600,
        )
        .await?;
        self.enforce_rate_limit(
            "reset_token",
            token,
            self.config.rate_limits.reset_per_hour,
            3_600,
        )
        .await?;
        self.hasher.validate_password(new_password)?;
        let new_hash = self
            .hasher
            .hash_async(new_password.to_owned())
            .await
            .map_err(|error| AuthError::Internal(error.to_string()))?;
        let consumed = self
            .repository
            .consume_reset_and_set_password(&hash_token(token), &new_hash, &self.now())
            .await
            .map_err(map_store_error)?
            .ok_or(AuthError::InvalidResetToken)?;

        let audit = self.audit(
            "auth.password_reset_completed",
            ActorType::Learner,
            Some(consumed.learner_id.as_str()),
            "account",
            consumed.account_id.as_str(),
            None,
            "Password reset completed and sessions revoked.",
            serde_json::json!({}),
        )?;
        self.audit_or_log(&audit).await;
        Ok(())
    }
}

impl NewSession {
    fn effective_expiry(&self, _config: &AuthConfig) -> Result<String, AuthError> {
        if self.idle_expires_at < self.absolute_expires_at {
            Ok(self.idle_expires_at.clone())
        } else {
            Ok(self.absolute_expires_at.clone())
        }
    }
}

#[derive(Debug, Clone)]
struct NormalizedEmail {
    normalized: String,
    display: String,
}

fn normalize_email(email: &str) -> Result<NormalizedEmail, AuthError> {
    let display = email.trim();
    if display.is_empty() || display.chars().count() > 254 {
        return Err(AuthError::validation(
            "email",
            "enter a valid email address",
        ));
    }
    if display.chars().any(char::is_whitespace) {
        return Err(AuthError::validation(
            "email",
            "enter a valid email address",
        ));
    }
    let mut parts = display.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();
    if local.is_empty()
        || domain.is_empty()
        || !domain.contains('.')
        || parts.next().is_some()
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(AuthError::validation(
            "email",
            "enter a valid email address",
        ));
    }
    Ok(NormalizedEmail {
        normalized: display.to_ascii_lowercase(),
        display: display.to_owned(),
    })
}

fn map_store_error(error: AuthStoreError) -> AuthError {
    match error {
        AuthStoreError::Unavailable(message) => {
            tracing::error!(error = %message, "authentication store unavailable");
            AuthError::Unavailable
        }
        AuthStoreError::Internal(message) => {
            tracing::error!(error = %message, "authentication store operation failed");
            AuthError::Internal(message)
        }
    }
}

/// Formats a Unix timestamp as `YYYY-MM-DDTHH:MM:SSZ` using Howard Hinnant's
/// civil-from-days algorithm. Authentication needs only whole-second UTC.
pub fn format_epoch(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let seconds_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

/// In-memory adapter for unit and HTTP tests. Production uses the PostgreSQL
/// adapter; this adapter is never selected by the process entry point.
#[derive(Default)]
pub struct MemoryAuthRepository {
    state: Mutex<MemoryState>,
}

#[derive(Default)]
struct MemoryState {
    accounts_by_email: HashMap<String, AccountRecord>,
    accounts_by_learner: HashMap<String, AccountRecord>,
    roles: HashMap<String, BTreeSet<AuthRole>>,
    sessions: HashMap<String, NewSession>,
    session_tokens: HashMap<String, String>,
    revoked: HashMap<String, (String, String)>,
    resets: HashMap<String, MemoryReset>,
    operations: HashMap<(String, String), ConvertResult>,
    rate_limits: HashMap<(String, String, i64), u32>,
    audits: Vec<AuditEvent>,
}

#[derive(Clone)]
struct MemoryReset {
    account_id: EntityId,
    learner_id: EntityId,
    expires_at: String,
    used_at: Option<String>,
}

impl MemoryAuthRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn audit_events(&self) -> Vec<AuditEvent> {
        self.state
            .lock()
            .expect("memory auth state lock")
            .audits
            .clone()
    }

    pub fn stored_token_hash(&self, session_id: &str) -> Option<String> {
        self.state
            .lock()
            .expect("memory auth state lock")
            .sessions
            .get(session_id)
            .map(|session| session.token_hash.clone())
    }

    pub fn session_count(&self) -> usize {
        self.state
            .lock()
            .expect("memory auth state lock")
            .sessions
            .len()
    }

    pub fn add_role(&self, learner_id: &EntityId, role: AuthRole) {
        let mut state = self.state.lock().expect("memory auth state lock");
        if let Some(account_id) = state
            .accounts_by_learner
            .get(learner_id.as_str())
            .map(|account| account.id.as_str().to_owned())
        {
            state.roles.entry(account_id).or_default().insert(role);
        }
    }

    fn active(&self, state: &MemoryState, token_hash: &str, now: &str) -> Option<NewSession> {
        let session_id = state.session_tokens.get(token_hash)?;
        let session = state.sessions.get(session_id)?;
        if state.revoked.contains_key(session_id)
            || session.idle_expires_at.as_str() <= now
            || session.absolute_expires_at.as_str() <= now
        {
            return None;
        }
        Some(session.clone())
    }
}

#[async_trait]
impl AuthRepository for MemoryAuthRepository {
    async fn register_account(
        &self,
        account: &NewAccount,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool> {
        let mut state = self.state.lock().expect("memory auth state lock");
        if state
            .accounts_by_email
            .contains_key(&account.email_normalized)
        {
            return Ok(false);
        }
        let record = AccountRecord {
            id: account.id.clone(),
            learner_id: account.learner_id.clone(),
            email_normalized: account.email_normalized.clone(),
            email_display: account.email_display.clone(),
            password_hash: account.password_hash.clone(),
            status: AccountStatus::Active,
            email_verified_at: None,
            last_signed_in_at: None,
            created_at: account.created_at.clone(),
        };
        state
            .accounts_by_email
            .insert(record.email_normalized.clone(), record.clone());
        state
            .accounts_by_learner
            .insert(record.learner_id.as_str().to_owned(), record.clone());
        state
            .roles
            .entry(record.id.as_str().to_owned())
            .or_default()
            .insert(AuthRole::Learner);
        state.audits.push(audit.clone());
        Ok(true)
    }

    async fn find_account_by_email(
        &self,
        email_normalized: &str,
    ) -> AuthStoreResult<Option<AccountRecord>> {
        Ok(self
            .state
            .lock()
            .expect("memory auth state lock")
            .accounts_by_email
            .get(email_normalized)
            .cloned())
    }

    async fn find_account_by_learner(
        &self,
        learner_id: &EntityId,
    ) -> AuthStoreResult<Option<AccountRecord>> {
        Ok(self
            .state
            .lock()
            .expect("memory auth state lock")
            .accounts_by_learner
            .get(learner_id.as_str())
            .cloned())
    }

    async fn update_password_hash(
        &self,
        account_id: &EntityId,
        password_hash: &str,
    ) -> AuthStoreResult<()> {
        let mut state = self.state.lock().expect("memory auth state lock");
        for account in state.accounts_by_email.values_mut() {
            if account.id == *account_id {
                account.password_hash = password_hash.to_owned();
                let updated = account.clone();
                state
                    .accounts_by_learner
                    .insert(updated.learner_id.as_str().to_owned(), updated);
                return Ok(());
            }
        }
        Err(AuthStoreError::Internal(
            "account not found while rehashing".to_owned(),
        ))
    }

    async fn create_guest(
        &self,
        learner_id: &EntityId,
        _display_name: Option<&str>,
        session: &NewSession,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()> {
        let mut state = self.state.lock().expect("memory auth state lock");
        state
            .sessions
            .insert(session.id.as_str().to_owned(), session.clone());
        state
            .session_tokens
            .insert(session.token_hash.clone(), session.id.as_str().to_owned());
        let _ = learner_id;
        state.audits.push(audit.clone());
        Ok(())
    }

    async fn issue_session(&self, session: &NewSession, audit: &AuditEvent) -> AuthStoreResult<()> {
        let mut state = self.state.lock().expect("memory auth state lock");
        if let Some(account_id) = &session.account_id {
            for account in state.accounts_by_email.values_mut() {
                if account.id == *account_id {
                    account.last_signed_in_at = Some(session.created_at.clone());
                    let updated = account.clone();
                    state
                        .accounts_by_learner
                        .insert(updated.learner_id.as_str().to_owned(), updated);
                    break;
                }
            }
        }
        state
            .sessions
            .insert(session.id.as_str().to_owned(), session.clone());
        state
            .session_tokens
            .insert(session.token_hash.clone(), session.id.as_str().to_owned());
        state.audits.push(audit.clone());
        Ok(())
    }

    async fn authenticate_session(
        &self,
        token_hash: &str,
        now: &str,
        next_idle_expires_at: &str,
    ) -> AuthStoreResult<Option<SessionIdentity>> {
        let mut state = self.state.lock().expect("memory auth state lock");
        let Some(mut session) = self.active(&state, token_hash, now) else {
            return Ok(None);
        };

        if let Some(account_id) = &session.account_id {
            let account = state
                .accounts_by_email
                .values()
                .find(|account| account.id == *account_id)
                .cloned();
            let Some(account) = account else {
                return Ok(None);
            };
            if !account.is_active() {
                return Ok(None);
            }
        }

        session.last_seen_at = now.to_owned();
        if next_idle_expires_at < session.absolute_expires_at.as_str() {
            session.idle_expires_at = next_idle_expires_at.to_owned();
        } else {
            session.idle_expires_at = session.absolute_expires_at.clone();
        }
        state
            .sessions
            .insert(session.id.as_str().to_owned(), session.clone());

        let account = session.account_id.as_ref().and_then(|account_id| {
            state
                .accounts_by_email
                .values()
                .find(|account| account.id == *account_id)
                .cloned()
        });
        let roles = if let Some(account) = &account {
            let mut roles = state
                .roles
                .get(account.id.as_str())
                .cloned()
                .unwrap_or_default();
            roles.insert(AuthRole::Learner);
            roles.into_iter().collect()
        } else {
            vec![AuthRole::Learner]
        };
        let expires_at = if session.idle_expires_at < session.absolute_expires_at {
            session.idle_expires_at.clone()
        } else {
            session.absolute_expires_at.clone()
        };
        let guest = account.is_none();
        Ok(Some(SessionIdentity {
            session_id: session.id,
            learner_id: session.learner_id,
            account_id: session.account_id,
            email: account.map(|account| account.email_display),
            guest,
            roles,
            expires_at,
        }))
    }

    async fn list_sessions(
        &self,
        learner_id: &EntityId,
        now: &str,
    ) -> AuthStoreResult<Vec<SessionSummary>> {
        let state = self.state.lock().expect("memory auth state lock");
        let mut sessions: Vec<_> = state
            .sessions
            .values()
            .filter(|session| {
                session.learner_id == *learner_id
                    && !state.revoked.contains_key(session.id.as_str())
                    && session.idle_expires_at.as_str() > now
                    && session.absolute_expires_at.as_str() > now
            })
            .map(|session| SessionSummary {
                session_id: session.id.as_str().to_owned(),
                created_at: session.created_at.clone(),
                last_seen_at: session.last_seen_at.clone(),
                expires_at: if session.idle_expires_at < session.absolute_expires_at {
                    session.idle_expires_at.clone()
                } else {
                    session.absolute_expires_at.clone()
                },
                guest: session.is_guest,
            })
            .collect();
        sessions.sort_by(|left, right| right.created_at.cmp(&left.created_at));
        Ok(sessions)
    }

    async fn revoke_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        reason: &str,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool> {
        let mut state = self.state.lock().expect("memory auth state lock");
        let Some(session) = state.sessions.get(session_id.as_str()).cloned() else {
            return Ok(false);
        };
        if session.learner_id != *learner_id || state.revoked.contains_key(session_id.as_str()) {
            return Ok(false);
        }
        state.revoked.insert(
            session_id.as_str().to_owned(),
            (now.to_owned(), reason.to_owned()),
        );
        state.audits.push(audit.clone());
        Ok(true)
    }

    async fn revoke_all_sessions(
        &self,
        learner_id: &EntityId,
        except_session_id: Option<&EntityId>,
        reason: &str,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<u64> {
        let mut state = self.state.lock().expect("memory auth state lock");
        let ids: Vec<String> = state
            .sessions
            .values()
            .filter(|session| {
                session.learner_id == *learner_id
                    && except_session_id != Some(&session.id)
                    && !state.revoked.contains_key(session.id.as_str())
            })
            .map(|session| session.id.as_str().to_owned())
            .collect();
        for id in &ids {
            state
                .revoked
                .insert(id.clone(), (now.to_owned(), reason.to_owned()));
        }
        state.audits.push(audit.clone());
        Ok(ids.len() as u64)
    }

    async fn convert_guest(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        idempotency_key: &str,
        account: &NewAccount,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<ConvertResult> {
        let mut state = self.state.lock().expect("memory auth state lock");
        if let Some(existing) = state.accounts_by_learner.get(learner_id.as_str()).cloned() {
            let key = (learner_id.as_str().to_owned(), idempotency_key.to_owned());
            if let Some(ConvertResult::Converted(converted)) = state.operations.get(&key) {
                if converted.id == existing.id {
                    return Ok(ConvertResult::AlreadyConverted(existing));
                }
            }
            return Ok(ConvertResult::AlreadyRegistered);
        }
        if state
            .accounts_by_email
            .contains_key(&account.email_normalized)
        {
            return Ok(ConvertResult::EmailConflict);
        }
        let record = AccountRecord {
            id: account.id.clone(),
            learner_id: account.learner_id.clone(),
            email_normalized: account.email_normalized.clone(),
            email_display: account.email_display.clone(),
            password_hash: account.password_hash.clone(),
            status: AccountStatus::Active,
            email_verified_at: None,
            last_signed_in_at: None,
            created_at: account.created_at.clone(),
        };
        state
            .accounts_by_email
            .insert(record.email_normalized.clone(), record.clone());
        state
            .accounts_by_learner
            .insert(record.learner_id.as_str().to_owned(), record.clone());
        state
            .roles
            .entry(record.id.as_str().to_owned())
            .or_default()
            .insert(AuthRole::Learner);
        if let Some(session) = state.sessions.get_mut(session_id.as_str()) {
            if session.learner_id == *learner_id {
                session.account_id = Some(record.id.clone());
                session.is_guest = false;
            }
        }
        state.operations.insert(
            (learner_id.as_str().to_owned(), idempotency_key.to_owned()),
            ConvertResult::Converted(record.clone()),
        );
        let _ = now;
        state.audits.push(audit.clone());
        Ok(ConvertResult::Converted(record))
    }

    async fn create_reset_token(
        &self,
        token: &NewResetToken,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()> {
        let mut state = self.state.lock().expect("memory auth state lock");
        let Some(account) = state
            .accounts_by_email
            .values()
            .find(|account| account.id == token.account_id)
            .cloned()
        else {
            return Err(AuthStoreError::Internal(
                "account not found while creating reset token".to_owned(),
            ));
        };
        state.resets.insert(
            token.token_hash.clone(),
            MemoryReset {
                account_id: account.id,
                learner_id: account.learner_id,
                expires_at: token.expires_at.clone(),
                used_at: None,
            },
        );
        state.audits.push(audit.clone());
        Ok(())
    }

    async fn consume_reset_and_set_password(
        &self,
        token_hash: &str,
        new_password_hash: &str,
        now: &str,
    ) -> AuthStoreResult<Option<ConsumedResetToken>> {
        let mut state = self.state.lock().expect("memory auth state lock");
        let Some(reset) = state.resets.get(token_hash).cloned() else {
            return Ok(None);
        };
        if reset.used_at.is_some() || reset.expires_at.as_str() <= now {
            return Ok(None);
        }
        let Some(reset_entry) = state.resets.get_mut(token_hash) else {
            return Ok(None);
        };
        reset_entry.used_at = Some(now.to_owned());
        let account_id = reset.account_id.clone();
        let learner_id = reset.learner_id.clone();
        for account in state.accounts_by_email.values_mut() {
            if account.id == account_id {
                account.password_hash = new_password_hash.to_owned();
                let updated = account.clone();
                state
                    .accounts_by_learner
                    .insert(updated.learner_id.as_str().to_owned(), updated);
                break;
            }
        }
        let session_ids: Vec<String> = state
            .sessions
            .values()
            .filter(|session| session.learner_id == learner_id)
            .map(|session| session.id.as_str().to_owned())
            .collect();
        for id in session_ids {
            state
                .revoked
                .entry(id)
                .or_insert_with(|| (now.to_owned(), "password reset".to_owned()));
        }
        Ok(Some(ConsumedResetToken {
            account_id,
            learner_id,
            used_at: now.to_owned(),
        }))
    }

    async fn hit_rate_limit(
        &self,
        scope: &str,
        key_hash: &str,
        limit: u32,
        window_seconds: i64,
        now_epoch_seconds: i64,
    ) -> AuthStoreResult<RateLimitDecision> {
        let window_start = now_epoch_seconds - now_epoch_seconds.rem_euclid(window_seconds);
        let key = (scope.to_owned(), key_hash.to_owned(), window_start);
        let mut state = self.state.lock().expect("memory auth state lock");
        let count = state.rate_limits.entry(key).or_insert(0);
        *count += 1;
        if *count > limit {
            Ok(RateLimitDecision::Denied {
                retry_after_seconds: (window_start + window_seconds - now_epoch_seconds).max(1),
            })
        } else {
            Ok(RateLimitDecision::Allowed)
        }
    }

    async fn record_audit(&self, audit: &AuditEvent) -> AuthStoreResult<()> {
        self.state
            .lock()
            .expect("memory auth state lock")
            .audits
            .push(audit.clone());
        Ok(())
    }
}

/// A deterministic clock for tests.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock {
    seconds: i64,
}

impl FixedClock {
    pub fn new(seconds: i64) -> Self {
        Self { seconds }
    }
}

impl Clock for FixedClock {
    fn now_epoch_seconds(&self) -> i64 {
        self.seconds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(repository: Arc<MemoryAuthRepository>) -> AuthService {
        AuthService::new(
            repository,
            AuthConfig::for_tests(),
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(SystemClock),
        )
        .expect("auth service")
    }

    #[test]
    fn epoch_formatting_is_rfc3339_utc() {
        assert_eq!(format_epoch(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_epoch(1_767_225_600), "2026-01-01T00:00:00Z");
    }

    #[tokio::test]
    async fn guest_sessions_are_hashed_and_scoped_to_the_learner() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = service(repository.clone());
        let grant = auth
            .create_guest(Some("Ada".to_owned()), Some("203.0.113.1"))
            .await
            .expect("guest");

        let stored = repository
            .stored_token_hash(&grant.session_id)
            .expect("stored token hash");
        assert_ne!(stored, grant.token);
        assert_eq!(stored, hash_token(&grant.token));
        assert_eq!(stored.len(), 64);

        let identity = auth.authenticate(&grant.token).await.expect("identity");
        assert_eq!(identity.learner_id.as_str(), grant.learner_id);
        assert!(identity.guest);
        assert!(identity.has_role(AuthRole::Learner));
        assert!(!identity.is_staff());
    }

    #[tokio::test]
    async fn registration_is_generic_for_duplicate_email() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = service(repository.clone());
        auth.register("ada@example.com", "correct horse battery", None)
            .await
            .expect("first registration");
        auth.register("ADA@example.com", "correct horse battery", None)
            .await
            .expect("duplicate is hidden");
        assert_eq!(repository.session_count(), 0);
    }

    #[tokio::test]
    async fn sign_in_failure_is_generic_and_success_is_audited() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = service(repository.clone());
        auth.register("ada@example.com", "correct horse battery", None)
            .await
            .expect("register");
        let wrong = auth
            .sign_in("ada@example.com", "wrong password value", None)
            .await;
        assert!(matches!(wrong, Err(AuthError::InvalidCredentials)));
        let unknown = auth
            .sign_in("nobody@example.com", "correct horse battery", None)
            .await;
        assert!(matches!(unknown, Err(AuthError::InvalidCredentials)));

        let grant = auth
            .sign_in("ada@example.com", "correct horse battery", None)
            .await
            .expect("sign in");
        assert!(!grant.guest);
        let actions: Vec<String> = repository
            .audit_events()
            .into_iter()
            .map(|event| event.action)
            .collect();
        assert!(actions.contains(&"auth.sign_in_succeeded".to_owned()));
        assert!(actions.contains(&"auth.sign_in_failed".to_owned()));
    }

    #[tokio::test]
    async fn revocation_takes_effect_immediately() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = service(repository);
        let grant = auth.create_guest(None, None).await.expect("guest");
        let identity = auth.authenticate(&grant.token).await.expect("identity");
        auth.sign_out(&identity).await.expect("sign out");
        assert!(matches!(
            auth.authenticate(&grant.token).await,
            Err(AuthError::Unauthenticated)
        ));
    }

    #[tokio::test]
    async fn guest_conversion_is_idempotent_and_preserves_learner_id() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = service(repository);
        let grant = auth.create_guest(None, None).await.expect("guest");
        let identity = auth.authenticate(&grant.token).await.expect("identity");

        let converted = auth
            .convert_guest(
                &identity,
                "ada@example.com",
                "correct horse battery",
                "convert-request-0001",
            )
            .await
            .expect("convert");
        assert_eq!(converted.learner_id, grant.learner_id);

        let retried = auth
            .convert_guest(
                &identity,
                "ada@example.com",
                "correct horse battery",
                "convert-request-0001",
            )
            .await
            .expect("idempotent retry");
        assert_eq!(retried.account_id, converted.account_id);

        let other = auth.create_guest(None, None).await.expect("other guest");
        let other_identity = auth.authenticate(&other.token).await.expect("identity");
        let conflict = auth
            .convert_guest(
                &other_identity,
                "ada@example.com",
                "correct horse battery",
                "convert-request-0002",
            )
            .await;
        assert!(matches!(conflict, Err(AuthError::Conflict(_))));
    }

    #[tokio::test]
    async fn reset_tokens_are_single_use_and_revoke_sessions() {
        #[derive(Default)]
        struct Capture {
            token: Mutex<Option<String>>,
        }
        #[async_trait]
        impl ResetTokenSender for Capture {
            async fn send_reset_token(
                &self,
                _email: &str,
                token: &str,
                _expires_at: &str,
            ) -> Result<(), String> {
                *self.token.lock().expect("capture") = Some(token.to_owned());
                Ok(())
            }
        }
        let capture = Arc::new(Capture::default());
        let repository = Arc::new(MemoryAuthRepository::new());
        let auth = AuthService::new(
            repository,
            AuthConfig::for_tests(),
            capture.clone(),
            Arc::new(SystemClock),
        )
        .expect("auth");
        auth.register("ada@example.com", "correct horse battery", None)
            .await
            .expect("register");
        let grant = auth
            .sign_in("ada@example.com", "correct horse battery", None)
            .await
            .expect("sign in");
        auth.forgot_password("ada@example.com", None)
            .await
            .expect("forgot");
        let token = capture
            .token
            .lock()
            .expect("capture")
            .clone()
            .expect("reset token");

        auth.reset_password(&token, "another correct battery", None)
            .await
            .expect("reset");
        assert!(matches!(
            auth.authenticate(&grant.token).await,
            Err(AuthError::Unauthenticated)
        ));
        assert!(matches!(
            auth.reset_password(&token, "third correct battery", None)
                .await,
            Err(AuthError::InvalidResetToken)
        ));
    }

    #[tokio::test]
    async fn rate_limits_are_scoped_and_report_retry_after() {
        let repository = Arc::new(MemoryAuthRepository::new());
        let mut config = AuthConfig::for_tests();
        config.rate_limits.guest_per_hour = 1;
        let auth = AuthService::new(
            repository,
            config,
            Arc::new(UnconfiguredResetTokenSender),
            Arc::new(SystemClock),
        )
        .expect("auth");
        auth.create_guest(None, Some("203.0.113.4"))
            .await
            .expect("first guest");
        let limited = auth.create_guest(None, Some("203.0.113.4")).await;
        assert!(matches!(limited, Err(AuthError::RateLimited { .. })));
        auth.create_guest(None, Some("203.0.113.5"))
            .await
            .expect("separate IP");
    }
}
