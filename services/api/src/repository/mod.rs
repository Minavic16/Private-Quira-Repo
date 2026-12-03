//! Repository ports for the domain.
//!
//! The domain never depends on SQL. Adapters implement these traits so the HTTP
//! layer and future workflows can be tested without a database. Phase 2 exposes
//! only read-only curriculum access; learner writes remain unexposed until the
//! approved authentication direction (D-020) is implemented and ownership is
//! enforced.

pub mod auth;
pub mod content;
pub mod learning;
pub mod postgres;

use async_trait::async_trait;
use serde::Serialize;
use thiserror::Error;

use crate::domain::{
    curriculum::{
        AlignmentStatus, Competency, LearningObjective, ObjectivePrerequisite, Subject, Topic,
    },
    ids::EntityId,
    mastery::MasteryCriterion,
};

#[derive(Debug, Error)]
pub enum RepositoryError {
    #[error("database pool is unavailable")]
    Unavailable,
    #[error("database connection failed: {0}")]
    Pool(#[from] deadpool_postgres::PoolError),
    #[error("database query failed: {0}")]
    Query(#[from] tokio_postgres::Error),
    #[error("stored {entity}.{field} is not valid: {value}")]
    Corrupt {
        entity: &'static str,
        field: &'static str,
        value: String,
    },
}

/// A read model for an external mapping. The raw provenance document is kept as
/// JSON because it describes an external CDG record, not Quira's own schema.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ExternalRefRecord {
    pub id: EntityId,
    pub source_id: EntityId,
    pub external_entity_type: String,
    pub external_id: String,
    pub mapping_status: AlignmentStatus,
    pub confidence: Option<f32>,
    pub provenance: serde_json::Value,
}

/// Read-only curriculum access. Every method filters archived rows; historical
/// curriculum versions are preserved in the database but are not part of the
/// current learner-facing read model.
#[async_trait]
pub trait CurriculumRepository: Send + Sync {
    async fn list_subjects(&self) -> Result<Vec<Subject>, RepositoryError>;
    async fn get_subject(&self, id: &EntityId) -> Result<Option<Subject>, RepositoryError>;
    async fn list_topics(&self, subject_id: &EntityId) -> Result<Vec<Topic>, RepositoryError>;
    async fn get_topic(&self, id: &EntityId) -> Result<Option<Topic>, RepositoryError>;
    async fn list_objectives(
        &self,
        topic_id: &EntityId,
    ) -> Result<Vec<LearningObjective>, RepositoryError>;
    async fn get_objective(
        &self,
        id: &EntityId,
    ) -> Result<Option<LearningObjective>, RepositoryError>;
    async fn list_prerequisites(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<ObjectivePrerequisite>, RepositoryError>;
    async fn list_mastery_criteria(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<MasteryCriterion>, RepositoryError>;
    async fn list_competencies(&self) -> Result<Vec<Competency>, RepositoryError>;
    async fn list_external_refs(
        &self,
        objective_id: &EntityId,
    ) -> Result<Vec<ExternalRefRecord>, RepositoryError>;
}

pub use auth::PostgresAuthRepository;
pub use content::PostgresContentRepository;
pub use learning::PostgresLearningRepository;
pub use postgres::PostgresCurriculumRepository;
