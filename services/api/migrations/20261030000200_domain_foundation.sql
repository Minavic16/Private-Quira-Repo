-- Phase 2 domain foundation.
--
-- Design rules:
--   * Mutable current state is stored in normal tables.
--   * Interpretations, evidence, mastery evaluations, status transitions and
--     audit events are append-only. Corrections create new records.
--   * Curriculum provenance is explicit; external CDG records are referenced,
--     not copied, and verified/inferred/unverified mappings stay distinct.
--   * JSONB is limited to structured answer variations, assessment context,
--     source metadata and audit details. Relational facts remain columns.

CREATE OR REPLACE FUNCTION quira_set_updated_at()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION quira_reject_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'table % is append-only; create a superseding record instead', TG_TABLE_NAME
        USING ERRCODE = 'restrict_violation';
END;
$$;

CREATE OR REPLACE FUNCTION quira_guard_response_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF OLD.status IN ('submitted', 'voided') THEN
        RAISE EXCEPTION 'submitted or voided responses are immutable'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF NEW.question_version_id <> OLD.question_version_id
       OR NEW.learner_id <> OLD.learner_id
       OR NEW.learning_session_id <> OLD.learning_session_id
       OR NEW.client_mutation_id <> OLD.client_mutation_id THEN
        RAISE EXCEPTION 'response identity and question version cannot change'
            USING ERRCODE = 'restrict_violation';
    END IF;
    IF NEW.status = 'submitted' AND NEW.submitted_at IS NULL THEN
        RAISE EXCEPTION 'a submitted response requires submitted_at'
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$;

-- ---------------------------------------------------------------------------
-- Identity and learner profile (credentials are owned by the future identity
-- module; no authentication decision is pre-empted here).
-- ---------------------------------------------------------------------------

CREATE TABLE learner_profiles (
    id uuid PRIMARY KEY,
    display_name text CHECK (display_name IS NULL OR length(btrim(display_name)) BETWEEN 1 AND 120),
    exam_context text,
    preferred_language text NOT NULL DEFAULT 'en'
        CHECK (length(btrim(preferred_language)) BETWEEN 2 AND 16),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);

CREATE TRIGGER learner_profiles_set_updated_at
BEFORE UPDATE ON learner_profiles
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

-- ---------------------------------------------------------------------------
-- Curriculum and CDG provenance.
-- ---------------------------------------------------------------------------

CREATE TABLE curriculum_sources (
    id uuid PRIMARY KEY,
    source_key text NOT NULL UNIQUE CHECK (length(btrim(source_key)) BETWEEN 1 AND 160),
    title text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 500),
    publisher text,
    source_type text NOT NULL CHECK (source_type IN (
        'syllabus', 'textbook', 'dataset', 'paper', 'legacy_dataset', 'cdg_export', 'other'
    )),
    version text,
    retrieved_at timestamptz,
    content_hash text CHECK (content_hash IS NULL OR content_hash ~ '^[0-9a-f]{64}$'),
    license_note text,
    metadata jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(metadata) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE subjects (
    id uuid PRIMARY KEY,
    code text NOT NULL UNIQUE CHECK (length(btrim(code)) BETWEEN 1 AND 80),
    title text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 240),
    description text NOT NULL DEFAULT '',
    exam_context text,
    alignment_status text NOT NULL DEFAULT 'unverified'
        CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
    cdg_subject_id text,
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);

CREATE UNIQUE INDEX subjects_cdg_subject_unique
    ON subjects (cdg_subject_id)
    WHERE cdg_subject_id IS NOT NULL;

CREATE TRIGGER subjects_set_updated_at
BEFORE UPDATE ON subjects
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE topics (
    id uuid PRIMARY KEY,
    subject_id uuid NOT NULL REFERENCES subjects(id) ON DELETE RESTRICT,
    parent_topic_id uuid,
    code text NOT NULL CHECK (length(btrim(code)) BETWEEN 1 AND 120),
    title text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 240),
    description text NOT NULL DEFAULT '',
    display_order integer NOT NULL DEFAULT 0 CHECK (display_order >= 0),
    alignment_status text NOT NULL DEFAULT 'unverified'
        CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
    cdg_ref text,
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (id, subject_id),
    UNIQUE (subject_id, code),
    CHECK (parent_topic_id IS NULL OR parent_topic_id <> id),
    FOREIGN KEY (parent_topic_id, subject_id)
        REFERENCES topics (id, subject_id) ON DELETE RESTRICT
);

CREATE INDEX topics_subject_order_idx
    ON topics (subject_id, display_order, id)
    WHERE archived_at IS NULL;
CREATE INDEX topics_parent_idx ON topics (parent_topic_id)
    WHERE parent_topic_id IS NOT NULL;

CREATE TRIGGER topics_set_updated_at
BEFORE UPDATE ON topics
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE learning_objectives (
    id uuid PRIMARY KEY,
    topic_id uuid NOT NULL REFERENCES topics(id) ON DELETE RESTRICT,
    code text NOT NULL CHECK (length(btrim(code)) BETWEEN 1 AND 120),
    statement text NOT NULL CHECK (length(btrim(statement)) BETWEEN 1 AND 2000),
    description text NOT NULL DEFAULT '',
    cognitive_demand text NOT NULL CHECK (cognitive_demand IN (
        'remember', 'understand', 'apply', 'analyze', 'evaluate', 'create'
    )),
    task_complexity smallint NOT NULL CHECK (task_complexity BETWEEN 1 AND 5),
    complexity_rationale text NOT NULL CHECK (length(btrim(complexity_rationale)) > 0),
    alignment_status text NOT NULL DEFAULT 'unverified'
        CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
    cdg_ref text,
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (topic_id, code)
);

CREATE INDEX learning_objectives_topic_idx
    ON learning_objectives (topic_id, code)
    WHERE archived_at IS NULL;

CREATE TRIGGER learning_objectives_set_updated_at
BEFORE UPDATE ON learning_objectives
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE competencies (
    id uuid PRIMARY KEY,
    code text NOT NULL UNIQUE CHECK (length(btrim(code)) BETWEEN 1 AND 120),
    title text NOT NULL CHECK (length(btrim(title)) BETWEEN 1 AND 240),
    description text NOT NULL DEFAULT '',
    alignment_status text NOT NULL DEFAULT 'unverified'
        CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);

