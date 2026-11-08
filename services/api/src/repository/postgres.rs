use async_trait::async_trait;
use deadpool_postgres::Pool;
use tokio_postgres::Row;

use crate::{
    domain::{
        curriculum::{
            AlignmentStatus, CognitiveDemand, Competency, LearningObjective, ObjectivePrerequisite,
            PrerequisiteOrigin, PrerequisitePurpose, PrerequisiteScope, Subject, Topic,
        },
        ids::EntityId,
        mastery::{MasteryCriterion, MasteryDimension},
        provenance::Confidence,
    },
    repository::{CurriculumRepository, ExternalRefRecord, RepositoryError},
};

/// Explicit-SQL adapter. Queries select UUIDs as text and cast parameters back
/// to `uuid`, so the crate does not need PostgreSQL type extensions merely to
/// move identifiers through the boundary.
#[derive(Clone)]
pub struct PostgresCurriculumRepository {
    pool: Pool,
}

impl PostgresCurriculumRepository {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CurriculumRepository for PostgresCurriculumRepository {
    async fn list_subjects(&self) -> Result<Vec<Subject>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id::text, code, title, description, exam_context, alignment_status,
                        cdg_subject_id, source_id::text
                   FROM subjects
                  WHERE archived_at IS NULL
                  ORDER BY title, id",
                &[],
            )
            .await?;
        rows.iter().map(subject_from_row).collect()
    }

    async fn get_subject(&self, id: &EntityId) -> Result<Option<Subject>, RepositoryError> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id::text, code, title, description, exam_context, alignment_status,
                        cdg_subject_id, source_id::text
                   FROM subjects
                  WHERE id = $1::uuid AND archived_at IS NULL",
                &[&id.as_str()],
            )
            .await?;
        row.as_ref().map(subject_from_row).transpose()
    }

    async fn list_topics(&self, subject_id: &EntityId) -> Result<Vec<Topic>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id::text, subject_id::text, parent_topic_id::text, code, title,
                        description, display_order, alignment_status, cdg_ref
                   FROM topics
                  WHERE subject_id = $1::uuid AND archived_at IS NULL
                  ORDER BY display_order, code, id",
                &[&subject_id.as_str()],
            )
            .await?;
        rows.iter().map(topic_from_row).collect()
    }

    async fn get_topic(&self, id: &EntityId) -> Result<Option<Topic>, RepositoryError> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id::text, subject_id::text, parent_topic_id::text, code, title,
                        description, display_order, alignment_status, cdg_ref
                   FROM topics
                  WHERE id = $1::uuid AND archived_at IS NULL",
                &[&id.as_str()],
            )
            .await?;
        row.as_ref().map(topic_from_row).transpose()
    }

    async fn list_objectives(
        &self,
        topic_id: &EntityId,
    ) -> Result<Vec<LearningObjective>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id::text, topic_id::text, code, statement, description,
                        cognitive_demand, task_complexity::integer, complexity_rationale,
                        alignment_status, cdg_ref
                   FROM learning_objectives
                  WHERE topic_id = $1::uuid AND archived_at IS NULL
                  ORDER BY code, id",
                &[&topic_id.as_str()],
            )
            .await?;
        rows.iter().map(objective_from_row).collect()
    }

    async fn get_objective(
        &self,
        id: &EntityId,
    ) -> Result<Option<LearningObjective>, RepositoryError> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT id::text, topic_id::text, code, statement, description,
                        cognitive_demand, task_complexity::integer, complexity_rationale,
                        alignment_status, cdg_ref
                   FROM learning_objectives
                  WHERE id = $1::uuid AND archived_at IS NULL",
                &[&id.as_str()],
            )
            .await?;
        row.as_ref().map(objective_from_row).transpose()
    }

    async fn list_prerequisites(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<ObjectivePrerequisite>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT objective_id::text, prerequisite_objective_id::text, purpose, scope,
                        scope_ref, origin, mapping_status, rationale
                   FROM objective_prerequisites
                  WHERE objective_id = $1::uuid
                  ORDER BY prerequisite_objective_id",
                &[&objective_id.as_str()],
            )
            .await?;

        rows.iter()
            .map(|row| {
                let objective_id =
                    EntityId::parse(row.get::<_, String>("objective_id")).map_err(|_| {
                        corrupt("objective_prerequisite", "objective_id", "invalid UUID")
                    })?;
                let prerequisite_objective_id = EntityId::parse(
                    row.get::<_, String>("prerequisite_objective_id"),
                )
                .map_err(|_| {
                    corrupt(
                        "objective_prerequisite",
                        "prerequisite_objective_id",
                        "invalid UUID",
                    )
                })?;

                Ok(ObjectivePrerequisite {
                    objective_id,
                    prerequisite_objective_id,
                    purpose: parse_purpose(row.get("purpose"))?,
                    scope: parse_scope(row.get("scope"))?,
                    scope_ref: row.get("scope_ref"),
                    origin: parse_origin(row.get("origin"))?,
                    mapping_status: parse_alignment(
                        "objective_prerequisite",
                        row.get("mapping_status"),
                    )?,
                    rationale: row.get("rationale"),
                })
            })
            .collect()
    }

    async fn list_mastery_criteria(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<MasteryCriterion>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT objective_id::text, dimension, criterion, required_evidence_count,
                        required_distinct_sessions, minimum_delay_seconds,
                        requires_transfer_context, policy_version
                   FROM mastery_criteria
                  WHERE objective_id = $1::uuid AND archived_at IS NULL
                  ORDER BY dimension, policy_version",
                &[&objective_id.as_str()],
            )
            .await?;

        rows.iter()
            .map(|row| {
                let objective_id = EntityId::parse(row.get::<_, String>("objective_id"))
                    .map_err(|_| corrupt("mastery_criterion", "objective_id", "invalid UUID"))?;
                let required_evidence_count: i32 = row.get("required_evidence_count");
                let required_distinct_sessions: i32 = row.get("required_distinct_sessions");

                Ok(MasteryCriterion {
                    objective_id,
                    dimension: parse_dimension(row.get("dimension"))?,
                    criterion: row.get("criterion"),
                    required_evidence_count: required_evidence_count as u32,
                    required_distinct_sessions: required_distinct_sessions as u32,
                    minimum_delay_seconds: row.get("minimum_delay_seconds"),
                    requires_transfer_context: row.get("requires_transfer_context"),
                    policy_version: row.get("policy_version"),
                })
            })
            .collect()
    }

    async fn list_competencies(&self) -> Result<Vec<Competency>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id::text, code, title, description, alignment_status
                   FROM competencies
                  WHERE archived_at IS NULL
                  ORDER BY code, id",
                &[],
            )
            .await?;

        rows.iter()
            .map(|row| {
                let id = EntityId::parse(row.get::<_, String>("id"))
                    .map_err(|_| corrupt("competency", "id", "invalid UUID"))?;
                Ok(Competency {
                    id,
                    code: row.get("code"),
                    title: row.get("title"),
                    description: row.get("description"),
                    alignment_status: parse_alignment("competency", row.get("alignment_status"))?,
                })
            })
            .collect()
    }

    async fn list_external_refs(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<ExternalRefRecord>, RepositoryError> {
        let client = self.pool.get().await?;
        let rows = client
            .query(
                "SELECT id::text, source_id::text, external_entity_type, external_id,
                        mapping_status, confidence::double precision, provenance::text
                   FROM curriculum_external_refs
                  WHERE learning_objective_id = $1::uuid
                  ORDER BY external_entity_type, external_id",
                &[&objective_id.as_str()],
            )
            .await?;

        rows.iter()
            .map(|row| {
                let confidence: Option<f64> = row.get("confidence");
                let confidence = match confidence {
                    Some(value) => Some(
                        Confidence::new(value as f32)
                            .map_err(|_| corrupt("external_ref", "confidence", value.to_string()))?
                            .value(),
                    ),
                    None => None,
                };
                let provenance_text: String = row.get("provenance");
                let provenance = serde_json::from_str(&provenance_text)
                    .map_err(|_| corrupt("external_ref", "provenance", "invalid JSON document"))?;

                Ok(ExternalRefRecord {
                    id: EntityId::parse(row.get::<_, String>("id"))
                        .map_err(|_| corrupt("external_ref", "id", "invalid UUID"))?,
                    source_id: EntityId::parse(row.get::<_, String>("source_id"))
                        .map_err(|_| corrupt("external_ref", "source_id", "invalid UUID"))?,
                    external_entity_type: row.get("external_entity_type"),
                    external_id: row.get("external_id"),
                    mapping_status: parse_alignment("external_ref", row.get("mapping_status"))?,
                    confidence,
                    provenance,
                })
            })
            .collect()
    }
}

