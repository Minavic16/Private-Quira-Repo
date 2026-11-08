//! The seven educational edge cases that Phase 2 must preserve.
//!
//! These are integration tests over the public domain API. They are not
//! database tests; the schema contract is covered separately. The cases are
//! deliberately about educational meaning rather than payload shape.

use quira_api::domain::{
    DomainError,
    assessment::{
        AcceptableAnswer, AssessmentCriterion, AssessmentPurpose, Question, QuestionStatus,
        QuestionType, QuestionVersion,
    },
    curriculum::CognitiveDemand,
    diagnosis::{DiagnosticFinding, FindingType},
    evidence::{
        EvidenceBasis, EvidenceClassification, EvidenceConditions, EvidenceDirection,
        EvidenceRecord, EvidenceSpec, EvidenceSummary, ObjectiveStanding,
    },
    ids::{EntityId, IdempotencyKey},
    mastery::{
        DimensionEvaluationStatus, MasteryCriterion, MasteryDimension, MasteryEvaluation,
        MasteryStatus,
    },
    provenance::{Confidence, OriginKind, Provenance, ValidationStatus},
    response::{QuestionResponse, ResponseStatus},
};

#[allow(clippy::too_many_arguments)]
fn evidence_with_context(
    learner_id: &EntityId,
    objective_id: &EntityId,
    session_id: &EntityId,
    dimension: MasteryDimension,
    classification: EvidenceClassification,
    direction: EvidenceDirection,
    delay: Option<i64>,
    transfer_context: Option<String>,
    context_label: Option<&str>,
) -> EvidenceRecord {
    let conditions = EvidenceConditions {
        context_label: context_label.map(str::to_owned),
        ..EvidenceConditions::default()
    };

    EvidenceRecord::new(EvidenceSpec {
        id: EntityId::generate(),
        learner_id: learner_id.clone(),
        objective_id: objective_id.clone(),
        learning_session_id: Some(session_id.clone()),
        response_id: Some(EntityId::generate()),
        interpretation_id: None,
        dimension,
        classification,
        direction,
        basis: EvidenceBasis::MultipleObservations,
        validation_status: ValidationStatus::DeterministicallyValidated,
        confidence: None,
        conditions,
        delay_since_instruction_seconds: delay,
        transfer_context,
        rationale: "Two or more observed performances were reviewed together.".to_owned(),
        provenance: Provenance::deterministic("quira.evidence.v1", "2026-10-30T12:00:00Z"),
        recorded_at: "2026-10-30T12:00:00Z".to_owned(),
        supersedes_id: None,
    })
    .expect("fixture evidence should satisfy the domain contract")
}

#[allow(clippy::too_many_arguments)]
fn evidence(
    learner_id: &EntityId,
    objective_id: &EntityId,
    session_id: &EntityId,
    dimension: MasteryDimension,
    classification: EvidenceClassification,
    direction: EvidenceDirection,
    delay: Option<i64>,
    transfer_context: Option<String>,
) -> EvidenceRecord {
    evidence_with_context(
        learner_id,
        objective_id,
        session_id,
        dimension,
        classification,
        direction,
        delay,
        transfer_context,
        None,
    )
}

fn criterion(
    objective_id: &EntityId,
    dimension: MasteryDimension,
    required_evidence_count: u32,
    required_distinct_sessions: u32,
    minimum_delay_seconds: Option<i64>,
    requires_transfer_context: bool,
) -> MasteryCriterion {
    MasteryCriterion::new(
        objective_id.clone(),
        dimension,
        "Criterion used to exercise an educational edge case.",
        required_evidence_count,
        required_distinct_sessions,
        minimum_delay_seconds,
        requires_transfer_context,
        "mastery-policy-v1",
    )
    .expect("fixture criterion should be valid")
}

fn evaluate(
    learner_id: &EntityId,
    objective_id: &EntityId,
    criterion: &MasteryCriterion,
    evidence: &[EvidenceRecord],
) -> MasteryEvaluation {
    MasteryEvaluation::evaluate(
        EntityId::generate(),
        learner_id.clone(),
        objective_id.clone(),
        std::slice::from_ref(criterion),
        evidence,
        "mastery-policy-v1",
        "2026-10-30T13:00:00Z",
    )
    .expect("evaluation should run")
}