CREATE TRIGGER competencies_set_updated_at
BEFORE UPDATE ON competencies
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE objective_competencies (
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    competency_id uuid NOT NULL REFERENCES competencies(id) ON DELETE RESTRICT,
    is_primary boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (objective_id, competency_id)
);

CREATE TABLE objective_prerequisites (
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    prerequisite_objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    purpose text NOT NULL CHECK (purpose IN ('execute', 'understand')),
    scope text NOT NULL CHECK (scope IN (
        'all_relevant_methods', 'specific_method', 'specific_task_model'
    )),
    scope_ref text,
    origin text NOT NULL CHECK (origin IN ('asserted', 'derived')),
    mapping_status text NOT NULL DEFAULT 'unverified'
        CHECK (mapping_status IN ('verified', 'inferred', 'unverified')),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (objective_id, prerequisite_objective_id),
    CHECK (objective_id <> prerequisite_objective_id),
    CHECK (
        NOT (purpose = 'execute'
             AND scope IN ('specific_method', 'specific_task_model')
             AND origin <> 'derived')
    )
);

CREATE INDEX objective_prerequisites_target_idx
    ON objective_prerequisites (prerequisite_objective_id);

CREATE TABLE misconception_catalog (
    id uuid PRIMARY KEY,
    code text NOT NULL UNIQUE CHECK (length(btrim(code)) BETWEEN 1 AND 160),
    label text NOT NULL CHECK (length(btrim(label)) BETWEEN 1 AND 240),
    description text NOT NULL DEFAULT '',
    objective_id uuid REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    alignment_status text NOT NULL DEFAULT 'unverified'
        CHECK (alignment_status IN ('verified', 'inferred', 'unverified')),
    source_id uuid REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz
);

CREATE TRIGGER misconception_catalog_set_updated_at
BEFORE UPDATE ON misconception_catalog
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE mastery_criteria (
    id uuid PRIMARY KEY,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    dimension text NOT NULL CHECK (dimension IN (
        'conceptual_understanding', 'procedural_competence', 'application',
        'analysis_reasoning', 'transfer', 'retention', 'independence_reliability'
    )),
    criterion text NOT NULL CHECK (length(btrim(criterion)) BETWEEN 1 AND 2000),
    required_evidence_count integer NOT NULL CHECK (required_evidence_count BETWEEN 1 AND 100),
    required_distinct_sessions integer NOT NULL
        CHECK (required_distinct_sessions BETWEEN 1 AND 100),
    minimum_delay_seconds bigint CHECK (minimum_delay_seconds IS NULL OR minimum_delay_seconds > 0),
    requires_transfer_context boolean NOT NULL DEFAULT false,
    policy_version text NOT NULL CHECK (length(btrim(policy_version)) > 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (objective_id, dimension, policy_version),
    UNIQUE (id, objective_id, dimension),
    CHECK (required_distinct_sessions <= required_evidence_count),
    CHECK (dimension <> 'retention' OR minimum_delay_seconds IS NOT NULL),
    CHECK (dimension <> 'transfer' OR requires_transfer_context)
);

-- ---------------------------------------------------------------------------
-- Questions and assessment definitions.
-- ---------------------------------------------------------------------------

CREATE TABLE questions (
    id uuid PRIMARY KEY,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    question_key text NOT NULL UNIQUE CHECK (length(btrim(question_key)) BETWEEN 1 AND 160),
    status text NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'in_review', 'published', 'retired')),
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (id, objective_id)
);

CREATE INDEX questions_objective_idx ON questions (objective_id);

CREATE TRIGGER questions_set_updated_at
BEFORE UPDATE ON questions
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE question_versions (
    id uuid PRIMARY KEY,
    question_id uuid NOT NULL,
    objective_id uuid NOT NULL,
    version_number integer NOT NULL CHECK (version_number BETWEEN 1 AND 1000000),
    stem text NOT NULL CHECK (length(btrim(stem)) > 0),
    question_type text NOT NULL CHECK (question_type IN (
        'single_choice', 'multiple_choice', 'short_answer',
        'extended_response', 'numeric', 'other'
    )),
    assessment_purpose text NOT NULL CHECK (assessment_purpose IN (
        'diagnostic', 'formative', 'summative', 'retention', 'transfer'
    )),
    expected_evidence text NOT NULL CHECK (length(btrim(expected_evidence)) > 0),
    acceptable_answers jsonb NOT NULL
        CHECK (jsonb_typeof(acceptable_answers) = 'array'
               AND jsonb_array_length(acceptable_answers) > 0),
    cognitive_demand text NOT NULL CHECK (cognitive_demand IN (
        'remember', 'understand', 'apply', 'analyze', 'evaluate', 'create'
    )),
    task_complexity smallint NOT NULL CHECK (task_complexity BETWEEN 1 AND 5),
    complexity_rationale text NOT NULL CHECK (length(btrim(complexity_rationale)) > 0),
    published_at timestamptz NOT NULL DEFAULT now(),
    content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$'),
    supersedes_version_id uuid REFERENCES question_versions(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (question_id, version_number),
    UNIQUE (id, question_id),
    FOREIGN KEY (question_id, objective_id)
        REFERENCES questions (id, objective_id) ON DELETE RESTRICT,
    FOREIGN KEY (supersedes_version_id, question_id)
        REFERENCES question_versions (id, question_id) ON DELETE RESTRICT
);

CREATE INDEX question_versions_question_idx
    ON question_versions (question_id, version_number DESC);
CREATE UNIQUE INDEX question_versions_supersedes_unique
    ON question_versions (supersedes_version_id)
    WHERE supersedes_version_id IS NOT NULL;

CREATE TABLE assessment_criteria (
    id uuid PRIMARY KEY,
    question_version_id uuid NOT NULL REFERENCES question_versions(id) ON DELETE RESTRICT,
    dimension text NOT NULL CHECK (dimension IN (
        'conceptual_understanding', 'procedural_competence', 'application',
        'analysis_reasoning', 'transfer', 'retention', 'independence_reliability'
    )),
    criterion text NOT NULL CHECK (length(btrim(criterion)) BETWEEN 1 AND 2000),
    required boolean NOT NULL DEFAULT true,
    display_order integer NOT NULL DEFAULT 0 CHECK (display_order >= 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (question_version_id, display_order)
);

-- ---------------------------------------------------------------------------
-- Learning and assessment sessions.
-- ---------------------------------------------------------------------------

CREATE TABLE learning_sessions (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    primary_objective_id uuid REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    kind text NOT NULL CHECK (kind IN (
        'study', 'practice', 'assessment', 'retention', 'transfer'
    )),
    status text NOT NULL DEFAULT 'planned'
        CHECK (status IN ('planned', 'active', 'paused', 'completed', 'abandoned')),
    started_at timestamptz,
    ended_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    archived_at timestamptz,
    UNIQUE (id, learner_id),
    CHECK (ended_at IS NULL OR started_at IS NULL OR ended_at >= started_at),
    CHECK (status NOT IN ('completed', 'abandoned') OR ended_at IS NOT NULL)
);

CREATE INDEX learning_sessions_learner_idx
    ON learning_sessions (learner_id, created_at DESC);
CREATE INDEX learning_sessions_objective_idx
    ON learning_sessions (primary_objective_id)
    WHERE primary_objective_id IS NOT NULL;

CREATE TRIGGER learning_sessions_set_updated_at
BEFORE UPDATE ON learning_sessions
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE assessment_sessions (
    id uuid PRIMARY KEY,
    learning_session_id uuid NOT NULL UNIQUE
        REFERENCES learning_sessions(id) ON DELETE RESTRICT,
    purpose text NOT NULL CHECK (purpose IN (
        'diagnostic', 'formative', 'summative', 'retention', 'transfer'
    )),
    timed boolean NOT NULL DEFAULT false,
    time_limit_seconds integer CHECK (time_limit_seconds IS NULL OR time_limit_seconds > 0),
    supervised boolean NOT NULL DEFAULT false,
    notes_allowed boolean NOT NULL DEFAULT false,
    environment_notes text,
    context jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(context) = 'object'),
    scheduled_for timestamptz,
    completed_at timestamptz,
    delay_since_instruction_seconds bigint
        CHECK (delay_since_instruction_seconds IS NULL OR delay_since_instruction_seconds > 0),
    transfer_context text,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id, learning_session_id),
    CHECK (NOT timed OR time_limit_seconds IS NOT NULL),
    CHECK (purpose <> 'retention' OR delay_since_instruction_seconds IS NOT NULL),
    CHECK (
        purpose <> 'transfer'
        OR (transfer_context IS NOT NULL AND length(btrim(transfer_context)) > 0)
    )
);

