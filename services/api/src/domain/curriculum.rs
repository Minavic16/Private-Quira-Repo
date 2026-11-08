use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_max_chars, require_non_empty, require_range},
    ids::EntityId,
    provenance::{Confidence, Provenance},
};

/// Bloom's revised taxonomy describes the cognitive process demanded by an
/// objective. It is deliberately not a difficulty scale and never a mastery
/// percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CognitiveDemand {
    Remember,
    Understand,
    Apply,
    Analyze,
    Evaluate,
    Create,
}

impl CognitiveDemand {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Remember => "remember",
            Self::Understand => "understand",
            Self::Apply => "apply",
            Self::Analyze => "analyze",
            Self::Evaluate => "evaluate",
            Self::Create => "create",
        }
    }
}

/// Whether a curriculum relationship is directly supported by a source,
/// inferred by a human or agent, or not yet verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlignmentStatus {
    Verified,
    Inferred,
    Unverified,
}

impl AlignmentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Inferred => "inferred",
            Self::Unverified => "unverified",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurriculumSourceType {
    Syllabus,
    Textbook,
    Dataset,
    Paper,
    LegacyDataset,
    CdgExport,
    Other,
}

impl CurriculumSourceType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Syllabus => "syllabus",
            Self::Textbook => "textbook",
            Self::Dataset => "dataset",
            Self::Paper => "paper",
            Self::LegacyDataset => "legacy_dataset",
            Self::CdgExport => "cdg_export",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurriculumSource {
    pub id: EntityId,
    pub source_key: String,
    pub title: String,
    pub publisher: Option<String>,
    pub source_type: CurriculumSourceType,
    pub version: Option<String>,
    pub retrieved_at: Option<String>,
    pub content_hash: Option<String>,
    pub license_note: Option<String>,
}

