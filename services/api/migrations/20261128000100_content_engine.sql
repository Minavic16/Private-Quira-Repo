-- Content Engine persistence.
--
-- This is a forward-only migration. It adds package versions, scope links,
-- dependencies, validation records, immutable asset metadata, controlled
-- releases and delivery manifests. Historical migrations are not edited.
--
-- Rules enforced here as well as in Rust:
--   * package versions follow draft -> validated -> approved -> published ->
--     deprecated and cannot skip states;
--   * approved/published/deprecated payloads are immutable;
--   * published assets are immutable; replacement uses a new asset id;
--   * validation records, delivery manifests and lifecycle events are
--     append-only;
--   * a release may only point at a published package version and its exact
--     content hash.

-- ---------------------------------------------------------------------------
-- Lifecycle guards.
-- ---------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION quira_guard_content_package_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF NEW.package_id <> OLD.package_id
       OR NEW.package_version <> OLD.package_version THEN
        RAISE EXCEPTION 'content package identity cannot change'
            USING ERRCODE = 'restrict_violation';
    END IF;

    IF OLD.status IN ('approved', 'published', 'deprecated') THEN
        IF NEW.schema_version IS DISTINCT FROM OLD.schema_version
           OR NEW.package_kind IS DISTINCT FROM OLD.package_kind
           OR NEW.title IS DISTINCT FROM OLD.title
           OR NEW.description IS DISTINCT FROM OLD.description
           OR NEW.exam_context IS DISTINCT FROM OLD.exam_context
           OR NEW.locale IS DISTINCT FROM OLD.locale
           OR NEW.license_identifier IS DISTINCT FROM OLD.license_identifier
           OR NEW.license_note IS DISTINCT FROM OLD.license_note
           OR NEW.content_hash IS DISTINCT FROM OLD.content_hash
           OR NEW.canonical_payload IS DISTINCT FROM OLD.canonical_payload
           OR NEW.source_revision IS DISTINCT FROM OLD.source_revision
           OR NEW.created_by IS DISTINCT FROM OLD.created_by
           OR NEW.created_at IS DISTINCT FROM OLD.created_at THEN
            RAISE EXCEPTION 'approved or published content package payload is immutable'
                USING ERRCODE = 'restrict_violation';
        END IF;
    END IF;

    IF NEW.status <> OLD.status THEN
        IF NOT (
            (OLD.status = 'draft' AND NEW.status = 'validated')
            OR (OLD.status = 'validated' AND NEW.status = 'approved')
            OR (OLD.status = 'validated' AND NEW.status = 'draft')
            OR (OLD.status = 'approved' AND NEW.status = 'published')
            OR (OLD.status = 'published' AND NEW.status = 'deprecated')
        ) THEN
            RAISE EXCEPTION 'illegal content package transition from % to %',
                OLD.status, NEW.status
                USING ERRCODE = 'restrict_violation';
        END IF;
    END IF;

    IF NEW.status = 'validated' AND NEW.validated_at IS NULL THEN
        RAISE EXCEPTION 'a validated package requires validated_at'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status = 'approved'
       AND (NEW.validated_at IS NULL OR NEW.approved_at IS NULL
            OR NEW.approved_by IS NULL) THEN
        RAISE EXCEPTION 'an approved package requires validation and approval metadata'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status = 'published'
       AND (NEW.approved_at IS NULL OR NEW.published_at IS NULL
            OR NEW.published_by IS NULL) THEN
        RAISE EXCEPTION 'a published package requires approval and publication metadata'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.status = 'deprecated'
       AND (NEW.published_at IS NULL OR NEW.deprecated_at IS NULL
            OR NEW.deprecated_by IS NULL OR NEW.deprecation_reason IS NULL) THEN
        RAISE EXCEPTION 'a deprecated package requires publication and deprecation metadata'
            USING ERRCODE = 'check_violation';
    END IF;

    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_guard_content_child()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_package_id uuid;
    v_package_version text;
    v_status text;
BEGIN
    IF TG_OP = 'DELETE' THEN
        v_package_id := OLD.package_id;
        v_package_version := OLD.package_version;
    ELSE
        v_package_id := NEW.package_id;
        v_package_version := NEW.package_version;
    END IF;

    SELECT status INTO v_status
      FROM content_package_versions
     WHERE package_id = v_package_id
       AND package_version = v_package_version;

    IF v_status IS NULL THEN
        RAISE EXCEPTION 'content package %@% does not exist', v_package_id, v_package_version
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    IF v_status <> 'draft' THEN
        RAISE EXCEPTION 'content package %@% is % and its children are immutable',
            v_package_id, v_package_version, v_status
            USING ERRCODE = 'restrict_violation';
    END IF;

    IF TG_OP = 'DELETE' THEN
        RETURN OLD;
    END IF;
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_reject_content_package_delete()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status <> 'draft' THEN
        RAISE EXCEPTION 'only draft content packages may be deleted'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN OLD;
