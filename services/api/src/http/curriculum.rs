use axum::{
    Json,
    extract::{Path, State},
};
use serde::Serialize;

use crate::{
    domain::{
        curriculum::{Competency, LearningObjective, ObjectivePrerequisite, Subject, Topic},
        ids::EntityId,
        mastery::MasteryCriterion,
    },
    error::ApiError,
    repository::ExternalRefRecord,
    state::AppState,
};

/// Curriculum references are public in Phase 2 because they contain no learner
/// data. Learner, evidence and mastery routes remain unexposed until the
/// approved authentication direction (D-020) is implemented and ownership is
/// enforced.

#[derive(Debug, Serialize)]
pub struct SubjectList {
    pub count: usize,
    pub subjects: Vec<Subject>,
}

#[derive(Debug, Serialize)]
pub struct SubjectDetail {
    pub subject: Subject,
    pub topics: Vec<Topic>,
}

#[derive(Debug, Serialize)]
pub struct TopicDetail {
    pub topic: Topic,
    pub objectives: Vec<LearningObjective>,
}

#[derive(Debug, Serialize)]
pub struct ObjectiveDetail {
    pub objective: LearningObjective,
    pub prerequisites: Vec<ObjectivePrerequisite>,
    pub mastery_criteria: Vec<MasteryCriterion>,
    pub external_mappings: Vec<ExternalRefRecord>,
}

#[derive(Debug, Serialize)]
pub struct CompetencyList {
    pub count: usize,
    pub competencies: Vec<Competency>,
}

pub async fn list_subjects(State(state): State<AppState>) -> Result<Json<SubjectList>, ApiError> {
    let subjects = state.curriculum()?.list_subjects().await?;
    Ok(Json(SubjectList {
        count: subjects.len(),
        subjects,
    }))
}

pub async fn get_subject(
    State(state): State<AppState>,
    Path(subject_id): Path<String>,
) -> Result<Json<SubjectDetail>, ApiError> {
    let subject_id = parse_id(&subject_id, "subject_id")?;
    let curriculum = state.curriculum()?;
    let Some(subject) = curriculum.get_subject(&subject_id).await? else {
        return Err(ApiError::ResourceNotFound {
            resource: "subject",
        });
    };
    let topics = curriculum.list_topics(&subject_id).await?;
    Ok(Json(SubjectDetail { subject, topics }))
}

pub async fn get_topic(
    State(state): State<AppState>,
    Path(topic_id): Path<String>,
) -> Result<Json<TopicDetail>, ApiError> {
    let topic_id = parse_id(&topic_id, "topic_id")?;
    let curriculum = state.curriculum()?;
    let Some(topic) = curriculum.get_topic(&topic_id).await? else {
        return Err(ApiError::ResourceNotFound { resource: "topic" });
    };
    let objectives = curriculum.list_objectives(&topic_id).await?;
    Ok(Json(TopicDetail { topic, objectives }))
}

pub async fn get_objective(
    State(state): State<AppState>,
    Path(objective_id): Path<String>,
) -> Result<Json<ObjectiveDetail>, ApiError> {
    let objective_id = parse_id(&objective_id, "objective_id")?;
    let curriculum = state.curriculum()?;
    let Some(objective) = curriculum.get_objective(&objective_id).await? else {
        return Err(ApiError::ResourceNotFound {
            resource: "objective",
        });
    };
    let prerequisites = curriculum.list_prerequisites(&objective_id).await?;
    let mastery_criteria = curriculum.list_mastery_criteria(&objective_id).await?;
    let external_mappings = curriculum.list_external_refs(&objective_id).await?;

    Ok(Json(ObjectiveDetail {
        objective,
        prerequisites,
        mastery_criteria,
        external_mappings,
    }))
}

pub async fn list_competencies(
    State(state): State<AppState>,
) -> Result<Json<CompetencyList>, ApiError> {
    let competencies = state.curriculum()?.list_competencies().await?;
    Ok(Json(CompetencyList {
        count: competencies.len(),
        competencies,
    }))
}