#[test]
fn one_wrong_answer_is_insufficient_evidence_and_never_a_confirmed_gap() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();
    let record = EvidenceRecord::from_single_observation(
        EntityId::generate(),
        learner_id.clone(),
        objective_id.clone(),
        EntityId::generate(),
        EntityId::generate(),
        MasteryDimension::ProceduralCompetence,
        false,
        EvidenceConditions::default(),
        "2026-10-30T12:00:00Z".to_owned(),
    )
    .expect("a single observation may be recorded");

    assert_eq!(
        record.classification,
        EvidenceClassification::InsufficientEvidence
    );
    assert_eq!(record.direction, EvidenceDirection::Contradicts);

    let summary = EvidenceSummary::summarize(&learner_id, &objective_id, &[record]);
    assert_eq!(summary.standing, ObjectiveStanding::InsufficientEvidence);
    assert_eq!(summary.identified_gap_count, 0);
    assert_eq!(summary.insufficient_count, 1);
}

#[test]
fn a_correct_answer_to_a_difficult_question_does_not_establish_understanding() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();

    let version = QuestionVersion::publish(
        EntityId::generate(),
        EntityId::generate(),
        objective_id.clone(),
        1,
        "A novel three-step problem using an unfamiliar representation.",
        QuestionType::ExtendedResponse,
        AssessmentPurpose::Diagnostic,
        "An explanation of why the method applies, not only the final value.",
        vec![
            AssessmentCriterion::new(
                MasteryDimension::ConceptualUnderstanding,
                "Explains the decision at each step.",
                true,
                1,
            )
            .expect("assessment criterion"),
        ],
        vec![AcceptableAnswer::Rubric {
            description: "A complete explanation with a justified method.".to_owned(),
        }],
        CognitiveDemand::Create,
        5,
        "The task combines an unfamiliar representation with independent reasoning.",
        "2026-10-30T12:00:00Z",
        "a".repeat(64),
        None,
    )
    .expect("difficult question version");

    let observation = EvidenceRecord::from_single_observation(
        EntityId::generate(),
        learner_id.clone(),
        objective_id.clone(),
        EntityId::generate(),
        EntityId::generate(),
        MasteryDimension::ConceptualUnderstanding,
        true,
        EvidenceConditions::default(),
        "2026-10-30T12:00:00Z".to_owned(),
    )
    .expect("a correct observation may be recorded");

    assert_eq!(version.task_complexity, 5);
    assert_eq!(
        observation.classification,
        EvidenceClassification::InsufficientEvidence
    );

    let criterion = criterion(
        &objective_id,
        MasteryDimension::ConceptualUnderstanding,
        1,
        1,
        None,
        false,
    );
    let evaluation = evaluate(&learner_id, &objective_id, &criterion, &[observation]);

    assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
    assert!(!evaluation.status.is_mastered());
}

#[test]
fn competence_in_one_context_stays_distinct_from_struggle_in_another() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();

    let routine_support = [
        evidence_with_context(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
            Some("routine_symbolic"),
        ),
        evidence_with_context(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
            Some("routine_symbolic"),
        ),
    ];
    let unfamiliar_struggle = [
        evidence_with_context(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
            None,
            None,
            Some("unfamiliar_word_problem"),
        ),
        evidence_with_context(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
            None,
            None,
            Some("unfamiliar_word_problem"),
        ),
    ];

    assert!(
        routine_support
            .iter()
            .all(|record| record.conditions.context_label.as_deref() == Some("routine_symbolic"))
    );
    assert!(unfamiliar_struggle.iter().all(|record| {
        record.conditions.context_label.as_deref() == Some("unfamiliar_word_problem")
    }));

    let all: Vec<EvidenceRecord> = routine_support
        .iter()
        .chain(unfamiliar_struggle.iter())
        .cloned()
        .collect();
    let summary = EvidenceSummary::summarize(&learner_id, &objective_id, &all);

    assert_eq!(summary.standing, ObjectiveStanding::ConflictingEvidence);
    assert_eq!(summary.demonstrated_count, 2);
    assert_eq!(summary.identified_gap_count, 2);
    assert_eq!(summary.evidence_ids.len(), 4);

    let criterion = criterion(
        &objective_id,
        MasteryDimension::Application,
        2,
        2,
        None,
        false,
    );
    let evaluation = evaluate(&learner_id, &objective_id, &criterion, &all);

    assert_eq!(evaluation.status, MasteryStatus::ConflictingEvidence);
    assert_eq!(
        evaluation.dimension_evaluations[0].status,
        DimensionEvaluationStatus::ConflictingEvidence
    );
    assert!(!evaluation.status.is_mastered());
}