END;
$$;

CREATE OR REPLACE FUNCTION quira_guard_content_release_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status <> 'active' THEN
        RAISE EXCEPTION 'only an active release may be superseded'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF NEW.status NOT IN ('superseded', 'rolled_back') THEN
        RAISE EXCEPTION 'a release may only become superseded or rolled_back'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF NEW.id <> OLD.id
       OR NEW.channel <> OLD.channel
       OR NEW.scope_key <> OLD.scope_key
       OR NEW.package_id <> OLD.package_id
       OR NEW.package_version <> OLD.package_version
       OR NEW.content_hash <> OLD.content_hash
       OR NEW.actor_id <> OLD.actor_id
       OR NEW.created_at <> OLD.created_at THEN
        RAISE EXCEPTION 'release identity and content cannot change'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_content_release()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_status text;
    v_hash text;
BEGIN
    SELECT status, content_hash INTO v_status, v_hash
      FROM content_package_versions
     WHERE package_id = NEW.package_id
       AND package_version = NEW.package_version;

    IF v_status IS NULL THEN
        RAISE EXCEPTION 'release package %@% does not exist',
            NEW.package_id, NEW.package_version
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    IF v_status <> 'published' THEN
        RAISE EXCEPTION 'release package %@% is %, not published',
            NEW.package_id, NEW.package_version, v_status
            USING ERRCODE = 'check_violation';
    END IF;
    IF v_hash <> NEW.content_hash THEN
        RAISE EXCEPTION 'release content hash does not match the published package'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_content_release_package()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    v_status text;
    v_hash text;
BEGIN
    SELECT status, content_hash INTO v_status, v_hash
      FROM content_package_versions
     WHERE package_id = NEW.package_id
       AND package_version = NEW.package_version;

    IF v_status IS NULL THEN
        RAISE EXCEPTION 'release dependency %@% does not exist',
            NEW.package_id, NEW.package_version
            USING ERRCODE = 'foreign_key_violation';
    END IF;
    IF v_status <> 'published' THEN
        RAISE EXCEPTION 'release dependency %@% is %, not published',
            NEW.package_id, NEW.package_version, v_status
            USING ERRCODE = 'check_violation';
    END IF;
    IF v_hash <> NEW.content_hash THEN
        RAISE EXCEPTION 'release dependency hash does not match the published package'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

-- ---------------------------------------------------------------------------
-- Package versions and scope.
-- ---------------------------------------------------------------------------

CREATE TABLE content_package_versions (
    package_id uuid NOT NULL,
    package_version text NOT NULL
        CHECK (package_version ~ '^[0-9]+\.[0-9]+\.[0-9]+$'),
    schema_version text NOT NULL CHECK (length(btrim(schema_version)) BETWEEN 1 AND 120),
    package_kind text NOT NULL CHECK (package_kind IN (
        'topic_metadata', 'objective_set', 'lesson', 'assessment',
        'remediation', 'asset_manifest'
    )),
    title text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 240),
    description text NOT NULL CHECK (length(btrim(description)) BETWEEN 1 AND 4000),
    exam_context text NOT NULL CHECK (length(btrim(exam_context)) BETWEEN 1 AND 160),
    locale text NOT NULL CHECK (length(btrim(locale)) BETWEEN 2 AND 35),
    license_identifier text NOT NULL CHECK (length(btrim(license_identifier)) BETWEEN 1 AND 160),
    license_note text NOT NULL CHECK (length(btrim(license_note)) BETWEEN 1 AND 1000),
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    canonical_payload jsonb NOT NULL
        CHECK (jsonb_typeof(canonical_payload) = 'object'),
    status text NOT NULL DEFAULT 'draft' CHECK (status IN (
        'draft', 'validated', 'approved', 'published', 'deprecated'
    )),
    source_revision text,
    created_by text NOT NULL CHECK (length(btrim(created_by)) BETWEEN 1 AND 200),
    created_at timestamptz NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now(),
    validated_at timestamptz,
    approved_at timestamptz,
    approved_by text,
    published_at timestamptz,
    published_by text,
    deprecated_at timestamptz,
    deprecated_by text,
    deprecation_reason text,
    PRIMARY KEY (package_id, package_version),
    CHECK (approved_by IS NULL OR length(btrim(approved_by)) > 0),
    CHECK (published_by IS NULL OR length(btrim(published_by)) > 0),
    CHECK (deprecated_by IS NULL OR length(btrim(deprecated_by)) > 0),
    CHECK (deprecation_reason IS NULL OR length(btrim(deprecation_reason)) > 0),
    CHECK (status <> 'validated' OR validated_at IS NOT NULL),
    CHECK (status <> 'approved' OR (
        validated_at IS NOT NULL AND approved_at IS NOT NULL
        AND approved_by IS NOT NULL
    )),
    CHECK (status <> 'published' OR (
        approved_at IS NOT NULL AND published_at IS NOT NULL
        AND published_by IS NOT NULL
    )),
    CHECK (status <> 'deprecated' OR (
        published_at IS NOT NULL AND deprecated_at IS NOT NULL
        AND deprecated_by IS NOT NULL AND deprecation_reason IS NOT NULL
    ))
);