-- ---------------------------------------------------------------------------
-- Responses and interpretations.
-- ---------------------------------------------------------------------------

CREATE TABLE responses (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    learning_session_id uuid NOT NULL REFERENCES learning_sessions(id) ON DELETE RESTRICT,
    assessment_session_id uuid,
    question_version_id uuid NOT NULL REFERENCES question_versions(id) ON DELETE RESTRICT,
    attempt_number integer NOT NULL DEFAULT 1 CHECK (attempt_number BETWEEN 1 AND 100),
    response_text text CHECK (response_text IS NULL OR length(response_text) <= 20000),
    selected_options jsonb NOT NULL DEFAULT '[]'::jsonb
        CHECK (jsonb_typeof(selected_options) = 'array'),
    self_reported_confidence smallint
        CHECK (self_reported_confidence IS NULL OR self_reported_confidence BETWEEN 1 AND 5),
    status text NOT NULL DEFAULT 'draft'
        CHECK (status IN ('draft', 'submitted', 'voided')),
    client_mutation_id text NOT NULL
        CHECK (length(btrim(client_mutation_id)) BETWEEN 8 AND 200),
    submitted_at timestamptz,
    void_reason text,
    supersedes_response_id uuid REFERENCES responses(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (learner_id, client_mutation_id),
    UNIQUE (learning_session_id, question_version_id, attempt_number),
    UNIQUE (id, learner_id),
    FOREIGN KEY (assessment_session_id, learning_session_id)
        REFERENCES assessment_sessions (id, learning_session_id) ON DELETE RESTRICT,
    FOREIGN KEY (learning_session_id, learner_id)
        REFERENCES learning_sessions (id, learner_id) ON DELETE RESTRICT,
    FOREIGN KEY (supersedes_response_id, learner_id)
        REFERENCES responses (id, learner_id) ON DELETE RESTRICT,
    CHECK (status <> 'submitted' OR submitted_at IS NOT NULL),
    CHECK (
        status <> 'voided'
        OR (void_reason IS NOT NULL AND length(btrim(void_reason)) > 0)
    ),
    -- Drafts may be incomplete. A submitted response must carry an answer.
    -- Voided responses are exempt because they are excluded from assessment.
    CHECK (status <> 'submitted'
           OR length(btrim(coalesce(response_text, ''))) > 0
           OR jsonb_array_length(selected_options) > 0)
);

CREATE INDEX responses_learner_created_idx
    ON responses (learner_id, created_at DESC);
CREATE INDEX responses_session_idx ON responses (learning_session_id);
CREATE INDEX responses_question_version_idx ON responses (question_version_id);
CREATE UNIQUE INDEX responses_supersedes_unique
    ON responses (supersedes_response_id)
    WHERE supersedes_response_id IS NOT NULL;

CREATE TRIGGER responses_set_updated_at
BEFORE UPDATE ON responses
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TRIGGER responses_guard_mutation
BEFORE UPDATE ON responses
FOR EACH ROW EXECUTE FUNCTION quira_guard_response_mutation();

CREATE TABLE response_interpretations (
    id uuid PRIMARY KEY,
    response_id uuid NOT NULL REFERENCES responses(id) ON DELETE RESTRICT,
    interpretation_type text NOT NULL CHECK (interpretation_type IN (
        'answer_correctness', 'reasoning_quality', 'misconception_signal',
        'prerequisite_gap', 'execution_error', 'forgetting',
        'interpretation_difficulty', 'other'
    )),
    outcome text NOT NULL CHECK (length(btrim(outcome)) BETWEEN 1 AND 120),
    confidence numeric(4, 3) CHECK (confidence IS NULL OR confidence BETWEEN 0 AND 1),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    cited_evidence_ids uuid[] NOT NULL DEFAULT '{}',
    is_ai_generated boolean NOT NULL DEFAULT false,
    provider text,
    model text,
    contract_version text NOT NULL CHECK (length(btrim(contract_version)) > 0),
    prompt_version text,
    validation_status text NOT NULL DEFAULT 'unvalidated' CHECK (validation_status IN (
        'unvalidated', 'structurally_validated', 'human_validated',
        'deterministically_validated', 'rejected'
    )),
    validation_notes text,
    supersedes_id uuid REFERENCES response_interpretations(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (NOT is_ai_generated OR (
        provider IS NOT NULL AND length(btrim(provider)) > 0
        AND model IS NOT NULL AND length(btrim(model)) > 0
    )),
    UNIQUE (id, response_id),
    FOREIGN KEY (supersedes_id, response_id)
        REFERENCES response_interpretations (id, response_id) ON DELETE RESTRICT
);

CREATE INDEX response_interpretations_response_idx
    ON response_interpretations (response_id, created_at DESC);
CREATE UNIQUE INDEX response_interpretations_supersedes_unique
    ON response_interpretations (supersedes_id)
    WHERE supersedes_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Learner evidence. This is the educational record of record.
-- ---------------------------------------------------------------------------

CREATE TABLE evidence_records (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    learning_session_id uuid REFERENCES learning_sessions(id) ON DELETE RESTRICT,
    response_id uuid REFERENCES responses(id) ON DELETE RESTRICT,
    interpretation_id uuid REFERENCES response_interpretations(id) ON DELETE RESTRICT,
    dimension text NOT NULL CHECK (dimension IN (
        'conceptual_understanding', 'procedural_competence', 'application',
        'analysis_reasoning', 'transfer', 'retention', 'independence_reliability'
    )),
    classification text NOT NULL CHECK (classification IN (
        'demonstrated_competence', 'identified_gap', 'insufficient_evidence'
    )),
    direction text NOT NULL CHECK (direction IN ('supports', 'contradicts', 'inconclusive')),
    basis text NOT NULL CHECK (basis IN (
        'single_observation', 'multiple_observations', 'diagnostic_investigation',
        'human_review', 'imported_verified'
    )),
    validation_status text NOT NULL DEFAULT 'unvalidated' CHECK (validation_status IN (
        'unvalidated', 'structurally_validated', 'human_validated',
        'deterministically_validated', 'rejected'
    )),
    confidence numeric(4, 3) CHECK (confidence IS NULL OR confidence BETWEEN 0 AND 1),
    conditions jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(conditions) = 'object'),
    delay_since_instruction_seconds bigint
        CHECK (delay_since_instruction_seconds IS NULL OR delay_since_instruction_seconds >= 0),
    transfer_context text,
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    origin text NOT NULL CHECK (origin IN ('human', 'ai', 'deterministic', 'imported')),
    provider text,
    model text,
    contract_version text NOT NULL CHECK (length(btrim(contract_version)) > 0),
    prompt_version text,
    activity_id text,
    recorded_at timestamptz NOT NULL,
    supersedes_id uuid REFERENCES evidence_records(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (classification <> 'demonstrated_competence' OR direction = 'supports'),
    CHECK (classification <> 'identified_gap' OR direction = 'contradicts'),
    CHECK (classification = 'insufficient_evidence' OR basis <> 'single_observation'),
    CHECK (classification = 'insufficient_evidence' OR validation_status IN (
        'human_validated', 'deterministically_validated'
    )),
    CHECK (NOT (origin = 'ai' AND classification <> 'insufficient_evidence')
           OR validation_status = 'human_validated'),
    CHECK (NOT (origin = 'ai') OR (
        provider IS NOT NULL AND length(btrim(provider)) > 0
        AND model IS NOT NULL AND length(btrim(model)) > 0
    )),
    CHECK (dimension <> 'retention' OR delay_since_instruction_seconds IS NOT NULL),
    CHECK (
        dimension <> 'transfer'
        OR (transfer_context IS NOT NULL AND length(btrim(transfer_context)) > 0)
    ),
    CHECK (
        response_id IS NOT NULL
        OR interpretation_id IS NOT NULL
        OR basis IN ('human_review', 'imported_verified')
    ),
    UNIQUE (id, learner_id, objective_id),
    UNIQUE (id, learner_id, objective_id, dimension),
    FOREIGN KEY (response_id, learner_id)
        REFERENCES responses (id, learner_id) ON DELETE RESTRICT,
    FOREIGN KEY (learning_session_id, learner_id)
        REFERENCES learning_sessions (id, learner_id) ON DELETE RESTRICT,
    FOREIGN KEY (interpretation_id, response_id)
        REFERENCES response_interpretations (id, response_id) ON DELETE RESTRICT,
    FOREIGN KEY (supersedes_id, learner_id, objective_id)
        REFERENCES evidence_records (id, learner_id, objective_id)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX evidence_records_learner_objective_idx
    ON evidence_records (learner_id, objective_id, recorded_at DESC);
CREATE INDEX evidence_records_response_idx ON evidence_records (response_id)
    WHERE response_id IS NOT NULL;
CREATE INDEX evidence_records_interpretation_idx ON evidence_records (interpretation_id)
    WHERE interpretation_id IS NOT NULL;
CREATE UNIQUE INDEX evidence_records_supersedes_unique
    ON evidence_records (supersedes_id)
    WHERE supersedes_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Diagnosis. Hypotheses are proposals; findings require validation.
-- ---------------------------------------------------------------------------

CREATE TABLE misconception_hypotheses (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    misconception_id uuid REFERENCES misconception_catalog(id) ON DELETE RESTRICT,
    label text NOT NULL CHECK (length(btrim(label)) BETWEEN 1 AND 240),
    status text NOT NULL DEFAULT 'proposed' CHECK (status IN (
        'proposed', 'under_investigation', 'supported', 'rejected', 'inconclusive'
    )),
    confidence numeric(4, 3) CHECK (confidence IS NULL OR confidence BETWEEN 0 AND 1),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    source_interpretation_id uuid REFERENCES response_interpretations(id) ON DELETE RESTRICT,
    origin text NOT NULL CHECK (origin IN ('human', 'ai', 'deterministic', 'imported')),
    provider text,
    model text,
    contract_version text NOT NULL CHECK (length(btrim(contract_version)) > 0),
    prompt_version text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    resolved_at timestamptz,
    supersedes_id uuid REFERENCES misconception_hypotheses(id) ON DELETE RESTRICT,
    CHECK (status = 'proposed' OR status = 'under_investigation'
           OR resolved_at IS NOT NULL),
    CHECK (origin <> 'ai' OR confidence IS NOT NULL),
    CHECK (origin <> 'ai' OR (
        provider IS NOT NULL AND length(btrim(provider)) > 0
        AND model IS NOT NULL AND length(btrim(model)) > 0
    )),
    UNIQUE (id, learner_id, objective_id),
    FOREIGN KEY (supersedes_id, learner_id, objective_id)
        REFERENCES misconception_hypotheses (id, learner_id, objective_id)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX misconception_hypotheses_learner_idx
    ON misconception_hypotheses (learner_id, status, created_at DESC);
CREATE UNIQUE INDEX misconception_hypotheses_supersedes_unique
    ON misconception_hypotheses (supersedes_id)
    WHERE supersedes_id IS NOT NULL;

CREATE TRIGGER misconception_hypotheses_set_updated_at
BEFORE UPDATE ON misconception_hypotheses
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

CREATE TABLE hypothesis_evidence (
    hypothesis_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    learner_id uuid NOT NULL,
    objective_id uuid NOT NULL,
    stance text NOT NULL CHECK (stance IN ('supports', 'contradicts')),
    linked_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (hypothesis_id, evidence_id),
    FOREIGN KEY (hypothesis_id, learner_id, objective_id)
        REFERENCES misconception_hypotheses (id, learner_id, objective_id),
    FOREIGN KEY (evidence_id, learner_id, objective_id)
        REFERENCES evidence_records (id, learner_id, objective_id)
);

CREATE INDEX hypothesis_evidence_evidence_idx ON hypothesis_evidence (evidence_id);

CREATE TABLE diagnostic_findings (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    hypothesis_id uuid REFERENCES misconception_hypotheses(id) ON DELETE RESTRICT,
    finding_type text NOT NULL CHECK (finding_type IN (
        'misconception', 'prerequisite_gap', 'execution_error', 'forgetting',
        'interpretation_difficulty', 'insufficient_evidence', 'other'
    )),
    status text NOT NULL DEFAULT 'provisional' CHECK (status IN (
        'provisional', 'confirmed', 'rejected', 'inconclusive'
    )),
    summary text NOT NULL CHECK (length(btrim(summary)) BETWEEN 1 AND 500),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    confidence numeric(4, 3) CHECK (confidence IS NULL OR confidence BETWEEN 0 AND 1),
    validation_status text NOT NULL DEFAULT 'unvalidated' CHECK (validation_status IN (
        'unvalidated', 'structurally_validated', 'human_validated',
        'deterministically_validated', 'rejected'
    )),
    origin text NOT NULL CHECK (origin IN ('human', 'ai', 'deterministic', 'imported')),
    provider text,
    model text,
    contract_version text NOT NULL CHECK (length(btrim(contract_version)) > 0),
    prompt_version text,
    created_at timestamptz NOT NULL DEFAULT now(),
    confirmed_at timestamptz,
    supersedes_id uuid REFERENCES diagnostic_findings(id) ON DELETE RESTRICT,
    CHECK (status <> 'confirmed' OR confirmed_at IS NOT NULL),
    CHECK (status <> 'confirmed' OR validation_status IN (
        'human_validated', 'deterministically_validated'
    )),
    CHECK (status <> 'confirmed' OR origin <> 'ai' OR validation_status = 'human_validated'),
    CHECK (origin <> 'ai' OR (
        provider IS NOT NULL AND length(btrim(provider)) > 0
        AND model IS NOT NULL AND length(btrim(model)) > 0
    )),
    UNIQUE (id, learner_id, objective_id),
    FOREIGN KEY (supersedes_id, learner_id, objective_id)
        REFERENCES diagnostic_findings (id, learner_id, objective_id)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX diagnostic_findings_learner_idx
    ON diagnostic_findings (learner_id, status, created_at DESC);
CREATE UNIQUE INDEX diagnostic_findings_supersedes_unique
    ON diagnostic_findings (supersedes_id)
    WHERE supersedes_id IS NOT NULL;

CREATE TABLE diagnostic_finding_evidence (
    finding_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    learner_id uuid NOT NULL,
    objective_id uuid NOT NULL,
    stance text NOT NULL CHECK (stance IN ('supports', 'contradicts')),
    linked_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (finding_id, evidence_id),
    FOREIGN KEY (finding_id, learner_id, objective_id)
        REFERENCES diagnostic_findings (id, learner_id, objective_id),
    FOREIGN KEY (evidence_id, learner_id, objective_id)
        REFERENCES evidence_records (id, learner_id, objective_id)
);

CREATE INDEX diagnostic_finding_evidence_evidence_idx
    ON diagnostic_finding_evidence (evidence_id);

-- ---------------------------------------------------------------------------
-- Interventions. An action is not evidence that learning improved.
-- ---------------------------------------------------------------------------

CREATE TABLE interventions (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    finding_id uuid REFERENCES diagnostic_findings(id) ON DELETE RESTRICT,
    intervention_type text NOT NULL CHECK (intervention_type IN (
        'explanation', 'hint', 'remediation', 'targeted_practice',
        'diagnostic_follow_up', 'prerequisite_revisit', 'other'
    )),
    status text NOT NULL DEFAULT 'planned'
        CHECK (status IN ('planned', 'active', 'completed', 'cancelled')),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    origin text NOT NULL CHECK (origin IN ('human', 'ai', 'deterministic', 'imported')),
    provider text,
    model text,
    contract_version text NOT NULL CHECK (length(btrim(contract_version)) > 0),
    prompt_version text,
    planned_at timestamptz NOT NULL,
    started_at timestamptz,
    completed_at timestamptz,
    outcome text NOT NULL DEFAULT 'pending' CHECK (outcome IN (
        'pending', 'improved', 'no_change', 'worsened', 'inconclusive'
    )),
    outcome_notes text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now(),
    CHECK (status <> 'active' OR started_at IS NOT NULL),
    CHECK (status <> 'completed' OR (
        completed_at IS NOT NULL AND outcome <> 'pending'
    )),
    CHECK (
        status <> 'completed'
        OR (outcome_notes IS NOT NULL AND length(btrim(outcome_notes)) > 0)
    ),
    CHECK (status <> 'cancelled' OR completed_at IS NOT NULL),
    CHECK (origin <> 'ai' OR (
        provider IS NOT NULL AND length(btrim(provider)) > 0
        AND model IS NOT NULL AND length(btrim(model)) > 0
    )),
    FOREIGN KEY (finding_id, learner_id, objective_id)
        REFERENCES diagnostic_findings (id, learner_id, objective_id) ON DELETE RESTRICT
);

CREATE INDEX interventions_learner_idx
    ON interventions (learner_id, status, planned_at DESC);
CREATE INDEX interventions_finding_idx ON interventions (finding_id)
    WHERE finding_id IS NOT NULL;

CREATE TRIGGER interventions_set_updated_at
BEFORE UPDATE ON interventions
FOR EACH ROW EXECUTE FUNCTION quira_set_updated_at();

-- ---------------------------------------------------------------------------
-- Mastery evaluations. Each evaluation is an immutable decision with the
-- criteria, policy and evidence that produced it.
-- ---------------------------------------------------------------------------

CREATE TABLE mastery_evaluations (
    id uuid PRIMARY KEY,
    learner_id uuid NOT NULL REFERENCES learner_profiles(id) ON DELETE RESTRICT,
    objective_id uuid NOT NULL REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    status text NOT NULL CHECK (status IN (
        'mastered', 'not_mastered', 'insufficient_evidence', 'conflicting_evidence'
    )),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    policy_version text NOT NULL CHECK (length(btrim(policy_version)) > 0),
    evaluated_at timestamptz NOT NULL,
    supersedes_id uuid REFERENCES mastery_evaluations(id) ON DELETE RESTRICT,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (id, learner_id, objective_id),
    UNIQUE (id, objective_id),
    FOREIGN KEY (supersedes_id, learner_id, objective_id)
        REFERENCES mastery_evaluations (id, learner_id, objective_id)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX mastery_evaluations_learner_objective_idx
    ON mastery_evaluations (learner_id, objective_id, evaluated_at DESC);
CREATE UNIQUE INDEX mastery_evaluations_supersedes_unique
    ON mastery_evaluations (supersedes_id)
    WHERE supersedes_id IS NOT NULL;

CREATE TABLE mastery_dimension_evaluations (
    id uuid PRIMARY KEY,
    mastery_evaluation_id uuid NOT NULL,
    objective_id uuid NOT NULL,
    dimension text NOT NULL CHECK (dimension IN (
        'conceptual_understanding', 'procedural_competence', 'application',
        'analysis_reasoning', 'transfer', 'retention', 'independence_reliability'
    )),
    status text NOT NULL CHECK (status IN (
        'met', 'not_met', 'insufficient_evidence', 'conflicting_evidence'
    )),
    criterion_id uuid,
    evidence_count integer NOT NULL DEFAULT 0 CHECK (evidence_count >= 0),
    distinct_session_count integer NOT NULL DEFAULT 0 CHECK (distinct_session_count >= 0),
    rationale text NOT NULL CHECK (length(btrim(rationale)) > 0),
    UNIQUE (mastery_evaluation_id, dimension),
    FOREIGN KEY (mastery_evaluation_id, objective_id)
        REFERENCES mastery_evaluations (id, objective_id) ON DELETE RESTRICT,
    FOREIGN KEY (criterion_id, objective_id, dimension)
        REFERENCES mastery_criteria (id, objective_id, dimension) ON DELETE RESTRICT
);

CREATE INDEX mastery_dimension_evaluations_evaluation_idx
    ON mastery_dimension_evaluations (mastery_evaluation_id);

CREATE TABLE mastery_evidence (
    mastery_evaluation_id uuid NOT NULL,
    evidence_id uuid NOT NULL,
    learner_id uuid NOT NULL,
    objective_id uuid NOT NULL,
    dimension text NOT NULL CHECK (dimension IN (
        'conceptual_understanding', 'procedural_competence', 'application',
        'analysis_reasoning', 'transfer', 'retention', 'independence_reliability'
    )),
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (mastery_evaluation_id, evidence_id),
    FOREIGN KEY (mastery_evaluation_id, learner_id, objective_id)
        REFERENCES mastery_evaluations (id, learner_id, objective_id)
        DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (evidence_id, learner_id, objective_id, dimension)
        REFERENCES evidence_records (id, learner_id, objective_id, dimension)
        DEFERRABLE INITIALLY DEFERRED,
    FOREIGN KEY (mastery_evaluation_id, dimension)
        REFERENCES mastery_dimension_evaluations (mastery_evaluation_id, dimension)
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX mastery_evidence_evidence_idx ON mastery_evidence (evidence_id);

-- ---------------------------------------------------------------------------
-- CDG boundary. External records are referenced, never silently copied.
-- ---------------------------------------------------------------------------

CREATE TABLE curriculum_external_refs (
    id uuid PRIMARY KEY,
    source_id uuid NOT NULL REFERENCES curriculum_sources(id) ON DELETE RESTRICT,
    external_entity_type text NOT NULL
        CHECK (length(btrim(external_entity_type)) BETWEEN 1 AND 120),
    external_id text NOT NULL CHECK (length(btrim(external_id)) BETWEEN 1 AND 240),
    subject_id uuid REFERENCES subjects(id) ON DELETE RESTRICT,
    topic_id uuid REFERENCES topics(id) ON DELETE RESTRICT,
    learning_objective_id uuid REFERENCES learning_objectives(id) ON DELETE RESTRICT,
    competency_id uuid REFERENCES competencies(id) ON DELETE RESTRICT,
    question_id uuid REFERENCES questions(id) ON DELETE RESTRICT,
    misconception_id uuid REFERENCES misconception_catalog(id) ON DELETE RESTRICT,
    mapping_status text NOT NULL CHECK (mapping_status IN (
        'verified', 'inferred', 'unverified'
    )),
    confidence numeric(4, 3) CHECK (confidence IS NULL OR confidence BETWEEN 0 AND 1),
    provenance jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(provenance) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (source_id, external_entity_type, external_id),
    CHECK (num_nonnulls(
        subject_id, topic_id, learning_objective_id, competency_id,
        question_id, misconception_id
    ) = 1),
    CHECK (mapping_status <> 'verified' OR confidence IS NOT NULL)
);

CREATE INDEX curriculum_external_refs_subject_idx ON curriculum_external_refs (subject_id)
    WHERE subject_id IS NOT NULL;
CREATE INDEX curriculum_external_refs_topic_idx ON curriculum_external_refs (topic_id)
    WHERE topic_id IS NOT NULL;
CREATE INDEX curriculum_external_refs_objective_idx
    ON curriculum_external_refs (learning_objective_id)
    WHERE learning_objective_id IS NOT NULL;
CREATE INDEX curriculum_external_refs_competency_idx
    ON curriculum_external_refs (competency_id)
    WHERE competency_id IS NOT NULL;
CREATE INDEX curriculum_external_refs_question_idx ON curriculum_external_refs (question_id)
    WHERE question_id IS NOT NULL;
CREATE INDEX curriculum_external_refs_misconception_idx
    ON curriculum_external_refs (misconception_id)
    WHERE misconception_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Audit and status history.
-- ---------------------------------------------------------------------------

CREATE TABLE entity_status_transitions (
    id uuid PRIMARY KEY,
    entity_type text NOT NULL CHECK (entity_type IN (
        'learning_session', 'assessment_session', 'question', 'response',
        'misconception_hypothesis', 'diagnostic_finding', 'intervention'
    )),
    entity_id uuid NOT NULL,
    from_status text NOT NULL CHECK (length(btrim(from_status)) > 0),
    to_status text NOT NULL CHECK (length(btrim(to_status)) > 0),
    reason text NOT NULL CHECK (length(btrim(reason)) > 0),
    actor_type text NOT NULL CHECK (actor_type IN (
        'learner', 'system', 'content_author', 'reviewer', 'administrator', 'ai'
    )),
    actor_id text,
    occurred_at timestamptz NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX entity_status_transitions_entity_idx
    ON entity_status_transitions (entity_type, entity_id, occurred_at DESC);

CREATE TABLE audit_events (
    id uuid PRIMARY KEY,
    occurred_at timestamptz NOT NULL,
    actor_type text NOT NULL CHECK (actor_type IN (
        'learner', 'system', 'content_author', 'reviewer', 'administrator', 'ai'
    )),
    actor_id text,
    action text NOT NULL CHECK (length(btrim(action)) > 0),
    entity_type text NOT NULL CHECK (length(btrim(entity_type)) > 0),
    entity_id text NOT NULL CHECK (length(btrim(entity_id)) > 0),
    request_id text,
    summary text NOT NULL CHECK (length(btrim(summary)) BETWEEN 1 AND 1000),
    details jsonb NOT NULL DEFAULT '{}'::jsonb
        CHECK (jsonb_typeof(details) = 'object'),
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX audit_events_entity_idx
    ON audit_events (entity_type, entity_id, occurred_at DESC);
CREATE INDEX audit_events_occurred_idx ON audit_events (occurred_at DESC);

-- ---------------------------------------------------------------------------
-- Cross-record educational integrity. These checks need to look at more than
-- one row, so they run as deferred constraint triggers at transaction commit.
-- ---------------------------------------------------------------------------

CREATE OR REPLACE FUNCTION quira_check_mastery_evaluation(p_evaluation_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_status text;
    v_dimensions integer;
    v_met integer;
    v_not_met integer;
    v_insufficient integer;
    v_conflicting integer;
    v_supporting integer;
    v_sessions integer;
BEGIN
    SELECT status INTO v_status
      FROM mastery_evaluations
     WHERE id = p_evaluation_id;

    IF v_status IS NULL THEN
        RETURN;
    END IF;

    SELECT
        count(*)::integer,
        count(*) FILTER (WHERE status = 'met')::integer,
        count(*) FILTER (WHERE status = 'not_met')::integer,
        count(*) FILTER (WHERE status = 'insufficient_evidence')::integer,
        count(*) FILTER (WHERE status = 'conflicting_evidence')::integer
      INTO v_dimensions, v_met, v_not_met, v_insufficient, v_conflicting
      FROM mastery_dimension_evaluations
     WHERE mastery_evaluation_id = p_evaluation_id;

    IF v_status = 'mastered' THEN
        IF v_dimensions = 0
           OR v_met <> v_dimensions
           OR v_conflicting > 0
           OR v_insufficient > 0 THEN
            RAISE EXCEPTION 'a mastered evaluation requires every dimension to be met'
                USING ERRCODE = 'check_violation';
        END IF;

        SELECT
            count(*)::integer,
            count(DISTINCT e.learning_session_id)::integer
          INTO v_supporting, v_sessions
          FROM mastery_evidence me
          JOIN evidence_records e ON e.id = me.evidence_id
         WHERE me.mastery_evaluation_id = p_evaluation_id
           AND e.classification = 'demonstrated_competence'
           AND e.direction = 'supports'
           AND e.validation_status IN ('human_validated', 'deterministically_validated')
           AND NOT EXISTS (
               SELECT 1 FROM evidence_records newer WHERE newer.supersedes_id = e.id
           );

        IF v_supporting < 2 OR v_sessions < 2 THEN
            RAISE EXCEPTION
                'a mastered evaluation requires at least two independent validated supporting observations'
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF v_status = 'conflicting_evidence' THEN
        IF v_conflicting = 0 THEN
            RAISE EXCEPTION 'a conflicting evaluation requires at least one conflicting dimension'
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF v_status = 'not_mastered' THEN
        IF v_dimensions = 0
           OR v_not_met = 0
           OR v_conflicting > 0
           OR v_insufficient > 0 THEN
            RAISE EXCEPTION
                'a not_mastered evaluation requires a definite not_met dimension and no unresolved dimensions'
                USING ERRCODE = 'check_violation';
        END IF;
    ELSIF v_status = 'insufficient_evidence' THEN
        IF v_conflicting > 0 OR (v_dimensions > 0 AND v_insufficient = 0) THEN
            RAISE EXCEPTION
                'an insufficient evaluation requires an insufficient dimension and no conflicting dimension'
                USING ERRCODE = 'check_violation';
        END IF;
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_mastery_evaluation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM quira_check_mastery_evaluation(NEW.id);
    RETURN NULL;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_mastery_dimension()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM quira_check_mastery_evaluation(NEW.mastery_evaluation_id);
    RETURN NULL;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_mastery_evidence()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM quira_check_mastery_evaluation(NEW.mastery_evaluation_id);
    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER mastery_evaluations_validate
AFTER INSERT OR UPDATE OF status ON mastery_evaluations
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION quira_validate_mastery_evaluation();

CREATE CONSTRAINT TRIGGER mastery_dimension_evaluations_validate
AFTER INSERT OR UPDATE ON mastery_dimension_evaluations
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION quira_validate_mastery_dimension();

CREATE CONSTRAINT TRIGGER mastery_evidence_validate
AFTER INSERT OR UPDATE ON mastery_evidence
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION quira_validate_mastery_evidence();

CREATE OR REPLACE FUNCTION quira_check_diagnostic_confirmation(p_finding_id uuid)
RETURNS void
LANGUAGE plpgsql
AS $$
DECLARE
    v_status text;
    v_supporting integer;
    v_sessions integer;
    v_contradicting integer;
BEGIN
    SELECT status INTO v_status
      FROM diagnostic_findings
     WHERE id = p_finding_id;

    IF v_status IS DISTINCT FROM 'confirmed' THEN
        RETURN;
    END IF;

    SELECT
        count(*) FILTER (WHERE dfe.stance = 'supports')::integer,
        count(DISTINCT e.learning_session_id)
            FILTER (WHERE dfe.stance = 'supports')::integer,
        count(*) FILTER (WHERE dfe.stance = 'contradicts')::integer
      INTO v_supporting, v_sessions, v_contradicting
      FROM diagnostic_finding_evidence dfe
      JOIN evidence_records e ON e.id = dfe.evidence_id
     WHERE dfe.finding_id = p_finding_id
       AND e.validation_status IN ('human_validated', 'deterministically_validated')
       AND NOT EXISTS (
           SELECT 1 FROM evidence_records newer WHERE newer.supersedes_id = e.id
       );

    IF v_supporting < 2 OR v_sessions < 2 THEN
        RAISE EXCEPTION
            'a confirmed diagnosis requires at least two independent validated supporting evidence records'
            USING ERRCODE = 'check_violation';
    END IF;

    IF v_contradicting > 0 THEN
        RAISE EXCEPTION
            'a confirmed diagnosis cannot be based on conflicting validated evidence'
            USING ERRCODE = 'check_violation';
    END IF;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_diagnostic_finding()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM quira_check_diagnostic_confirmation(NEW.id);
    RETURN NULL;
END;
$$;

CREATE OR REPLACE FUNCTION quira_validate_diagnostic_evidence()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM quira_check_diagnostic_confirmation(NEW.finding_id);
    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER diagnostic_findings_validate
AFTER INSERT OR UPDATE OF status ON diagnostic_findings
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION quira_validate_diagnostic_finding();

CREATE CONSTRAINT TRIGGER diagnostic_finding_evidence_validate
AFTER INSERT OR UPDATE ON diagnostic_finding_evidence
DEFERRABLE INITIALLY DEFERRED
FOR EACH ROW EXECUTE FUNCTION quira_validate_diagnostic_evidence();

-- ---------------------------------------------------------------------------
-- Derived views. These are not mutable learner state.
-- ---------------------------------------------------------------------------

CREATE VIEW v_objective_evidence_summary AS
SELECT
    e.learner_id,
    e.objective_id,
    count(*) FILTER (
        WHERE e.classification = 'demonstrated_competence'
          AND e.validation_status IN ('human_validated', 'deterministically_validated')
    )::integer AS demonstrated_count,
    count(*) FILTER (
        WHERE e.classification = 'identified_gap'
          AND e.validation_status IN ('human_validated', 'deterministically_validated')
    )::integer AS identified_gap_count,
    count(*) FILTER (
        WHERE e.classification = 'insufficient_evidence'
    )::integer AS insufficient_count,
    count(*) FILTER (WHERE e.direction = 'supports')::integer AS supporting_count,
    count(*) FILTER (WHERE e.direction = 'contradicts')::integer AS contradicting_count,
    CASE
        WHEN count(*) FILTER (WHERE e.direction = 'supports') > 0
         AND count(*) FILTER (WHERE e.direction = 'contradicts') > 0
            THEN 'conflicting_evidence'
        WHEN count(*) FILTER (
            WHERE e.classification = 'demonstrated_competence'
              AND e.validation_status IN ('human_validated', 'deterministically_validated')
        ) > 0 THEN 'demonstrated_competence'
        WHEN count(*) FILTER (
            WHERE e.classification = 'identified_gap'
              AND e.validation_status IN ('human_validated', 'deterministically_validated')
        ) > 0 THEN 'identified_gap'
        ELSE 'insufficient_evidence'
    END AS standing,
    max(e.recorded_at) AS last_recorded_at,
    array_agg(e.id ORDER BY e.recorded_at) AS evidence_ids
FROM evidence_records e
WHERE NOT EXISTS (
    SELECT 1 FROM evidence_records newer WHERE newer.supersedes_id = e.id
)
GROUP BY e.learner_id, e.objective_id;

CREATE VIEW v_latest_mastery_evaluation AS
SELECT DISTINCT ON (learner_id, objective_id)
    id,
    learner_id,
    objective_id,
    status,
    rationale,
    policy_version,
    evaluated_at
FROM mastery_evaluations
ORDER BY learner_id, objective_id, evaluated_at DESC, created_at DESC;

-- ---------------------------------------------------------------------------
-- Append-only enforcement. Corrections must be new records.
-- ---------------------------------------------------------------------------

CREATE TRIGGER question_versions_append_only
BEFORE UPDATE OR DELETE ON question_versions
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER assessment_criteria_append_only
BEFORE UPDATE OR DELETE ON assessment_criteria
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER response_interpretations_append_only
BEFORE UPDATE OR DELETE ON response_interpretations
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER evidence_records_append_only
BEFORE UPDATE OR DELETE ON evidence_records
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER hypothesis_evidence_append_only
BEFORE UPDATE OR DELETE ON hypothesis_evidence
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER diagnostic_finding_evidence_append_only
BEFORE UPDATE OR DELETE ON diagnostic_finding_evidence
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER mastery_evaluations_append_only
BEFORE UPDATE OR DELETE ON mastery_evaluations
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER mastery_dimension_evaluations_append_only
BEFORE UPDATE OR DELETE ON mastery_dimension_evaluations
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER mastery_evidence_append_only
BEFORE UPDATE OR DELETE ON mastery_evidence
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER entity_status_transitions_append_only
BEFORE UPDATE OR DELETE ON entity_status_transitions
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER audit_events_append_only
BEFORE UPDATE OR DELETE ON audit_events
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

CREATE TRIGGER responses_reject_delete
BEFORE DELETE ON responses
FOR EACH ROW EXECUTE FUNCTION quira_reject_mutation();

-- ---------------------------------------------------------------------------
-- Phase marker.
-- ---------------------------------------------------------------------------

INSERT INTO app_metadata (key, value)
VALUES ('schema_stage', 'phase_2_domain_foundation')
ON CONFLICT (key) DO UPDATE
SET value = EXCLUDED.value,
    updated_at = now();