#[test]
fn revising_a_question_does_not_change_historical_assessment_records() {
    let objective_id = EntityId::generate();
    let mut question = Question::new(
        EntityId::generate(),
        objective_id.clone(),
        "quadratic-transfer-1",
    )
    .expect("question");

    let criteria = || {
        vec![
            AssessmentCriterion::new(
                MasteryDimension::ConceptualUnderstanding,
                "Explains why both roots satisfy the equation.",
                true,
                1,
            )
            .expect("assessment criterion"),
        ]
    };
    let answers = || {
        vec![AcceptableAnswer::OneOf {
            values: vec!["x = 2 or x = 3".to_owned(), "x = 3 or x = 2".to_owned()],
        }]
    };

    let first = QuestionVersion::publish(
        EntityId::generate(),
        question.id.clone(),
        objective_id.clone(),
        1,
        "Solve x^2 - 5x + 6 = 0 and explain the result.",
        QuestionType::ShortAnswer,
        AssessmentPurpose::Formative,
        "Evidence that the learner can solve and explain.",
        criteria(),
        answers(),
        CognitiveDemand::Apply,
        3,
        "Requires factoring and interpreting both roots.",
        "2026-10-30T12:00:00Z",
        "a".repeat(64),
        None,
    )
    .expect("first version");

    question.submit_for_review().expect("review");
    question
        .publish(first.id.clone())
        .expect("first publication");

    let mut response = QuestionResponse::new_draft(
        EntityId::generate(),
        EntityId::generate(),
        EntityId::generate(),
        None,
        first.id.clone(),
        1,
        Some("x = 2 or x = 3".to_owned()),
        Vec::new(),
        Some(3),
        IdempotencyKey::parse("client-mutation-0007").expect("idempotency key"),
        None,
    )
    .expect("response draft");
    response
        .submit("2026-10-30T12:10:00Z")
        .expect("response submission");

    question.revise().expect("reopen for revision");
    assert_eq!(question.status, QuestionStatus::InReview);

    let second = QuestionVersion::publish(
        EntityId::generate(),
        question.id.clone(),
        objective_id,
        2,
        "Solve 2x^2 - 10x + 12 = 0 and explain why the roots are unchanged.",
        QuestionType::ShortAnswer,
        AssessmentPurpose::Formative,
        "Evidence that the learner can solve and explain.",
        criteria(),
        answers(),
        CognitiveDemand::Apply,
        3,
        "Requires factoring and interpreting both roots.",
        "2026-10-31T12:00:00Z",
        "b".repeat(64),
        Some(first.id.clone()),
    )
    .expect("second version");

    question
        .publish(second.id.clone())
        .expect("second publication");

    assert_eq!(question.published_version_id, Some(second.id.clone()));
    assert_eq!(second.supersedes_version_id, Some(first.id.clone()));
    assert_ne!(first.stem, second.stem);
    assert_ne!(first.content_hash, second.content_hash);

    // The historical response still points at the exact version presented.
    assert_eq!(response.question_version_id(), &first.id);
    assert_eq!(response.status(), ResponseStatus::Submitted);
    assert_eq!(response.submitted_at(), Some("2026-10-30T12:10:00Z"));
}

