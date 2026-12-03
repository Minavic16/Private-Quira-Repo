//! Live PostgreSQL contract test for authentication.
//!
//! Runs only when `TEST_DATABASE_URL` points at a disposable database. The test
//! applies forward migrations and leaves audit/session history behind, so the
//! database must be disposable.

use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use quira_api::{
    auth::{
        AuthConfig, AuthError, AuthRole, AuthService, FixedClock, ResetTokenSender, hash_token,
    },
    db,
    domain::ids::EntityId,
    repository::PostgresAuthRepository,
};
use tokio_postgres::error::SqlState;

#[derive(Default)]
struct Capture {
    token: std::sync::Mutex<Option<String>>,
}

#[async_trait]
impl ResetTokenSender for Capture {
    async fn send_reset_token(
        &self,
        _email: &str,
        token: &str,
        _expires_at: &str,
    ) -> Result<(), String> {
        *self.token.lock().expect("capture reset") = Some(token.to_owned());
        Ok(())
    }
}

fn id() -> String {
    EntityId::generate().into_string()
}

async fn database_url() -> Option<String> {
    match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => Some(url),
        Err(_) => {
            assert_ne!(
                std::env::var("QUIRA_REQUIRE_DATABASE_TESTS").as_deref(),
                Ok("1"),
                "TEST_DATABASE_URL is required when QUIRA_REQUIRE_DATABASE_TESTS=1; \
                 a skipped database test is not verification"
            );
            eprintln!(
                "skipping PostgreSQL auth test: TEST_DATABASE_URL is not set; \
                 point it at a disposable database to run it"
            );
            None
        }
    }
}

