use std::sync::Arc;

use deadpool_postgres::Pool;

use crate::{
    auth::AuthService, content::ContentRepository, error::ApiError, learning::LearningService,
    repository::CurriculumRepository,
};

/// Shared, cheaply cloneable HTTP state. The API can start without a database
/// in development so liveness remains useful; readiness reports 503 until a
/// connection is configured. Curriculum routes report 503 until a repository is
/// installed, which keeps tests explicit about their dependencies.
#[derive(Clone)]
pub struct AppState {
    db: Option<Pool>,
    curriculum: Option<Arc<dyn CurriculumRepository>>,
    content: Option<Arc<dyn ContentRepository>>,
    auth: Option<AuthService>,
    learning: Option<LearningService>,
}

impl AppState {
    pub fn new(db: Option<Pool>) -> Self {
        Self {
            db,
            curriculum: None,
            content: None,
            auth: None,
            learning: None,
        }
    }

    pub fn with_curriculum(mut self, curriculum: Arc<dyn CurriculumRepository>) -> Self {
        self.curriculum = Some(curriculum);
        self
    }

    pub fn with_auth(mut self, auth: AuthService) -> Self {
        self.auth = Some(auth);
        self
    }

    pub fn with_content(mut self, content: Arc<dyn ContentRepository>) -> Self {
        self.content = Some(content);
        self
    }

    pub fn with_learning(mut self, learning: LearningService) -> Self {
        self.learning = Some(learning);
        self
    }

    pub fn auth(&self) -> Result<&AuthService, ApiError> {
        self.auth.as_ref().ok_or(ApiError::Unavailable)
    }

    pub fn content(&self) -> Result<&Arc<dyn ContentRepository>, ApiError> {
        self.content.as_ref().ok_or(ApiError::Unavailable)
    }

    pub fn learning(&self) -> Result<&LearningService, ApiError> {
        self.learning.as_ref().ok_or(ApiError::Unavailable)
    }

    pub fn db(&self) -> Option<&Pool> {
        self.db.as_ref()
    }

    pub fn curriculum(&self) -> Result<&Arc<dyn CurriculumRepository>, ApiError> {
        self.curriculum.as_ref().ok_or(ApiError::Unavailable)
    }
}