#[test]
fn conflicting_evidence_blocks_mastery_and_requires_investigation() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();
    let criterion = criterion(
        &objective_id,
        MasteryDimension::Application,
        2,
        2,
        None,
        false,
    );
    let supporting = evidence(
        &learner_id,
        &objective_id,
        &EntityId::generate(),
        MasteryDimension::Application,
        EvidenceClassification::DemonstratedCompetence,
        EvidenceDirection::Supports,
        None,
        None,
    );
    let contradicting = evidence(
        &learner_id,
        &objective_id,
        &EntityId::generate(),
        MasteryDimension::Application,
        EvidenceClassification::IdentifiedGap,
        EvidenceDirection::Contradicts,
        None,
        None,
    );

    let summary = EvidenceSummary::summarize(
        &learner_id,
        &objective_id,
        &[supporting.clone(), contradicting.clone()],
    );
    assert_eq!(summary.standing, ObjectiveStanding::ConflictingEvidence);

    let evaluation = evaluate(
        &learner_id,
        &objective_id,
        &criterion,
        &[supporting, contradicting],
    );
    assert_eq!(evaluation.status, MasteryStatus::ConflictingEvidence);
    assert!(!evaluation.status.is_mastered());
}

#[test]
fn repeated_answers_in_one_session_do_not_satisfy_independence() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();
    let session_id = EntityId::generate();
    let criterion = criterion(
        &objective_id,
        MasteryDimension::ProceduralCompetence,
        2,
        2,
        None,
        false,
    );
    let first = evidence(
        &learner_id,
        &objective_id,
        &session_id,
        MasteryDimension::ProceduralCompetence,
        EvidenceClassification::DemonstratedCompetence,
        EvidenceDirection::Supports,
        None,
        None,
    );
    let second = evidence(
        &learner_id,
        &objective_id,
        &session_id,
        MasteryDimension::ProceduralCompetence,
        EvidenceClassification::DemonstratedCompetence,
        EvidenceDirection::Supports,
        None,
        None,
    );

    let evaluation = evaluate(&learner_id, &objective_id, &criterion, &[first, second]);

    assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
    assert_eq!(
        evaluation.dimension_evaluations[0].status,
        DimensionEvaluationStatus::InsufficientEvidence
    );
    assert_eq!(
        evaluation.dimension_evaluations[0].distinct_session_count,
        1
    );
}

#[test]
fn immediate_performance_is_not_retention_evidence() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();
    let week = 7 * 24 * 60 * 60;

    let mut missing_delay = EvidenceSpec {
        id: EntityId::generate(),
        learner_id: learner_id.clone(),
        objective_id: objective_id.clone(),
        learning_session_id: Some(EntityId::generate()),
        response_id: Some(EntityId::generate()),
        interpretation_id: None,
        dimension: MasteryDimension::Retention,
        classification: EvidenceClassification::DemonstratedCompetence,
        direction: EvidenceDirection::Supports,
        basis: EvidenceBasis::MultipleObservations,
        validation_status: ValidationStatus::DeterministicallyValidated,
        confidence: None,
        conditions: EvidenceConditions::default(),
        delay_since_instruction_seconds: None,
        transfer_context: None,
        rationale: "A delayed retention check.".to_owned(),
        provenance: Provenance::deterministic("quira.evidence.v1", "2026-10-30T12:00:00Z"),
        recorded_at: "2026-10-30T12:00:00Z".to_owned(),
        supersedes_id: None,
    };
    assert!(matches!(
        EvidenceRecord::new(missing_delay.clone()),
        Err(DomainError::Invalid {
            field: "delay_since_instruction_seconds",
            ..
        })
    ));
    missing_delay.delay_since_instruction_seconds = Some(0);

    let immediate = EvidenceRecord::new(missing_delay)
        .expect("an immediate retention observation is recordable but weak");
    let criterion = criterion(
        &objective_id,
        MasteryDimension::Retention,
        2,
        2,
        Some(week),
        false,
    );

    let evaluation = evaluate(&learner_id, &objective_id, &criterion, &[immediate]);

    assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
    assert!(!evaluation.status.is_mastered());
}

