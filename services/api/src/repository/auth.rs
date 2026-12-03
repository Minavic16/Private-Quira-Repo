//! PostgreSQL adapter for authentication and identity.
//!
//! All identity, credential and session mutations are transactional. Session
//! tokens and reset tokens are stored only as SHA-256 hashes.

use async_trait::async_trait;
use deadpool_postgres::{GenericClient, Pool, Transaction};
use tokio_postgres::Row;

use crate::{
    auth::{
        AccountRecord, AccountStatus, AuthRepository, AuthRole, AuthStoreError, AuthStoreResult,
        ConsumedResetToken, ConvertResult, NewAccount, NewResetToken, NewSession,
        RateLimitDecision, SessionIdentity, SessionSummary,
    },
    domain::{audit::AuditEvent, ids::EntityId},
};

#[derive(Clone)]
pub struct PostgresAuthRepository {
    pool: Pool,
}

impl PostgresAuthRepository {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    async fn client(&self) -> AuthStoreResult<deadpool_postgres::Client> {
        self.pool
            .get()
            .await
            .map_err(|error| AuthStoreError::Unavailable(error.to_string()))
    }
}

const ACCOUNT_COLUMNS: &str = "
    id::text AS id,
    learner_id::text AS learner_id,
    email_normalized,
    email_display,
    password_hash,
    status,
    to_char(email_verified_at AT TIME ZONE 'UTC',
            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS email_verified_at,
    to_char(last_signed_in_at AT TIME ZONE 'UTC',
            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_signed_in_at,
    to_char(created_at AT TIME ZONE 'UTC',
            'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at";

fn account_from_row(row: &Row) -> AuthStoreResult<AccountRecord> {
    let status: String = row.get("status");
    let status = AccountStatus::parse(&status).ok_or_else(|| {
        AuthStoreError::Internal(format!("unknown account status stored: {status}"))
    })?;
    Ok(AccountRecord {
        id: parse_id(row, "id")?,
        learner_id: parse_id(row, "learner_id")?,
        email_normalized: row.get("email_normalized"),
        email_display: row.get("email_display"),
        password_hash: row.get("password_hash"),
        status,
        email_verified_at: format_timestamp(row, "email_verified_at"),
        last_signed_in_at: format_timestamp(row, "last_signed_in_at"),
        created_at: format_required_timestamp(row, "created_at")?,
    })
}

fn parse_id(row: &Row, column: &str) -> AuthStoreResult<EntityId> {
    let value: String = row.get(column);
    EntityId::parse(value.clone())
        .map_err(|error| AuthStoreError::Internal(format!("stored {column} is invalid: {error}")))
}

fn format_timestamp(row: &Row, column: &str) -> Option<String> {
    let value: Option<String> = row.get(column);
    value
}

fn format_required_timestamp(row: &Row, column: &str) -> AuthStoreResult<String> {
    row.get::<_, Option<String>>(column)
        .ok_or_else(|| AuthStoreError::Internal(format!("stored {column} is null")))
}

async fn insert_audit<C: GenericClient + Sync>(
    client: &C,
    audit: &AuditEvent,
) -> AuthStoreResult<()> {
    client
        .execute(
            "INSERT INTO audit_events (
                id, occurred_at, actor_type, actor_id, action, entity_type,
                entity_id, request_id, summary, details
             ) VALUES ($1::text::uuid, $2::text::timestamptz, $3, $4, $5, $6, $7, $8, $9, $10)",
            &[
                &audit.id.as_str(),
                &audit.occurred_at,
                &audit.actor_type.as_str(),
                &audit.actor_id,
                &audit.action,
                &audit.entity_type,
                &audit.entity_id,
                &audit.request_id,
                &audit.summary,
                &audit.details,
            ],
        )
        .await
        .map_err(internal)?;
    Ok(())
}

fn internal(error: tokio_postgres::Error) -> AuthStoreError {
    let cause = error
        .into_source()
        .map(|source| format!(": {source}"))
        .unwrap_or_default();
    AuthStoreError::Internal(format!("postgres operation failed{cause}"))
}

fn select_account_sql(where_clause: &str) -> String {
    format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE {where_clause}")
}

#[async_trait]
impl AuthRepository for PostgresAuthRepository {
    async fn register_account(
        &self,
        account: &NewAccount,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        transaction
            .execute(
                "INSERT INTO learner_profiles (id, display_name, created_at, updated_at)
                 VALUES ($1::text::uuid, NULL, $2::text::timestamptz, $2::text::timestamptz)",
                &[&account.learner_id.as_str(), &account.created_at],
            )
            .await
            .map_err(internal)?;

        let statement = transaction
            .prepare(
                "INSERT INTO accounts (
                    id, learner_id, email_normalized, email_display, password_hash,
                    status, created_at, updated_at
                 ) VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, 'active',
                           $6::text::timestamptz, $6::text::timestamptz)
                 ON CONFLICT (email_normalized) DO NOTHING",
            )
            .await
            .map_err(internal)?;
        eprintln!("convert account insert params: {:?}", statement.params());
        let inserted = transaction
            .execute(
                &statement,
                &[
                    &account.id.as_str(),
                    &account.learner_id.as_str(),
                    &account.email_normalized,
                    &account.email_display,
                    &account.password_hash,
                    &account.created_at,
                ],
            )
            .await
            .map_err(internal)?;

        if inserted == 0 {
            transaction.rollback().await.map_err(internal)?;
            return Ok(false);
        }

        transaction
            .execute(
                "INSERT INTO account_roles (account_id, role, granted_by)
                 VALUES ($1::text::uuid, 'learner', 'registration')",
                &[&account.id.as_str()],
            )
            .await
            .map_err(internal)?;

        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
        Ok(true)
    }

    async fn find_account_by_email(
        &self,
        email_normalized: &str,
    ) -> AuthStoreResult<Option<AccountRecord>> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                &select_account_sql("email_normalized = $1"),
                &[&email_normalized],
            )
            .await
            .map_err(internal)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn find_account_by_learner(
        &self,
        learner_id: &EntityId,
    ) -> AuthStoreResult<Option<AccountRecord>> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                &select_account_sql("learner_id = $1::text::uuid"),
                &[&learner_id.as_str()],
            )
            .await
            .map_err(internal)?;
        row.as_ref().map(account_from_row).transpose()
    }

    async fn update_password_hash(
        &self,
        account_id: &EntityId,
        password_hash: &str,
    ) -> AuthStoreResult<()> {
        let client = self.client().await?;
        let updated = client
            .execute(
                "UPDATE accounts SET password_hash = $2 WHERE id = $1::text::uuid",
                &[&account_id.as_str(), &password_hash],
            )
            .await
            .map_err(internal)?;
        if updated != 1 {
            return Err(AuthStoreError::Internal(
                "account disappeared during password upgrade".to_owned(),
            ));
        }
        Ok(())
    }

    async fn create_guest(
        &self,
        learner_id: &EntityId,
        display_name: Option<&str>,
        session: &NewSession,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        transaction
            .execute(
                "INSERT INTO learner_profiles (id, display_name, created_at, updated_at)
                 VALUES ($1::text::uuid, $2, $3::text::timestamptz, $3::text::timestamptz)",
                &[&learner_id.as_str(), &display_name, &session.created_at],
            )
            .await
            .map_err(internal)?;

        insert_session(&transaction, session).await?;
        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
        Ok(())
    }

    async fn issue_session(&self, session: &NewSession, audit: &AuditEvent) -> AuthStoreResult<()> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        insert_session(&transaction, session).await?;

        if let Some(account_id) = &session.account_id {
            transaction
                .execute(
                    "UPDATE accounts SET last_signed_in_at = $2::text::timestamptz
                      WHERE id = $1::text::uuid",
                    &[&account_id.as_str(), &session.created_at],
                )
                .await
                .map_err(internal)?;
        }

        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
        Ok(())
    }

    async fn authenticate_session(
        &self,
        token_hash: &str,
        now: &str,
        next_idle_expires_at: &str,
    ) -> AuthStoreResult<Option<SessionIdentity>> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        let row = transaction
            .query_opt(
                "UPDATE auth_sessions
                    SET last_seen_at = $2::text::timestamptz,
                        idle_expires_at = LEAST($3::text::timestamptz, absolute_expires_at)
                  WHERE token_hash = $1
                    AND revoked_at IS NULL
                    AND idle_expires_at > $2::text::timestamptz
                    AND absolute_expires_at > $2::text::timestamptz
                  RETURNING id::text AS session_id,
                            learner_id::text AS learner_id,
                            account_id::text AS account_id,
                            to_char(LEAST(idle_expires_at, absolute_expires_at)
                                    AT TIME ZONE 'UTC',
                                    'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at",
                &[&token_hash, &now, &next_idle_expires_at],
            )
            .await
            .map_err(internal)?;

        let Some(row) = row else {
            transaction.rollback().await.map_err(internal)?;
            return Ok(None);
        };

        let account_id: Option<String> = row.get("account_id");
        let mut email = None;
        let mut roles = vec![AuthRole::Learner];

        if let Some(account_id) = &account_id {
            let account_row = transaction
                .query_opt(
                    "SELECT status, email_display FROM accounts WHERE id = $1::text::uuid",
                    &[&account_id],
                )
                .await
                .map_err(internal)?;
            let Some(account_row) = account_row else {
                transaction.rollback().await.map_err(internal)?;
                return Ok(None);
            };
            let status: String = account_row.get("status");
            if AccountStatus::parse(&status) != Some(AccountStatus::Active) {
                transaction.rollback().await.map_err(internal)?;
                return Ok(None);
            }
            email = Some(account_row.get::<_, String>("email_display"));

            let role_rows = transaction
                .query(
                    "SELECT role FROM account_roles WHERE account_id = $1::text::uuid",
                    &[&account_id],
                )
                .await
                .map_err(internal)?;
            let mut granted: Vec<AuthRole> = role_rows
                .into_iter()
                .filter_map(|row| AuthRole::parse(&row.get::<_, String>("role")))
                .collect();
            granted.sort();
            granted.dedup();
            if !granted.is_empty() {
                roles = granted;
            }
        }

        transaction.commit().await.map_err(internal)?;

        Ok(Some(SessionIdentity {
            session_id: parse_id(&row, "session_id")?,
            learner_id: parse_id(&row, "learner_id")?,
            account_id: account_id.as_deref().map(parse_entity_id).transpose()?,
            email,
            guest: account_id.is_none(),
            roles,
            expires_at: row.get("expires_at"),
        }))
    }

    async fn list_sessions(
        &self,
        learner_id: &EntityId,
        now: &str,
    ) -> AuthStoreResult<Vec<SessionSummary>> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT id::text AS session_id,
                        to_char(created_at AT TIME ZONE 'UTC',
                                'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                        to_char(last_seen_at AT TIME ZONE 'UTC',
                                'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_seen_at,
                        to_char(LEAST(idle_expires_at, absolute_expires_at)
                                AT TIME ZONE 'UTC',
                                'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                        is_guest
                   FROM auth_sessions
                  WHERE learner_id = $1::text::uuid
                    AND revoked_at IS NULL
                    AND idle_expires_at > $2::text::timestamptz
                    AND absolute_expires_at > $2::text::timestamptz
                  ORDER BY created_at DESC",
                &[&learner_id.as_str(), &now],
            )
            .await
            .map_err(internal)?;

        Ok(rows
            .into_iter()
            .map(|row| SessionSummary {
                session_id: row.get("session_id"),
                created_at: row.get("created_at"),
                last_seen_at: row.get("last_seen_at"),
                expires_at: row.get("expires_at"),
                guest: row.get("is_guest"),
            })
            .collect())
    }

    async fn revoke_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        reason: &str,
        now: &str,
        audit: &AuditEvent,
    ) -> AuthStoreResult<bool> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;
        let updated = transaction
            .execute(
                "UPDATE auth_sessions
                    SET revoked_at = $3::text::timestamptz, revoked_reason = $4
                  WHERE id = $1::text::uuid AND learner_id = $2::text::uuid
                    AND revoked_at IS NULL",
                &[&session_id.as_str(), &learner_id.as_str(), &now, &reason],
            )
            .await
            .map_err(internal)?;
        if updated == 0 {
            transaction.rollback().await.map_err(internal)?;
            return Ok(false);
        }
        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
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
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;
        let updated = transaction
            .execute(
                "UPDATE auth_sessions
                    SET revoked_at = $3::text::timestamptz, revoked_reason = $4
                  WHERE learner_id = $1::text::uuid
                    AND revoked_at IS NULL
                    AND ($2::text::uuid IS NULL OR id <> $2::text::uuid)",
                &[
                    &learner_id.as_str(),
                    &except_session_id.map(EntityId::as_str),
                    &now,
                    &reason,
                ],
            )
            .await
            .map_err(internal)?;
        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
        Ok(updated)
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
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        if let Some(existing) = transaction
            .query_opt(
                "SELECT result->>'account_id' AS account_id
                   FROM auth_operations
                  WHERE learner_id = $1::text::uuid AND idempotency_key = $2",
                &[&learner_id.as_str(), &idempotency_key],
            )
            .await
            .map_err(internal)?
        {
            let account_id: String = existing.get("account_id");
            let account_id = parse_entity_id(&account_id)?;
            let row = transaction
                .query_opt(
                    &select_account_sql("id = $1::text::uuid"),
                    &[&account_id.as_str()],
                )
                .await
                .map_err(internal)?;
            let account = row
                .as_ref()
                .map(account_from_row)
                .transpose()?
                .ok_or_else(|| {
                    AuthStoreError::Internal(
                        "completed guest conversion references a missing account".to_owned(),
                    )
                })?;
            transaction.commit().await.map_err(internal)?;
            return Ok(ConvertResult::AlreadyConverted(account));
        }

        if transaction
            .query_opt(
                "SELECT 1 FROM accounts WHERE learner_id = $1::text::uuid",
                &[&learner_id.as_str()],
            )
            .await
            .map_err(internal)?
            .is_some()
        {
            transaction.rollback().await.map_err(internal)?;
            return Ok(ConvertResult::AlreadyRegistered);
        }

        let account_id = account.id.as_str().to_owned();
        let account_learner = account.learner_id.as_str().to_owned();
        let inserted = transaction
            .execute(
                "INSERT INTO accounts (
                    id, learner_id, email_normalized, email_display, password_hash,
                    status, created_at, updated_at
                 ) VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5, 'active',
                           $6::text::timestamptz, $6::text::timestamptz)
                 ON CONFLICT (email_normalized) DO NOTHING",
                &[
                    &account_id,
                    &account_learner,
                    &account.email_normalized,
                    &account.email_display,
                    &account.password_hash,
                    &account.created_at,
                ],
            )
            .await
            .map_err(internal)?;

        if inserted == 0 {
            transaction.rollback().await.map_err(internal)?;
            return Ok(ConvertResult::EmailConflict);
        }

        transaction
            .execute(
                "INSERT INTO account_roles (account_id, role, granted_by)
                 VALUES ($1::text::uuid, 'learner', 'guest_conversion')",
                &[&account.id.as_str()],
            )
            .await
            .map_err(internal)?;

        let linked = transaction
            .execute(
                "UPDATE auth_sessions
                    SET account_id = $2::text::uuid, is_guest = false
                  WHERE id = $1::text::uuid AND learner_id = $3::text::uuid
                    AND is_guest AND revoked_at IS NULL",
                &[
                    &session_id.as_str(),
                    &account.id.as_str(),
                    &learner_id.as_str(),
                ],
            )
            .await
            .map_err(internal)?;
        if linked != 1 {
            transaction.rollback().await.map_err(internal)?;
            return Ok(ConvertResult::AlreadyRegistered);
        }

        transaction
            .execute(
                "INSERT INTO auth_operations (
                    learner_id, idempotency_key, operation, result, created_at
                 ) VALUES ($1::text::uuid, $2, 'guest_conversion', $3, $4::text::timestamptz)",
                &[
                    &learner_id.as_str(),
                    &idempotency_key,
                    &serde_json::json!({
                        "account_id": account.id.as_str(),
                        "learner_id": learner_id.as_str(),
                        "email": account.email_display,
                    }),
                    &now,
                ],
            )
            .await
            .map_err(internal)?;

        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;

        Ok(ConvertResult::Converted(AccountRecord {
            id: account.id.clone(),
            learner_id: learner_id.clone(),
            email_normalized: account.email_normalized.clone(),
            email_display: account.email_display.clone(),
            password_hash: account.password_hash.clone(),
            status: AccountStatus::Active,
            email_verified_at: None,
            last_signed_in_at: None,
            created_at: account.created_at.clone(),
        }))
    }

    async fn create_reset_token(
        &self,
        token: &NewResetToken,
        audit: &AuditEvent,
    ) -> AuthStoreResult<()> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;
        transaction
            .execute(
                "INSERT INTO password_reset_tokens (
                    id, account_id, token_hash, created_at, expires_at
                 ) VALUES ($1::text::uuid, $2::text::uuid, $3,
                           $4::text::timestamptz, $5::text::timestamptz)",
                &[
                    &token.id.as_str(),
                    &token.account_id.as_str(),
                    &token.token_hash,
                    &token.created_at,
                    &token.expires_at,
                ],
            )
            .await
            .map_err(internal)?;
        insert_audit(&transaction, audit).await?;
        transaction.commit().await.map_err(internal)?;
        Ok(())
    }

    async fn consume_reset_and_set_password(
        &self,
        token_hash: &str,
        new_password_hash: &str,
        now: &str,
    ) -> AuthStoreResult<Option<ConsumedResetToken>> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(internal)?;

        let row = transaction
            .query_opt(
                "SELECT id::text AS id, account_id::text AS account_id
                   FROM password_reset_tokens
                  WHERE token_hash = $1
                    AND used_at IS NULL
                    AND expires_at > $2::text::timestamptz
                  FOR UPDATE",
                &[&token_hash, &now],
            )
            .await
            .map_err(internal)?;

        let Some(row) = row else {
            transaction.rollback().await.map_err(internal)?;
            return Ok(None);
        };

        let token_id: String = row.get("id");
        let account_id = parse_id(&row, "account_id")?;

        transaction
            .execute(
                "UPDATE password_reset_tokens SET used_at = $2::text::timestamptz
                  WHERE id = $1::text::uuid",
                &[&token_id, &now],
            )
            .await
            .map_err(internal)?;

        let learner_row = transaction
            .query_one(
                "UPDATE accounts SET password_hash = $2
                  WHERE id = $1::text::uuid
                  RETURNING learner_id::text AS learner_id",
                &[&account_id.as_str(), &new_password_hash],
            )
            .await
            .map_err(internal)?;
        let learner_id = parse_id(&learner_row, "learner_id")?;

        transaction
            .execute(
                "UPDATE auth_sessions
                    SET revoked_at = $2::text::timestamptz, revoked_reason = 'password reset'
                  WHERE learner_id = $1::text::uuid AND revoked_at IS NULL",
                &[&learner_id.as_str(), &now],
            )
            .await
            .map_err(internal)?;

        transaction.commit().await.map_err(internal)?;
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
        let client = self.client().await?;
        let window_start = now_epoch_seconds - now_epoch_seconds.rem_euclid(window_seconds);

        // Bound table growth without touching rows still inside a window.
        let _ = client
            .execute(
                "DELETE FROM auth_rate_limits WHERE updated_at < now() - interval '1 day'",
                &[],
            )
            .await;

        let row = client
            .query_one(
                "INSERT INTO auth_rate_limits (
                    scope, key_hash, window_started_at, attempt_count, updated_at
                 ) VALUES ($1, $2, to_timestamp($3), 1, now())
                 ON CONFLICT (scope, key_hash, window_started_at)
                 DO UPDATE SET attempt_count = auth_rate_limits.attempt_count + 1,
                               updated_at = now()
                 RETURNING attempt_count",
                &[&scope, &key_hash, &(window_start as f64)],
            )
            .await
            .map_err(internal)?;
        let count: i32 = row.get("attempt_count");
        if count as u32 > limit {
            Ok(RateLimitDecision::Denied {
                retry_after_seconds: (window_start + window_seconds - now_epoch_seconds).max(1),
            })
        } else {
            Ok(RateLimitDecision::Allowed)
        }
    }

    async fn record_audit(&self, audit: &AuditEvent) -> AuthStoreResult<()> {
        let client = self.client().await?;
        insert_audit(&client, audit).await
    }
}

async fn insert_session(
    transaction: &Transaction<'_>,
    session: &NewSession,
) -> AuthStoreResult<()> {
    transaction
        .execute(
            "INSERT INTO auth_sessions (
                id, learner_id, account_id, is_guest, token_hash, created_at,
                last_seen_at, idle_expires_at, absolute_expires_at
             ) VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, $4, $5,
                       $6::text::timestamptz, $7::text::timestamptz,
                       $8::text::timestamptz, $9::text::timestamptz)",
            &[
                &session.id.as_str(),
                &session.learner_id.as_str(),
                &session.account_id.as_ref().map(EntityId::as_str),
                &session.is_guest,
                &session.token_hash,
                &session.created_at,
                &session.last_seen_at,
                &session.idle_expires_at,
                &session.absolute_expires_at,
            ],
        )
        .await
        .map_err(internal)?;
    Ok(())
}

fn parse_entity_id(value: &str) -> AuthStoreResult<EntityId> {
    EntityId::parse(value.to_owned())
        .map_err(|error| AuthStoreError::Internal(format!("stored id is invalid: {error}")))
}