fn subject_from_row(row: &Row) -> Result<Subject, RepositoryError> {
    Ok(Subject {
        id: EntityId::parse(row.get::<_, String>("id"))
            .map_err(|_| corrupt("subject", "id", "invalid UUID"))?,
        code: row.get("code"),
        title: row.get("title"),
        description: row.get("description"),
        exam_context: row.get("exam_context"),
        alignment_status: parse_alignment("subject", row.get("alignment_status"))?,
        cdg_subject_id: row.get("cdg_subject_id"),
        source_id: row
            .get::<_, Option<String>>("source_id")
            .map(EntityId::parse)
            .transpose()
            .map_err(|_| corrupt("subject", "source_id", "invalid UUID"))?,
    })
}

fn topic_from_row(row: &Row) -> Result<Topic, RepositoryError> {
    Ok(Topic {
        id: EntityId::parse(row.get::<_, String>("id"))
            .map_err(|_| corrupt("topic", "id", "invalid UUID"))?,
        subject_id: EntityId::parse(row.get::<_, String>("subject_id"))
            .map_err(|_| corrupt("topic", "subject_id", "invalid UUID"))?,
        parent_topic_id: row
            .get::<_, Option<String>>("parent_topic_id")
            .map(EntityId::parse)
            .transpose()
            .map_err(|_| corrupt("topic", "parent_topic_id", "invalid UUID"))?,
        code: row.get("code"),
        title: row.get("title"),
        description: row.get("description"),
        display_order: row.get("display_order"),
        alignment_status: parse_alignment("topic", row.get("alignment_status"))?,
        cdg_ref: row.get("cdg_ref"),
    })
}

