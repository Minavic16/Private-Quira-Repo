-- Learning Engine runtime persistence.
--
-- This is a forward-only migration. It adds the guided lesson session, step
-- state, baseline, deterministic feedback and adaptation records required by
-- the approved Learning Engine specification. Historical migrations are not
-- edited.
--
-- The runtime pins the exact published package version it started with. Content
-- is never silently substituted after a session begins.

CREATE TABLE lesson_sessions (
    learning_session_id uuid PRIMARY KEY
        REFERENCES learning_sessions(id) ON DELETE RESTRICT,
    package_id uuid NOT NULL,
    package_version text NOT NULL
        CHECK (package_version ~ '^[0-9]+\.[0-9]+\.[0-9]+$'),
    package_content_hash text NOT NULL
        CHECK (package_content_hash ~ '^[0-9a-f]{64}$'),
    lesson_id text NOT NULL CHECK (length(btrim(lesson_id)) BETWEEN 1 AND 160),
    lesson_version text NOT NULL CHECK (length(btrim(lesson_version)) BETWEEN 1 AND 160),
    policy_version text NOT NULL CHECK (length(btrim(policy_version)) BETWEEN 1 AND 120),
    runtime_status text NOT NULL DEFAULT 'not_started' CHECK (runtime_status IN (
        'not_started', 'in_progress', 'paused', 'completed', 'abandoned'
    )),
    current_step_id text,
    baseline_status text NOT NULL DEFAULT 'not_started' CHECK (baseline_status IN (
        'not_started', 'in_progress', 'completed', 'skipped', 'unknown'
    )),
    started_at timestamptz,
    paused_at timestamptz,
    completed_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (package_id, package_version)
        REFERENCES content_package_versions(package_id, package_version)
        ON DELETE RESTRICT,
    CHECK (runtime_status <> 'completed' OR completed_at IS NOT NULL),
    CHECK (runtime_status <> 'paused' OR paused_at IS NOT NULL)
);

CREATE INDEX lesson_sessions_package_idx
    ON lesson_sessions (package_id, package_version, lesson_id);
CREATE INDEX lesson_sessions_status_idx ON lesson_sessions (runtime_status);

CREATE TRIGGER lesson_sessions_set_updated_at
BEFORE UPDATE ON lesson_sessions
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE lesson_step_states (
    lesson_session_id uuid NOT NULL
        REFERENCES lesson_sessions(learning_session_id) ON DELETE RESTRICT,
    step_id text NOT NULL CHECK (length(btrim(step_id)) BETWEEN 1 AND 160),
    step_index integer NOT NULL CHECK (step_index >= 0),
    step_type text NOT NULL CHECK (step_type IN (
        'orient', 'activate', 'explain', 'visual', 'worked_example',
        'guided_practice', 'check', 'independent_practice', 'reflect', 'retrieval'
    )),
    required boolean NOT NULL DEFAULT true,
    status text NOT NULL DEFAULT 'pending' CHECK (status IN (
        'pending', 'active', 'completed', 'skipped'
    )),
    attempt_count integer NOT NULL DEFAULT 0 CHECK (attempt_count BETWEEN 0 AND 100),
    hint_level smallint NOT NULL DEFAULT 0 CHECK (hint_level BETWEEN 0 AND 5),
    last_feedback_id uuid,
    started_at timestamptz,
    completed_at timestamptz,
    updated_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (lesson_session_id, step_id),
    UNIQUE (lesson_session_id, step_index),
    CHECK (status <> 'completed' OR completed_at IS NOT NULL),
    CHECK (status <> 'active' OR started_at IS NOT NULL)
);

CREATE INDEX lesson_step_states_status_idx
    ON lesson_step_states (lesson_session_id, status, step_index);