#[test]
fn transfer_is_a_separate_dimension_and_requires_a_different_context() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();

    let error = MasteryCriterion::new(
        objective_id.clone(),
        MasteryDimension::Transfer,
        "Apply the idea in an unfamiliar representation.",
        2,
        2,
        None,
        false,
        "mastery-policy-v1",
    )
    .expect_err("transfer criteria must require a different context");
    assert!(matches!(
        error,
        DomainError::Invalid {
            field: "requires_transfer_context",
            ..
        }
    ));

    let criterion = criterion(&objective_id, MasteryDimension::Transfer, 1, 1, None, true);
    let conceptual = evidence(
        &learner_id,
        &objective_id,
        &EntityId::generate(),
        MasteryDimension::ConceptualUnderstanding,
        EvidenceClassification::DemonstratedCompetence,
        EvidenceDirection::Supports,
        None,
        None,
    );

    let evaluation = evaluate(&learner_id, &objective_id, &criterion, &[conceptual]);
    assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
}

#[test]
fn ai_conclusions_remain_provisional_until_human_validation() {
    let learner_id = EntityId::generate();
    let objective_id = EntityId::generate();
    let ai_provenance = Provenance::ai(
        "provider-a",
        "model-b",
        "quira.ai.interpretation.v1",
        Some("prompt-v1".to_owned()),
        "2026-10-30T12:00:00Z",
    )
    .expect("AI provenance requires provider and model");

    let mut spec = EvidenceSpec {
        id: EntityId::generate(),
        learner_id: learner_id.clone(),
        objective_id: objective_id.clone(),
        learning_session_id: Some(EntityId::generate()),
        response_id: Some(EntityId::generate()),
        interpretation_id: None,
        dimension: MasteryDimension::ConceptualUnderstanding,
        classification: EvidenceClassification::DemonstratedCompetence,
        direction: EvidenceDirection::Supports,
        basis: EvidenceBasis::DiagnosticInvestigation,
        validation_status: ValidationStatus::StructurallyValidated,
        confidence: Some(Confidence::new(0.82).expect("confidence")),
        conditions: EvidenceConditions::default(),
        delay_since_instruction_seconds: None,
        transfer_context: None,
        rationale: "The model interpreted the explanation as competent.".to_owned(),
        provenance: ai_provenance.clone(),
        recorded_at: "2026-10-30T12:00:00Z".to_owned(),
        supersedes_id: None,
    };

    let error = EvidenceRecord::new(spec.clone())
        .expect_err("structurally valid AI output is not a human-validated conclusion");
    assert_eq!(error, DomainError::UnvalidatedAiConclusion);

    spec.validation_status = ValidationStatus::HumanValidated;
    let validated =
        EvidenceRecord::new(spec).expect("human validation makes the conclusion usable");
    assert_eq!(validated.provenance.origin, OriginKind::Ai);

    let mut finding = DiagnosticFinding::provisional(
        EntityId::generate(),
        learner_id.clone(),
        objective_id.clone(),
        None,
        FindingType::Misconception,
        "Possible sign error.",
        "The model proposed a hypothesis.",
        Some(Confidence::new(0.4).expect("confidence")),
        ValidationStatus::StructurallyValidated,
        ai_provenance,
        "2026-10-30T12:00:00Z",
    )
    .expect("provisional finding");
    let first = evidence(
        &learner_id,
        &objective_id,
        &EntityId::generate(),
        MasteryDimension::ProceduralCompetence,
        EvidenceClassification::IdentifiedGap,
        EvidenceDirection::Contradicts,
        None,
        None,
    );
    let second = evidence(
        &learner_id,
        &objective_id,
        &EntityId::generate(),
        MasteryDimension::ProceduralCompetence,
        EvidenceClassification::IdentifiedGap,
        EvidenceDirection::Contradicts,
        None,
        None,
    );

    let error = finding
        .confirm(
            ValidationStatus::DeterministicallyValidated,
            &[first, second],
            "2026-10-30T13:00:00Z",
        )
        .expect_err("an AI finding still needs human validation");
    assert_eq!(error, DomainError::UnvalidatedAiConclusion);
}