#[tokio::test]
async fn postgres_authentication_flow_and_constraints() {
    let Some(database_url) = database_url().await else {
        return;
    };
    let pool = db::connect(&database_url, 2)
        .await
        .expect("disposable test database must be reachable");
    let migrations = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    db::run_migrations(&pool, &migrations)
        .await
        .expect("migrations apply");
    let client = pool.get().await.expect("test client");
    // Isolate this run from rate-limit windows left by earlier runs against
    // the same disposable database. The production limiter itself is still
    // exercised: all calls in this run share one client identity.
    let client_ip = format!("test-{}", id());

    let capture = Arc::new(Capture::default());
    let repository = Arc::new(PostgresAuthRepository::new(pool.clone()));
    let auth = AuthService::new(
        repository.clone(),
        AuthConfig::for_tests(),
        capture.clone(),
        Arc::new(FixedClock::new(1_790_000_000)),
    )
    .expect("auth service");

    // Guest creation persists a canonical learner and only a token hash.
    let guest = auth
        .create_guest(Some("Synthetic Guest".to_owned()), Some(client_ip.as_str()))
        .await
        .expect("guest");
    assert!(guest.guest);
    let stored: String = client
        .query_one(
            "SELECT token_hash FROM auth_sessions WHERE id = $1::text::uuid",
            &[&guest.session_id],
        )
        .await
        .expect("stored session")
        .get(0);
    assert_eq!(stored, hash_token(&guest.token));
    assert_ne!(stored, guest.token);
    assert_eq!(stored.len(), 64);

    let learner: String = client
        .query_one(
            "SELECT id::text FROM learner_profiles WHERE id = $1::text::uuid",
            &[&guest.learner_id],
        )
        .await
        .expect("learner profile")
        .get(0);
    assert_eq!(learner, guest.learner_id);

    // A plaintext token can never be stored.
    let plaintext_error = client
        .execute(
            "INSERT INTO auth_sessions (
                id, learner_id, is_guest, token_hash, created_at, last_seen_at,
                idle_expires_at, absolute_expires_at
             ) VALUES ($1::text::uuid, $2::text::uuid, true, 'not-a-hash',
                       now(), now(), now() + interval '1 day', now() + interval '2 days')",
            &[&id(), &guest.learner_id],
        )
        .await
        .expect_err("plaintext token hash must violate the check");
    assert_eq!(plaintext_error.code(), Some(&SqlState::CHECK_VIOLATION));

    let identity = auth
        .authenticate(&guest.token)
        .await
        .expect("authenticated guest");
    assert_eq!(identity.learner_id.as_str(), guest.learner_id);
    assert!(identity.guest);
    assert!(identity.has_role(AuthRole::Learner));

    // Guest conversion preserves the learner id and is idempotent.
    let email = format!("synthetic-{}@example.com", id());
    let converted = auth
        .convert_guest(
            &identity,
            &email,
            "correct horse battery",
            "convert-request-postgres-1",
        )
        .await
        .expect("conversion");
    assert_eq!(converted.learner_id, guest.learner_id);
    let retried = auth
        .convert_guest(
            &identity,
            &email,
            "correct horse battery",
            "convert-request-postgres-1",
        )
        .await
        .expect("idempotent retry");
    assert_eq!(retried.account_id, converted.account_id);

    let account_count: i64 = client
        .query_one(
            "SELECT count(*) FROM accounts WHERE learner_id = $1::text::uuid",
            &[&guest.learner_id],
        )
        .await
        .expect("account count")
        .get(0);
    assert_eq!(account_count, 1);

    // A different guest cannot claim the same email.
    let other = auth
        .create_guest(None, Some(client_ip.as_str()))
        .await
        .expect("second guest");
    let other_identity = auth.authenticate(&other.token).await.expect("identity");
    let conflict = auth
        .convert_guest(
            &other_identity,
            &email,
            "correct horse battery",
            "convert-request-postgres-2",
        )
        .await;
    assert!(matches!(conflict, Err(AuthError::Conflict(_))));

    // Sign-in uses the same generic failure and creates an independent session.
    assert!(matches!(
        auth.sign_in(&email, "wrong password value", Some(client_ip.as_str()))
            .await,
        Err(AuthError::InvalidCredentials)
    ));
    let signed_in = auth
        .sign_in(&email, "correct horse battery", Some(client_ip.as_str()))
        .await
        .expect("sign in");
    assert!(!signed_in.guest);
    assert_eq!(signed_in.learner_id, guest.learner_id);

    // Reset tokens are single-use, hashed at rest and revoke every session.
    auth.forgot_password(&email, Some(client_ip.as_str()))
        .await
        .expect("forgot");
    let reset_token = capture
        .token
        .lock()
        .expect("capture")
        .clone()
        .expect("reset token");
    let reset_hash: String = client
        .query_one(
            "SELECT token_hash FROM password_reset_tokens WHERE account_id = $1::text::uuid
             ORDER BY created_at DESC LIMIT 1",
            &[&converted.account_id],
        )
        .await
        .expect("stored reset")
        .get(0);
    assert_eq!(reset_hash, hash_token(&reset_token));
    assert_ne!(reset_hash, reset_token);

    auth.reset_password(
        &reset_token,
        "another correct battery",
        Some(client_ip.as_str()),
    )
    .await
    .expect("reset");
    assert!(matches!(
        auth.authenticate(&signed_in.token).await,
        Err(AuthError::Unauthenticated)
    ));
    assert!(matches!(
        auth.reset_password(
            &reset_token,
            "third correct battery",
            Some(client_ip.as_str())
        )
        .await,
        Err(AuthError::InvalidResetToken)
    ));

    // Sessions are immutable history: no deletes, no rewritten revocation.
    let delete_error = client
        .execute(
            "DELETE FROM auth_sessions WHERE id = $1::text::uuid",
            &[&signed_in.session_id],
        )
        .await
        .expect_err("session delete must be rejected");
    assert_eq!(delete_error.code(), Some(&SqlState::RESTRICT_VIOLATION));

    // Audit records never contain the raw token or reset token.
    let audit_rows = client
        .query(
            "SELECT action, summary, details::text FROM audit_events
              WHERE action LIKE 'auth.%' ORDER BY occurred_at DESC LIMIT 50",
            &[],
        )
        .await
        .expect("audit rows");
    assert!(!audit_rows.is_empty());
    for row in audit_rows {
        let action: String = row.get(0);
        let summary: String = row.get(1);
        let details: String = row.get(2);
        assert!(!summary.contains(&guest.token));
        assert!(!details.contains(&guest.token));
        assert!(!details.contains(&reset_token));
        assert!(action.starts_with("auth."));
    }
}