fn parse_id(value: &str, field: &'static str) -> Result<EntityId, ApiError> {
    EntityId::parse(value).map_err(|_| ApiError::invalid_request(field, "expected a UUID"))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::*;
    use crate::{
        domain::{
            curriculum::{AlignmentStatus, CognitiveDemand, CurriculumSourceType},
            provenance::{Confidence, OriginKind, Provenance},
        },
        http::router,
        repository::{CurriculumRepository, RepositoryError},
    };

    #[derive(Default)]
    pub(crate) struct FakeCurriculum {
        pub(crate) subjects: Vec<Subject>,
        pub(crate) topics: Vec<Topic>,
        pub(crate) objectives: Vec<LearningObjective>,
        pub(crate) prerequisites: Vec<ObjectivePrerequisite>,
        pub(crate) criteria: Vec<MasteryCriterion>,
        pub(crate) competencies: Vec<Competency>,
        pub(crate) external_refs: Vec<ExternalRefRecord>,
        pub(crate) fail: bool,
    }

    fn check(fail: bool) -> Result<(), RepositoryError> {
        if fail {
            Err(RepositoryError::Corrupt {
                entity: "fixture",
                field: "state",
                value: "deliberate failure".to_owned(),
            })
        } else {
            Ok(())
        }
    }

    #[async_trait]
    impl CurriculumRepository for FakeCurriculum {
        async fn list_subjects(&self) -> Result<Vec<Subject>, RepositoryError> {
            check(self.fail)?;
            Ok(self.subjects.clone())
        }

        async fn get_subject(&self, id: &EntityId) -> Result<Option<Subject>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .subjects
                .iter()
                .find(|subject| &subject.id == id)
                .cloned())
        }

        async fn list_topics(&self, subject_id: &EntityId) -> Result<Vec<Topic>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .topics
                .iter()
                .filter(|topic| &topic.subject_id == subject_id)
                .cloned()
                .collect())
        }

        async fn get_topic(&self, id: &EntityId) -> Result<Option<Topic>, RepositoryError> {
            check(self.fail)?;
            Ok(self.topics.iter().find(|topic| &topic.id == id).cloned())
        }

        async fn list_objectives(
            &self,
            topic_id: &EntityId,
        ) -> Result<Vec<LearningObjective>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .objectives
                .iter()
                .filter(|objective| &objective.topic_id == topic_id)
                .cloned()
                .collect())
        }

        async fn get_objective(
            &self,
            id: &EntityId,
        ) -> Result<Option<LearningObjective>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .objectives
                .iter()
                .find(|objective| &objective.id == id)
                .cloned())
        }

        async fn list_prerequisites(
            &self,
            objective_id: &EntityId,
        ) -> Result<Vec<ObjectivePrerequisite>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .prerequisites
                .iter()
                .filter(|prerequisite| &prerequisite.objective_id == objective_id)
                .cloned()
                .collect())
        }

        async fn list_mastery_criteria(
            &self,
            objective_id: &EntityId,
        ) -> Result<Vec<MasteryCriterion>, RepositoryError> {
            check(self.fail)?;
            Ok(self
                .criteria
                .iter()
                .filter(|criterion| &criterion.objective_id == objective_id)
                .cloned()
                .collect())
        }

        async fn list_competencies(&self) -> Result<Vec<Competency>, RepositoryError> {
            check(self.fail)?;
            Ok(self.competencies.clone())
        }

        async fn list_external_refs(
            &self,
            objective_id: &EntityId,
        ) -> Result<Vec<ExternalRefRecord>, RepositoryError> {
            check(self.fail)?;
            let _ = objective_id;
            Ok(self.external_refs.clone())
        }
    }

    pub(crate) struct Fixture {
        pub(crate) subject_id: EntityId,
        pub(crate) topic_id: EntityId,
        pub(crate) objective_id: EntityId,
        pub(crate) prerequisite_id: EntityId,
        pub(crate) repository: FakeCurriculum,
    }

    pub(crate) fn fixture() -> Fixture {
        let subject_id = EntityId::generate();
        let topic_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let prerequisite_id = EntityId::generate();

        let mut subject = Subject::new(
            subject_id.clone(),
            "MATH",
            "Mathematics",
            AlignmentStatus::Verified,
        )
        .expect("subject");
        subject.description = "JAMB UTME Mathematics.".to_owned();
        subject.exam_context = Some("jamb_utme".to_owned());

        let mut topic = Topic::new(
            topic_id.clone(),
            subject_id.clone(),
            "ALG",
            "Algebra",
            1,
            AlignmentStatus::Inferred,
        )
        .expect("topic");
        topic.description = "Equations and expressions.".to_owned();

        let mut objective = LearningObjective::new(
            objective_id.clone(),
            topic_id.clone(),
            "ALG-01",
            "Solve quadratic equations by factorisation.",
            CognitiveDemand::Apply,
            3,
            "Requires selecting factors and checking both roots.",
            AlignmentStatus::Inferred,
        )
        .expect("objective");
        objective.cdg_ref = Some("kc.quadratic_by_factorisation".to_owned());

        let prerequisite = ObjectivePrerequisite::new(
            objective_id.clone(),
            prerequisite_id.clone(),
            crate::domain::curriculum::PrerequisitePurpose::Understand,
            crate::domain::curriculum::PrerequisiteScope::AllRelevantMethods,
            crate::domain::curriculum::PrerequisiteOrigin::Asserted,
            AlignmentStatus::Verified,
            "Factoring depends on signed-number arithmetic.",
        )
        .expect("prerequisite");

        let criterion = MasteryCriterion::new(
            objective_id.clone(),
            crate::domain::mastery::MasteryDimension::ProceduralCompetence,
            "Two independent correct solutions in different sessions.",
            2,
            2,
            None,
            false,
            "mastery-policy-v1",
        )
        .expect("criterion");

        let competency = Competency::new(
            EntityId::generate(),
            "COMP-ALG",
            "Algebraic manipulation",
            AlignmentStatus::Verified,
        )
        .expect("competency");

        let provenance = Provenance::new(
            OriginKind::Human,
            None,
            None,
            "quira.cdg.mapping.v1",
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect("provenance");

        let external_refs = vec![ExternalRefRecord {
            id: EntityId::generate(),
            source_id: EntityId::generate(),
            external_entity_type: "KnowledgeComponent".to_owned(),
            external_id: "kc.quadratic_by_factorisation".to_owned(),
            mapping_status: AlignmentStatus::Inferred,
            confidence: Some(0.7),
            provenance: json!({
                "origin": provenance.origin,
                "contract_version": provenance.contract_version,
                "created_at": provenance.created_at,
            }),
        }];

        let repository = FakeCurriculum {
            subjects: vec![subject],
            topics: vec![topic],
            objectives: vec![objective],
            prerequisites: vec![prerequisite],
            criteria: vec![criterion],
            competencies: vec![competency],
            external_refs,
            fail: false,
        };

        Fixture {
            subject_id,
            topic_id,
            objective_id,
            prerequisite_id,
            repository,
        }
    }

    async fn request(state: AppState, uri: &str) -> (StatusCode, Option<String>, Value) {
        let response = router::build(state)
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .body(Body::empty())
                    .expect("request should build"),
            )
            .await
            .expect("router should respond");

        let status = response.status();
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("body should collect")
            .to_bytes();
        let body = serde_json::from_slice(&bytes).expect("response should be JSON");
        (status, content_type, body)
    }

    fn state(repository: FakeCurriculum) -> AppState {
        AppState::new(None).with_curriculum(Arc::new(repository))
    }

    #[tokio::test]
    async fn subjects_are_listed_without_learner_data() {
        let fixture = fixture();
        let (status, _, body) =
            request(state(fixture.repository), "/api/v1/curriculum/subjects").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["count"], 1);
        assert_eq!(body["subjects"][0]["code"], "MATH");
        assert_eq!(body["subjects"][0]["alignment_status"], "verified");
    }

    #[tokio::test]
    async fn a_subject_detail_includes_its_topics() {
        let fixture = fixture();
        let (status, _, body) = request(
            state(fixture.repository),
            &format!("/api/v1/curriculum/subjects/{}", fixture.subject_id),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["subject"]["title"], "Mathematics");
        assert_eq!(body["topics"][0]["code"], "ALG");
        assert_eq!(body["topics"][0]["alignment_status"], "inferred");
    }

    #[tokio::test]
    async fn a_topic_detail_includes_its_objectives() {
        let fixture = fixture();
        let (status, _, body) = request(
            state(fixture.repository),
            &format!("/api/v1/curriculum/topics/{}", fixture.topic_id),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["topic"]["title"], "Algebra");
        assert_eq!(body["objectives"][0]["code"], "ALG-01");
        assert_eq!(body["objectives"][0]["cognitive_demand"], "apply");
        assert_eq!(body["objectives"][0]["task_complexity"], 3);
    }

    #[tokio::test]
    async fn an_objective_detail_exposes_prerequisites_criteria_and_mappings() {
        let fixture = fixture();
        let (status, _, body) = request(
            state(fixture.repository),
            &format!("/api/v1/curriculum/objectives/{}", fixture.objective_id),
        )
        .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["objective"]["code"], "ALG-01");
        assert_eq!(body["prerequisites"][0]["purpose"], "understand");
        assert_eq!(
            body["prerequisites"][0]["prerequisite_objective_id"],
            fixture.prerequisite_id.as_str()
        );
        assert_eq!(body["prerequisites"][0]["mapping_status"], "verified");
        assert_eq!(body["mastery_criteria"][0]["required_evidence_count"], 2);
        assert_eq!(body["external_mappings"][0]["mapping_status"], "inferred");
        assert_eq!(
            body["external_mappings"][0]["external_id"],
            "kc.quadratic_by_factorisation"
        );
    }

    #[tokio::test]
    async fn missing_resources_use_resource_specific_codes() {
        let fixture_data = fixture();
        let subject = request(
            state(fixture_data.repository),
            &format!("/api/v1/curriculum/subjects/{}", EntityId::generate()),
        )
        .await;

        assert_eq!(subject.0, StatusCode::NOT_FOUND);
        assert_eq!(subject.1.as_deref(), Some("application/problem+json"));
        assert_eq!(subject.2["code"], "subject_not_found");

        let second = fixture();
        let objective = request(
            state(second.repository),
            &format!("/api/v1/curriculum/objectives/{}", EntityId::generate()),
        )
        .await;

        assert_eq!(objective.0, StatusCode::NOT_FOUND);
        assert_eq!(objective.2["code"], "objective_not_found");
    }

    #[tokio::test]
    async fn malformed_identifiers_are_invalid_requests() {
        let fixture = fixture();
        let (status, content_type, body) = request(
            state(fixture.repository),
            "/api/v1/curriculum/subjects/not-a-uuid",
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(content_type.as_deref(), Some("application/problem+json"));
        assert_eq!(body["code"], "invalid_request");
        assert_eq!(body["field"], "subject_id");
    }

    #[tokio::test]
    async fn competencies_are_listed_separately_from_topics() {
        let fixture = fixture();
        let (status, _, body) =
            request(state(fixture.repository), "/api/v1/curriculum/competencies").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["count"], 1);
        assert_eq!(body["competencies"][0]["code"], "COMP-ALG");
    }

    #[tokio::test]
    async fn curriculum_routes_fail_closed_without_a_repository() {
        let (status, content_type, body) =
            request(AppState::new(None), "/api/v1/curriculum/subjects").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(content_type.as_deref(), Some("application/problem+json"));
        assert_eq!(body["code"], "service_unavailable");
    }

    #[tokio::test]
    async fn repository_failures_are_not_leaked_to_clients() {
        let mut fixture = fixture();
        fixture.repository.fail = true;
        let (status, _, body) =
            request(state(fixture.repository), "/api/v1/curriculum/subjects").await;

        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["code"], "internal_error");
        assert!(!body["detail"].as_str().unwrap_or("").contains("fixture"));
    }

    #[test]
    fn curriculum_source_types_remain_distinct() {
        assert_eq!(CurriculumSourceType::CdgExport.as_str(), "cdg_export");
        assert_ne!(
            AlignmentStatus::Inferred.as_str(),
            AlignmentStatus::Verified.as_str()
        );
        assert_eq!(
            Confidence::new(0.7).expect("confidence").value(),
            fixture().repository.external_refs[0].confidence.unwrap()
        );
    }
}