fn objective_from_row(row: &Row) -> Result<LearningObjective, RepositoryError> {
    let task_complexity: i32 = row.get("task_complexity");
    Ok(LearningObjective {
        id: EntityId::parse(row.get::<_, String>("id"))
            .map_err(|_| corrupt("learning_objective", "id", "invalid UUID"))?,
        topic_id: EntityId::parse(row.get::<_, String>("topic_id"))
            .map_err(|_| corrupt("learning_objective", "topic_id", "invalid UUID"))?,
        code: row.get("code"),
        statement: row.get("statement"),
        description: row.get("description"),
        cognitive_demand: parse_cognitive_demand(row.get("cognitive_demand"))?,
        task_complexity: u8::try_from(task_complexity).map_err(|_| {
            corrupt(
                "learning_objective",
                "task_complexity",
                task_complexity.to_string(),
            )
        })?,
        complexity_rationale: row.get("complexity_rationale"),
        alignment_status: parse_alignment("learning_objective", row.get("alignment_status"))?,
        cdg_ref: row.get("cdg_ref"),
    })
}

fn parse_alignment(
    entity: &'static str,
    value: String,
) -> Result<AlignmentStatus, RepositoryError> {
    match value.as_str() {
        "verified" => Ok(AlignmentStatus::Verified),
        "inferred" => Ok(AlignmentStatus::Inferred),
        "unverified" => Ok(AlignmentStatus::Unverified),
        _ => Err(corrupt(entity, "alignment_status", value)),
    }
}

