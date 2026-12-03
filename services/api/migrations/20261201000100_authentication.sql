-- Forward-only authentication and identity schema (D-020 / ADR 0016).
--
-- Learner ids remain the canonical identity. An account is an optional
-- credential/recovery record linked one-to-one with a learner profile. Session
-- and reset secrets are stored only as SHA-256 hashes; no plaintext token
-- column exists.

CREATE OR REPLACE FUNCTION quira_guard_auth_session_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.id <> OLD.id
       OR NEW.learner_id <> OLD.learner_id
       OR NEW.token_hash <> OLD.token_hash
       OR NEW.created_at <> OLD.created_at
       OR NEW.absolute_expires_at <> OLD.absolute_expires_at THEN
        RAISE EXCEPTION 'auth session identity and token hash are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;

    IF OLD.revoked_at IS NOT NULL
       AND (NEW.revoked_at IS DISTINCT FROM OLD.revoked_at
            OR NEW.revoked_reason IS DISTINCT FROM OLD.revoked_reason) THEN
        RAISE EXCEPTION 'an auth session revocation cannot be rewritten'
            USING ERRCODE = 'restrict_violation';
    END IF;

    IF OLD.account_id IS NOT NULL
       AND NEW.account_id IS DISTINCT FROM OLD.account_id THEN
        RAISE EXCEPTION 'a session account link cannot be rewritten'
            USING ERRCODE = 'restrict_violation';
    END IF;

    -- Guest conversion may promote a session once. Registered sessions can
    -- never become guest sessions, and the reverse is only legal alongside an
    -- account link created by the conversion transaction.
    IF OLD.is_guest AND NOT NEW.is_guest THEN
        IF NEW.account_id IS NULL THEN
            RAISE EXCEPTION 'guest conversion must link the session to an account'
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF NEW.is_guest <> OLD.is_guest THEN
        RAISE EXCEPTION 'an auth session cannot be demoted to guest'
            USING ERRCODE = 'restrict_violation';
    END IF;

    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_reject_auth_session_delete()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'auth sessions are retained for audit and cannot be deleted'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE OR REPLACE FUNCTION quira_guard_password_reset_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.id <> OLD.id
       OR NEW.account_id <> OLD.account_id
       OR NEW.token_hash <> OLD.token_hash
       OR NEW.created_at <> OLD.created_at
       OR NEW.expires_at <> OLD.expires_at THEN
        RAISE EXCEPTION 'password reset token identity and hash are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;

    IF OLD.used_at IS NOT NULL
       AND NEW.used_at IS DISTINCT FROM OLD.used_at THEN
        RAISE EXCEPTION 'a password reset token can be used only once'
            USING ERRCODE = 'restrict_violation';
    END IF;

    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_reject_password_reset_delete()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'password reset tokens are retained for audit and cannot be deleted'
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE OR REPLACE FUNCTION quira_reject_auth_operation_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'auth idempotency records are append-only'
        USING ERRCODE = 'restrict_violation';
END;
$$;

-- ---------------------------------------------------------------------------
-- Accounts and roles.
-- ---------------------------------------------------------------------------

CREATE TABLE accounts (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL UNIQUE
        REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    email_normalized text NOT NULL UNIQUE
        CHECK (length(btrim(email_normalized)) BETWEEN 3 AND 254)
        CHECK (email_normalized = lower(btrim(email_normalized)))
        CHECK (position('@' IN email_normalized) > 1),
    email_display text NOT NULL
        CHECK (length(btrim(email_display)) BETWEEN 3 AND 254),
    password_hash text NOT NULL
        CHECK (password_hash LIKE '$argon2id$%'),
    status text NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'suspended', 'closed')),
    email_verified_at timestamptz,
    last_signed_in_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TRIGGER accounts_set_updated_at
BEFORE UPDATE ON accounts
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE account_roles (
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    role text NOT NULL CHECK (role IN (
        'learner', 'content_author', 'reviewer', 'administrator'
    )),
    granted_at timestamptz NOT NULL DEFAULT now(),
    granted_by text NOT NULL CHECK (length(btrim(granted_by)) BETWEEN 1 AND 200),
    PRIMARY KEY (account_id, role)
);

CREATE TABLE external_identities (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    provider text NOT NULL CHECK (length(btrim(provider)) BETWEEN 1 AND 120),
    provider_subject text NOT NULL
        CHECK (length(btrim(provider_subject)) BETWEEN 1 AND 512),
    email_at_provider text,
    created_at timestamptz NOT NULL DEFAULT now(),
    last_seen_at timestamptz,
    UNIQUE (provider, provider_subject),
    UNIQUE (learner_id, provider)
);