CREATE TRIGGER lesson_step_states_set_updated_at
BEFORE UPDATE ON lesson_step_states
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE lesson_baseline_records (
    id uuid PRIMARY KEY,
    lesson_session_id uuid NOT NULL UNIQUE
        REFERENCES lesson_sessions(learning_session_id) ON DELETE RESTRICT,
    objective_ids uuid[] NOT NULL DEFAULT '{}',
    question_version_ids uuid[] NOT NULL DEFAULT '{}',
    result text NOT NULL CHECK (result IN (
        'estimated_start', 'insufficient_evidence', 'skipped'
    )),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (cardinality(question_version_ids) <= 3),
    CHECK (result <> 'skipped' OR cardinality(question_version_ids) = 0)
);

CREATE INDEX lesson_baseline_session_idx ON lesson_baseline_records (lesson_session_id);

CREATE OR REPLACE FUNCTION quira_reject_append_only()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'record is append-only' USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE TRIGGER lesson_baseline_records_append_only
BEFORE UPDATE OR DELETE ON lesson_baseline_records
FOR EACH ROW EXECUTE FUNCTION quira_reject_append_only();

CREATE TABLE lesson_adaptation_decisions (
    id uuid PRIMARY KEY,
    lesson_session_id uuid NOT NULL
        REFERENCES lesson_sessions(learning_session_id) ON DELETE RESTRICT,
    from_step_id text,
    to_step_id text,
    reason_code text NOT NULL CHECK (length(btrim(reason_code)) BETWEEN 1 AND 120),
    evidence_ids uuid[] NOT NULL DEFAULT '{}',
    policy_version text NOT NULL CHECK (length(btrim(policy_version)) BETWEEN 1 AND 120),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX lesson_adaptation_session_idx
    ON lesson_adaptation_decisions (lesson_session_id, created_at);

CREATE TRIGGER lesson_adaptation_decisions_append_only
BEFORE UPDATE OR DELETE ON lesson_adaptation_decisions
FOR EACH ROW EXECUTE FUNCTION quira_reject_append_only();

CREATE TABLE lesson_feedback_records (
    id uuid PRIMARY KEY,
    lesson_session_id uuid NOT NULL,
    response_id uuid NOT NULL UNIQUE,
    step_id text NOT NULL,
    answer_class text NOT NULL CHECK (answer_class IN (
        'correct', 'incorrect', 'partial', 'misconception'
    )),
    message text NOT NULL CHECK (length(btrim(message)) BETWEEN 1 AND 2000),
    source text NOT NULL DEFAULT 'deterministic' CHECK (source IN (
        'deterministic', 'ai_validated'
    )),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (lesson_session_id, step_id)
        REFERENCES lesson_step_states (lesson_session_id, step_id)
        ON DELETE RESTRICT,
    FOREIGN KEY (response_id)
        REFERENCES responses(id) ON DELETE RESTRICT
);

CREATE INDEX lesson_feedback_session_idx
    ON lesson_feedback_records (lesson_session_id, created_at);

CREATE TRIGGER lesson_feedback_records_append_only
BEFORE UPDATE OR DELETE ON lesson_feedback_records
FOR EACH ROW EXECUTE FUNCTION quira_reject_append_only();

-- A step state cannot be moved backwards to pending, and an active step must
-- belong to an existing runtime session. Completed steps remain completed.
CREATE OR REPLACE FUNCTION quira_guard_lesson_step_state()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status = 'completed' AND NEW.status <> 'completed' THEN
        RAISE EXCEPTION 'a completed lesson step cannot be reopened'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF OLD.lesson_session_id <> NEW.lesson_session_id
       OR OLD.step_id <> NEW.step_id
       OR OLD.step_index <> NEW.step_index THEN
        RAISE EXCEPTION 'lesson step identity cannot change'
            USING ERRCODE = 'restrict_violation';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER lesson_step_states_guard_mutation
BEFORE UPDATE ON lesson_step_states
FOR EACH ROW EXECUTE FUNCTION quira_guard_lesson_step_state();