impl CurriculumSource {
    pub fn new(
        id: EntityId,
        source_key: impl Into<String>,
        title: impl Into<String>,
        source_type: CurriculumSourceType,
    ) -> Result<Self, DomainError> {
        let source_key = source_key.into();
        let title = title.into();
        require_non_empty("source_key", &source_key)?;
        require_non_empty("title", &title)?;
        require_max_chars("source_key", &source_key, 160)?;
        Ok(Self {
            id,
            source_key,
            title,
            publisher: None,
            source_type,
            version: None,
            retrieved_at: None,
            content_hash: None,
            license_note: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subject {
    pub id: EntityId,
    pub code: String,
    pub title: String,
    pub description: String,
    pub exam_context: Option<String>,
    pub alignment_status: AlignmentStatus,
    pub cdg_subject_id: Option<String>,
    pub source_id: Option<EntityId>,
}

impl Subject {
    pub fn new(
        id: EntityId,
        code: impl Into<String>,
        title: impl Into<String>,
        alignment_status: AlignmentStatus,
    ) -> Result<Self, DomainError> {
        let code = code.into();
        let title = title.into();
        require_non_empty("code", &code)?;
        require_non_empty("title", &title)?;
        require_max_chars("code", &code, 80)?;
        require_max_chars("title", &title, 240)?;
        Ok(Self {
            id,
            code,
            title,
            description: String::new(),
            exam_context: None,
            alignment_status,
            cdg_subject_id: None,
            source_id: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub id: EntityId,
    pub subject_id: EntityId,
    pub parent_topic_id: Option<EntityId>,
    pub code: String,
    pub title: String,
    pub description: String,
    pub display_order: i32,
    pub alignment_status: AlignmentStatus,
    pub cdg_ref: Option<String>,
}

impl Topic {
    pub fn new(
        id: EntityId,
        subject_id: EntityId,
        code: impl Into<String>,
        title: impl Into<String>,
        display_order: i32,
        alignment_status: AlignmentStatus,
    ) -> Result<Self, DomainError> {
        let code = code.into();
        let title = title.into();
        require_non_empty("code", &code)?;
        require_non_empty("title", &title)?;
        require_max_chars("code", &code, 120)?;
        require_max_chars("title", &title, 240)?;
        require_range("display_order", display_order, 0, 1_000_000)?;
        Ok(Self {
            id,
            subject_id,
            parent_topic_id: None,
            code,
            title,
            description: String::new(),
            display_order,
            alignment_status,
            cdg_ref: None,
        })
    }

    /// A topic may be nested, but it must belong to the same subject and may
    /// not be its own parent. The database enforces the same rule.
    pub fn with_parent(&mut self, parent: &Topic) -> Result<(), DomainError> {
        if parent.id == self.id {
            return Err(DomainError::Invalid {
                field: "parent_topic_id",
                reason: "a topic cannot be its own parent".to_owned(),
            });
        }
        if parent.subject_id != self.subject_id {
            return Err(DomainError::Invalid {
                field: "parent_topic_id",
                reason: "a parent topic must belong to the same subject".to_owned(),
            });
        }
        self.parent_topic_id = Some(parent.id.clone());
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningObjective {
    pub id: EntityId,
    pub topic_id: EntityId,
    pub code: String,
    pub statement: String,
    pub description: String,
    pub cognitive_demand: CognitiveDemand,
    /// Task complexity is a property of the task, distinct from Bloom's
    /// cognitive process and from a learner's experienced difficulty.
    pub task_complexity: u8,
    pub complexity_rationale: String,
    pub alignment_status: AlignmentStatus,
    pub cdg_ref: Option<String>,
}

impl LearningObjective {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        topic_id: EntityId,
        code: impl Into<String>,
        statement: impl Into<String>,
        cognitive_demand: CognitiveDemand,
        task_complexity: u8,
        complexity_rationale: impl Into<String>,
        alignment_status: AlignmentStatus,
    ) -> Result<Self, DomainError> {
        let code = code.into();
        let statement = statement.into();
        let complexity_rationale = complexity_rationale.into();
        require_non_empty("code", &code)?;
        require_non_empty("statement", &statement)?;
        require_non_empty("complexity_rationale", &complexity_rationale)?;
        require_max_chars("code", &code, 120)?;
        require_max_chars("statement", &statement, 2_000)?;
        require_range("task_complexity", task_complexity, 1, 5)?;
        Ok(Self {
            id,
            topic_id,
            code,
            statement,
            description: String::new(),
            cognitive_demand,
            task_complexity,
            complexity_rationale,
            alignment_status,
            cdg_ref: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Competency {
    pub id: EntityId,
    pub code: String,
    pub title: String,
    pub description: String,
    pub alignment_status: AlignmentStatus,
}

impl Competency {
    pub fn new(
        id: EntityId,
        code: impl Into<String>,
        title: impl Into<String>,
        alignment_status: AlignmentStatus,
    ) -> Result<Self, DomainError> {
        let code = code.into();
        let title = title.into();
        require_non_empty("code", &code)?;
        require_non_empty("title", &title)?;
        require_max_chars("code", &code, 120)?;
        require_max_chars("title", &title, 240)?;
        Ok(Self {
            id,
            code,
            title,
            description: String::new(),
            alignment_status,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisitePurpose {
    Execute,
    Understand,
}

impl PrerequisitePurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Execute => "execute",
            Self::Understand => "understand",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteScope {
    AllRelevantMethods,
    SpecificMethod,
    SpecificTaskModel,
}

impl PrerequisiteScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllRelevantMethods => "all_relevant_methods",
            Self::SpecificMethod => "specific_method",
            Self::SpecificTaskModel => "specific_task_model",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteOrigin {
    Asserted,
    Derived,
}

impl PrerequisiteOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asserted => "asserted",
            Self::Derived => "derived",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectivePrerequisite {
    pub objective_id: EntityId,
    pub prerequisite_objective_id: EntityId,
    pub purpose: PrerequisitePurpose,
    pub scope: PrerequisiteScope,
    pub scope_ref: Option<String>,
    pub origin: PrerequisiteOrigin,
    pub mapping_status: AlignmentStatus,
    pub rationale: String,
}

impl ObjectivePrerequisite {
    pub fn new(
        objective_id: EntityId,
        prerequisite_objective_id: EntityId,
        purpose: PrerequisitePurpose,
        scope: PrerequisiteScope,
        origin: PrerequisiteOrigin,
        mapping_status: AlignmentStatus,
        rationale: impl Into<String>,
    ) -> Result<Self, DomainError> {
        if objective_id == prerequisite_objective_id {
            return Err(DomainError::Invalid {
                field: "prerequisite_objective_id",
                reason: "an objective cannot be its own prerequisite".to_owned(),
            });
        }
        let rationale = rationale.into();
        require_non_empty("rationale", &rationale)?;
        if purpose == PrerequisitePurpose::Execute
            && scope != PrerequisiteScope::AllRelevantMethods
            && origin != PrerequisiteOrigin::Derived
        {
            return Err(DomainError::Invalid {
                field: "origin",
                reason: "an execute prerequisite scoped to a method or task model must be derived"
                    .to_owned(),
            });
        }
        Ok(Self {
            objective_id,
            prerequisite_objective_id,
            purpose,
            scope,
            scope_ref: None,
            origin,
            mapping_status,
            rationale,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalCurriculumRef {
    Subject(EntityId),
    Topic(EntityId),
    LearningObjective(EntityId),
    Competency(EntityId),
    Question(EntityId),
    Misconception(EntityId),
}

/// Provenance-aware link between a local Quira entity and an external CDG
/// record. The external export is not copied into Quira's tables; this record
/// preserves what was mapped and how confidently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalCurriculumRef {
    pub id: EntityId,
    pub source_id: EntityId,
    pub external_entity_type: String,
    pub external_id: String,
    pub local: LocalCurriculumRef,
    pub mapping_status: AlignmentStatus,
    pub confidence: Option<Confidence>,
    pub provenance: Provenance,
}

impl ExternalCurriculumRef {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        source_id: EntityId,
        external_entity_type: impl Into<String>,
        external_id: impl Into<String>,
        local: LocalCurriculumRef,
        mapping_status: AlignmentStatus,
        confidence: Option<Confidence>,
        provenance: Provenance,
    ) -> Result<Self, DomainError> {
        let external_entity_type = external_entity_type.into();
        let external_id = external_id.into();
        require_non_empty("external_entity_type", &external_entity_type)?;
        require_non_empty("external_id", &external_id)?;
        provenance.validate()?;
        if mapping_status == AlignmentStatus::Verified && confidence.is_none() {
            // Verification is a claim; it must carry an explicit basis. A
            // confidence of 1.0 is still a statement, not an absence of data.
            return Err(DomainError::Invalid {
                field: "confidence",
                reason: "verified mappings require an explicit confidence".to_owned(),
            });
        }
        Ok(Self {
            id,
            source_id,
            external_entity_type,
            external_id,
            local,
            mapping_status,
            confidence,
            provenance,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::provenance::{OriginKind, Provenance};

    #[test]
    fn bloom_and_task_complexity_remain_independent() {
        let objective = LearningObjective::new(
            EntityId::generate(),
            EntityId::generate(),
            "OBJ-1",
            "Recall a definition.",
            CognitiveDemand::Remember,
            5,
            "The task uses an unfamiliar multi-step representation.",
            AlignmentStatus::Inferred,
        )
        .expect("objective should be valid");

        assert_eq!(objective.cognitive_demand, CognitiveDemand::Remember);
        assert_eq!(objective.task_complexity, 5);
    }

    #[test]
    fn self_prerequisites_are_rejected() {
        let id = EntityId::generate();
        let error = ObjectivePrerequisite::new(
            id.clone(),
            id,
            PrerequisitePurpose::Understand,
            PrerequisiteScope::AllRelevantMethods,
            PrerequisiteOrigin::Asserted,
            AlignmentStatus::Inferred,
            "Same objective.",
        )
        .expect_err("self prerequisite must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "prerequisite_objective_id",
                ..
            }
        ));
    }

    #[test]
    fn method_scoped_execute_prerequisites_must_be_derived() {
        let error = ObjectivePrerequisite::new(
            EntityId::generate(),
            EntityId::generate(),
            PrerequisitePurpose::Execute,
            PrerequisiteScope::SpecificMethod,
            PrerequisiteOrigin::Asserted,
            AlignmentStatus::Verified,
            "Hand asserted.",
        )
        .expect_err("asserted method-scoped execute prerequisite must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "origin",
                ..
            }
        ));
    }

    #[test]
    fn parent_topics_must_share_a_subject() {
        let subject = EntityId::generate();
        let other_subject = EntityId::generate();
        let parent = Topic::new(
            EntityId::generate(),
            subject.clone(),
            "T-1",
            "Parent",
            1,
            AlignmentStatus::Verified,
        )
        .expect("parent should be valid");
        let mut child = Topic::new(
            EntityId::generate(),
            other_subject,
            "T-2",
            "Child",
            2,
            AlignmentStatus::Verified,
        )
        .expect("child should be valid");

        assert!(child.with_parent(&parent).is_err());
    }

    #[test]
    fn verified_external_mappings_need_confidence_and_provenance() {
        let provenance = Provenance::new(
            OriginKind::Human,
            None,
            None,
            "quira.cdg.mapping.v1",
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect("provenance should be valid");
        let error = ExternalCurriculumRef::new(
            EntityId::generate(),
            EntityId::generate(),
            "KnowledgeComponent",
            "kc.algebraic_expressions",
            LocalCurriculumRef::LearningObjective(EntityId::generate()),
            AlignmentStatus::Verified,
            None,
            provenance,
        )
        .expect_err("verified mapping without confidence must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "confidence",
                ..
            }
        ));
    }

    #[test]
    fn inferred_mappings_are_distinguishable_from_verified_ones() {
        let provenance = Provenance::human("quira.cdg.mapping.v1", "2026-10-30T12:00:00Z");
        let reference = ExternalCurriculumRef::new(
            EntityId::generate(),
            EntityId::generate(),
            "KnowledgeComponent",
            "kc.algebraic_expressions",
            LocalCurriculumRef::LearningObjective(EntityId::generate()),
            AlignmentStatus::Inferred,
            Some(Confidence::new(0.6).expect("confidence")),
            provenance,
        )
        .expect("inferred mapping should be valid");

        assert_eq!(reference.mapping_status, AlignmentStatus::Inferred);
        assert_ne!(reference.mapping_status, AlignmentStatus::Verified);
    }

    #[test]
    fn objective_code_is_required() {
        let error = LearningObjective::new(
            EntityId::generate(),
            EntityId::generate(),
            " ",
            "Statement",
            CognitiveDemand::Understand,
            2,
            "Rationale",
            AlignmentStatus::Unverified,
        )
        .expect_err("blank code must fail");

        assert!(matches!(error, DomainError::Required { field: "code" }));
    }
}