-- ---------------------------------------------------------------------------
-- Sessions. The opaque bearer token is never stored.
-- ---------------------------------------------------------------------------

CREATE TABLE auth_sessions (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    account_id uuid REFERENCES accounts(id) ON DELETE RESTRICT,
    is_guest boolean NOT NULL,
    token_hash text NOT NULL UNIQUE
        CHECK (token_hash ~ '^[0-9a-f]{64}$'),
    created_at timestamptz NOT NULL,
    last_seen_at timestamptz NOT NULL,
    idle_expires_at timestamptz NOT NULL,
    absolute_expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    revoked_reason text,
    CHECK (idle_expires_at > created_at),
    CHECK (absolute_expires_at > created_at),
    CHECK (idle_expires_at <= absolute_expires_at),
    CHECK ((is_guest AND account_id IS NULL) OR (NOT is_guest AND account_id IS NOT NULL)),
    CHECK (revoked_at IS NULL OR length(btrim(revoked_reason)) > 0)
);

CREATE INDEX auth_sessions_learner_idx
    ON auth_sessions (learner_id, created_at DESC);
CREATE INDEX auth_sessions_active_idx
    ON auth_sessions (idle_expires_at, absolute_expires_at)
    WHERE revoked_at IS NULL;

CREATE TRIGGER auth_sessions_guard_mutation
BEFORE UPDATE ON auth_sessions
FOR EACH ROW EXECUTE FUNCTION quira_guard_auth_session_mutation();

CREATE TRIGGER auth_sessions_reject_delete
BEFORE DELETE ON auth_sessions
FOR EACH ROW EXECUTE FUNCTION quira_reject_auth_session_delete();

-- ---------------------------------------------------------------------------
-- Single-use password reset tokens.
-- ---------------------------------------------------------------------------

CREATE TABLE password_reset_tokens (
    id uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts(id) ON DELETE RESTRICT,
    token_hash text NOT NULL UNIQUE
        CHECK (token_hash ~ '^[0-9a-f]{64}$'),
    created_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL,
    used_at timestamptz,
    CHECK (expires_at > created_at)
);

CREATE INDEX password_reset_tokens_account_idx
    ON password_reset_tokens (account_id, created_at DESC);
CREATE INDEX password_reset_tokens_unused_idx
    ON password_reset_tokens (expires_at)
    WHERE used_at IS NULL;

CREATE TRIGGER password_reset_tokens_guard_mutation
BEFORE UPDATE ON password_reset_tokens
FOR EACH ROW EXECUTE FUNCTION quira_guard_password_reset_mutation();

CREATE TRIGGER password_reset_tokens_reject_delete
BEFORE DELETE ON password_reset_tokens
FOR EACH ROW EXECUTE FUNCTION quira_reject_password_reset_delete();

-- ---------------------------------------------------------------------------
-- Idempotency for guest conversion and ephemeral rate-limit accounting.
-- Rate-limit keys are hashes, never raw email addresses or IP addresses.
-- ---------------------------------------------------------------------------

CREATE TABLE auth_operations (
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    idempotency_key text NOT NULL
        CHECK (length(btrim(idempotency_key)) BETWEEN 8 AND 200),
    operation text NOT NULL CHECK (length(btrim(operation)) BETWEEN 1 AND 80),
    result jsonb NOT NULL CHECK (jsonb_typeof(result) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (learner_id, idempotency_key)
);

CREATE TRIGGER auth_operations_reject_mutation
BEFORE UPDATE OR DELETE ON auth_operations
FOR EACH ROW EXECUTE FUNCTION quira_reject_auth_operation_mutation();

CREATE TABLE auth_rate_limits (
    scope text NOT NULL CHECK (length(btrim(scope)) BETWEEN 1 AND 80),
    key_hash text NOT NULL CHECK (key_hash ~ '^[0-9a-f]{64}$'),
    window_started_at timestamptz NOT NULL,
    attempt_count integer NOT NULL CHECK (attempt_count >= 0),
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (scope, key_hash, window_started_at)
);

CREATE INDEX auth_rate_limits_updated_idx
    ON auth_rate_limits (updated_at);

INSERT INTO app_metadata (key, value)
VALUES ('schema_stage', 'native_authentication')
ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value;