CREATE INDEX content_package_versions_status_idx
    ON content_package_versions (status, package_kind, package_id);
CREATE INDEX content_package_versions_hash_idx
    ON content_package_versions (content_hash);

CREATE TRIGGER content_package_versions_guard_mutation
BEFORE UPDATE ON content_package_versions
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_package_mutation();

CREATE TRIGGER content_package_versions_reject_delete
BEFORE DELETE ON content_package_versions
FOR EACH ROW EXECUTE FUNCTION quira_reject_content_package_delete();

CREATE TABLE content_package_subjects (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    subject_id uuid NOT NULL REFERENCES subjects(id) ON DELETE RESTRICT,
    PRIMARY KEY (package_id, package_version, subject_id),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE TABLE content_package_topics (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    topic_id uuid NOT NULL REFERENCES topics(id) ON DELETE RESTRICT,
    PRIMARY KEY (package_id, package_version, topic_id),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE TABLE content_package_objectives (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    PRIMARY KEY (package_id, package_version, objective_id),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE TABLE content_package_dependencies (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    dependency_kind text NOT NULL CHECK (dependency_kind IN (
        'package', 'subject', 'topic', 'objective', 'question_version',
        'asset', 'schema'
    )),
    dependency_id text NOT NULL CHECK (length(btrim(dependency_id)) BETWEEN 1 AND 240),
    dependency_version text NOT NULL DEFAULT '',
    required boolean NOT NULL DEFAULT true,
    PRIMARY KEY (
        package_id, package_version, dependency_kind, dependency_id, dependency_version
    ),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE INDEX content_package_dependencies_target_idx
    ON content_package_dependencies (dependency_kind, dependency_id, dependency_version);

CREATE TABLE content_package_questions (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    local_id text NOT NULL CHECK (length(btrim(local_id)) BETWEEN 1 AND 160),
    question_version_id uuid REFERENCES question_versions(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    PRIMARY KEY (package_id, package_version, local_id),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE INDEX content_package_questions_version_idx
    ON content_package_questions (question_version_id)
    WHERE question_version_id IS NOT NULL;

CREATE TABLE content_assets (
    asset_id text PRIMARY KEY CHECK (length(btrim(asset_id)) BETWEEN 1 AND 160),
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    media_type text NOT NULL CHECK (length(btrim(media_type)) BETWEEN 1 AND 160),
    byte_size bigint NOT NULL CHECK (byte_size > 0),
    width integer CHECK (width IS NULL OR width > 0),
    height integer CHECK (height IS NULL OR height > 0),
    duration_seconds integer CHECK (duration_seconds IS NULL OR duration_seconds > 0),
    alt_text text,
    transcript text,
    license_note text NOT NULL CHECK (length(btrim(license_note)) BETWEEN 1 AND 1000),
    source_id uuid NOT NULL REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    storage_key text NOT NULL CHECK (length(btrim(storage_key)) BETWEEN 1 AND 500),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (asset_id, content_hash)
);

CREATE TABLE content_package_assets (
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    asset_id text NOT NULL,
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    PRIMARY KEY (package_id, package_version, asset_id),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT,
    FOREIGN KEY (asset_id, content_hash)
        REFERENCES content_assets(asset_id, content_hash) ON DELETE RESTRICT
);

CREATE TABLE content_package_validations (
    id uuid PRIMARY KEY,
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    validator_version text NOT NULL CHECK (length(btrim(validator_version)) BETWEEN 1 AND 120),
    valid boolean NOT NULL,
    report jsonb NOT NULL CHECK (jsonb_typeof(report) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE INDEX content_package_validations_package_idx
    ON content_package_validations (package_id, package_version, created_at DESC);

-- ---------------------------------------------------------------------------
-- Controlled releases and delivery manifests.
-- ---------------------------------------------------------------------------

CREATE TABLE content_releases (
    id uuid PRIMARY KEY,
    channel text NOT NULL CHECK (length(btrim(channel)) BETWEEN 1 AND 80),
    scope_key text NOT NULL CHECK (length(btrim(scope_key)) BETWEEN 1 AND 1000),
    subject_id uuid REFERENCES subjects(id) ON DELETE RESTRICT,
    topic_id uuid REFERENCES topics(id) ON DELETE RESTRICT,
    objective_id uuid REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    locale text NOT NULL CHECK (length(btrim(locale)) BETWEEN 2 AND 35),
    schema_version text NOT NULL CHECK (length(btrim(schema_version)) BETWEEN 1 AND 120),
    platform text,
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    git_revision text,
    reason text NOT NULL CHECK (length(btrim(reason)) BETWEEN 1 AND 1000),
    actor_id text NOT NULL CHECK (length(btrim(actor_id)) BETWEEN 1 AND 200),
    status text NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'superseded', 'rolled_back')),
    created_at timestamptz NOT NULL,
    superseded_at timestamptz,
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT,
    CHECK (status = 'active' OR superseded_at IS NOT NULL)
);

CREATE UNIQUE INDEX content_releases_active_unique
    ON content_releases (channel, scope_key)
    WHERE status = 'active';
CREATE INDEX content_releases_package_idx
    ON content_releases (package_id, package_version, created_at DESC);

CREATE TRIGGER content_releases_validate
BEFORE INSERT ON content_releases
FOR EACH ROW EXECUTE FUNCTION quira_validate_content_release();

CREATE TRIGGER content_releases_guard_mutation
BEFORE UPDATE ON content_releases
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_release_mutation();

CREATE TABLE content_release_packages (
    release_id uuid NOT NULL REFERENCES content_releases(id) ON DELETE RESTRICT,
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    role text NOT NULL CHECK (role IN ('primary', 'dependency')),
    PRIMARY KEY (release_id, package_id, package_version),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE TRIGGER content_release_packages_validate
BEFORE INSERT ON content_release_packages
FOR EACH ROW EXECUTE FUNCTION quira_validate_content_release_package();

CREATE TABLE content_delivery_manifests (
    id uuid PRIMARY KEY,
    release_id uuid NOT NULL UNIQUE REFERENCES content_releases(id) ON DELETE RESTRICT,
    manifest jsonb NOT NULL CHECK (jsonb_typeof(manifest) = 'object'),
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX content_delivery_manifests_hash_idx
    ON content_delivery_manifests (content_hash);

CREATE TABLE content_lifecycle_events (
    id uuid PRIMARY KEY,
    package_id uuid NOT NULL,
    package_version text NOT NULL,
    action text NOT NULL CHECK (length(btrim(action)) BETWEEN 1 AND 120),
    from_status text,
    to_status text NOT NULL,
    actor_id text NOT NULL CHECK (length(btrim(actor_id)) BETWEEN 1 AND 200),
    actor_role text NOT NULL CHECK (actor_role IN (
        'author', 'reviewer', 'publisher', 'administrator'
    )),
    reason text,
    occurred_at timestamptz NOT NULL,
    details jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(details) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT
);

CREATE INDEX content_lifecycle_events_package_idx
    ON content_lifecycle_events (package_id, package_version, occurred_at DESC);

-- ---------------------------------------------------------------------------
-- Immutability and append-only protection.
-- ---------------------------------------------------------------------------

CREATE TRIGGER content_package_subjects_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_subjects
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_package_topics_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_topics
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_package_objectives_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_objectives
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_package_dependencies_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_dependencies
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_package_questions_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_questions
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_package_assets_guard
BEFORE INSERT OR UPDATE OR DELETE ON content_package_assets
FOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();

CREATE TRIGGER content_assets_reject_mutation
BEFORE UPDATE OR DELETE ON content_assets
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER content_package_validations_append_only
BEFORE UPDATE OR DELETE ON content_package_validations
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER content_release_packages_append_only
BEFORE UPDATE OR DELETE ON content_release_packages
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER content_delivery_manifests_append_only
BEFORE UPDATE OR DELETE ON content_delivery_manifests
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER content_lifecycle_events_append_only
BEFORE UPDATE OR DELETE ON content_lifecycle_events
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER content_releases_reject_delete
BEFORE DELETE ON content_releases
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

INSERT INTO app_metadata (key, value)
VALUES ('schema_stage', 'content_engine')
ON CONFLICT (key) DO UPDATE
SET value = EXCLUDED.value,
    updated_at = now();