fn parse_cognitive_demand(value: String) -> Result<CognitiveDemand, RepositoryError> {
    match value.as_str() {
        "remember" => Ok(CognitiveDemand::Remember),
        "understand" => Ok(CognitiveDemand::Understand),
        "apply" => Ok(CognitiveDemand::Apply),
        "analyze" => Ok(CognitiveDemand::Analyze),
        "evaluate" => Ok(CognitiveDemand::Evaluate),
        "create" => Ok(CognitiveDemand::Create),
        _ => Err(corrupt("learning_objective", "cognitive_demand", value)),
    }
}

fn parse_dimension(value: String) -> Result<MasteryDimension, RepositoryError> {
    match value.as_str() {
        "conceptual_understanding" => Ok(MasteryDimension::ConceptualUnderstanding),
        "procedural_competence" => Ok(MasteryDimension::ProceduralCompetence),
        "application" => Ok(MasteryDimension::Application),
        "analysis_reasoning" => Ok(MasteryDimension::AnalysisReasoning),
        "transfer" => Ok(MasteryDimension::Transfer),
        "retention" => Ok(MasteryDimension::Retention),
        "independence_reliability" => Ok(MasteryDimension::IndependenceReliability),
        _ => Err(corrupt("mastery_criterion", "dimension", value)),
    }
}

fn parse_purpose(value: String) -> Result<PrerequisitePurpose, RepositoryError> {
    match value.as_str() {
        "execute" => Ok(PrerequisitePurpose::Execute),
        "understand" => Ok(PrerequisitePurpose::Understand),
        _ => Err(corrupt("objective_prerequisite", "purpose", value)),
    }
}

fn parse_scope(value: String) -> Result<PrerequisiteScope, RepositoryError> {
    match value.as_str() {
        "all_relevant_methods" => Ok(PrerequisiteScope::AllRelevantMethods),
        "specific_method" => Ok(PrerequisiteScope::SpecificMethod),
        "specific_task_model" => Ok(PrerequisiteScope::SpecificTaskModel),
        _ => Err(corrupt("objective_prerequisite", "scope", value)),
    }
}

fn parse_origin(value: String) -> Result<PrerequisiteOrigin, RepositoryError> {
    match value.as_str() {
        "asserted" => Ok(PrerequisiteOrigin::Asserted),
        "derived" => Ok(PrerequisiteOrigin::Derived),
        _ => Err(corrupt("objective_prerequisite", "origin", value)),
    }
}

fn corrupt(entity: &'static str, field: &'static str, value: impl Into<String>) -> RepositoryError {
    RepositoryError::Corrupt {
        entity,
        field,
        value: value.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_decoding_rejects_values_outside_the_contract() {
        assert!(matches!(
            parse_alignment("subject", "probably".to_owned()),
            Err(RepositoryError::Corrupt { .. })
        ));
        assert!(matches!(
            parse_cognitive_demand("remembering".to_owned()),
            Err(RepositoryError::Corrupt { .. })
        ));
        assert!(matches!(
            parse_dimension("mastery".to_owned()),
            Err(RepositoryError::Corrupt { .. })
        ));
    }

    #[test]
    fn enum_decoding_accepts_the_stored_contract() {
        assert_eq!(
            parse_alignment("subject", "inferred".to_owned()).expect("alignment"),
            AlignmentStatus::Inferred
        );
        assert_eq!(
            parse_cognitive_demand("analyze".to_owned()).expect("cognitive demand"),
            CognitiveDemand::Analyze
        );
        assert_eq!(
            parse_dimension("retention".to_owned()).expect("dimension"),
            MasteryDimension::Retention
        );
    }
}
