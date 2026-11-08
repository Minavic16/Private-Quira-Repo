use std::sync::Arc;

use deadpool_postgres::Pool;

use crate::{error::ApiError, repository::CurriculumRepository};

/// Shared, cheaply cloneable HTTP state. The API can start without a database
/// in development so liveness remains useful; readiness reports 503 until a
/// connection is configured. Curriculum routes report 503 until a repository is
/// installed, which keeps tests explicit about their dependencies.
#[derive(Clone)]
pub struct AppState {
    db: Option<Pool>,
    curriculum: Option<Arc<dyn CurriculumRepository>>,
}

impl AppState {
    pub fn new(db: Option<Pool>) -> Self {
        Self {
            db,
            curriculum: None,
        }
    }

    pub fn with_curriculum(mut self, curriculum: Arc<dyn CurriculumRepository>) -> Self {
        self.curriculum = Some(curriculum);
        self
    }

    pub fn db(&self) -> Option<&Pool> {
        self.db.as_ref()
    }

    pub fn curriculum(&self) -> Result<&Arc<dyn CurriculumRepository>, ApiError> {
        self.curriculum.as_ref().ok_or(ApiError::Unavailable)
    }
}
