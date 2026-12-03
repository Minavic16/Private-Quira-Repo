//! In-memory Learning Engine repository used by unit and HTTP tests.

use std::{
    collections::{BTreeSet, HashMap},
    sync::Mutex,
};

use async_trait::async_trait;

use crate::domain::ids::EntityId;

use super::{
    AdaptationRecord, BaselineRecord, LearningError, LearningRepository, LessonSessionRecord,
    NewLessonSession, NewSubmission, ObjectiveProgress, ProgressRecord, RuntimeStatus,
    StepStateRecord, StepStateStatus, StoredSubmission,
};

#[derive(Default)]
struct MemoryState {
    sessions: HashMap<String, LessonSessionRecord>,
    steps: HashMap<String, Vec<StepStateRecord>>,
    baselines: HashMap<String, BaselineRecord>,
    adaptations: HashMap<String, Vec<AdaptationRecord>>,
    submissions: Vec<(EntityId, String, StoredSubmission)>,
    evidence: Vec<(EntityId, EntityId, EntityId, String)>,
    attempts: HashMap<String, u32>,
}

#[derive(Default)]
pub struct MemoryLearningRepository {
    state: Mutex<MemoryState>,
}

impl MemoryLearningRepository {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<T>(&self, action: impl FnOnce(&mut MemoryState) -> T) -> T {
        let mut state = self.state.lock().expect("memory learning state");
        action(&mut state)
    }

    pub fn session_count(&self) -> usize {
        self.with_state(|state| state.sessions.len())
    }
}

#[async_trait]
impl LearningRepository for MemoryLearningRepository {
    async fn create_session(
        &self,
        session: &NewLessonSession,
    ) -> Result<LessonSessionRecord, LearningError> {
        self.with_state(|state| {
            state.sessions.insert(
                session.record.learning_session_id.as_str().to_owned(),
                session.record.clone(),
            );
            state.steps.insert(
                session.record.learning_session_id.as_str().to_owned(),
                session.steps.clone(),
            );
            Ok(session.record.clone())
        })
    }

    async fn get_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<Option<LessonSessionRecord>, LearningError> {
        Ok(self.with_state(|state| {
            state
                .sessions
                .get(session_id.as_str())
                .filter(|session| &session.learner_id == learner_id)
                .cloned()
        }))
    }

    async fn update_session(
        &self,
        session: &LessonSessionRecord,
        expected: RuntimeStatus,
    ) -> Result<bool, LearningError> {
        Ok(self.with_state(|state| {
            let Some(stored) = state.sessions.get_mut(session.learning_session_id.as_str()) else {
                return false;
            };
            if stored.runtime_status != expected {
                return false;
            }
            *stored = session.clone();
            true
        }))
    }

    async fn transition_outer_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        expected: &str,
        next: &str,
        _ended_at: Option<&str>,
    ) -> Result<bool, LearningError> {
        Ok(self.with_state(|state| {
            let Some(session) = state.sessions.get_mut(session_id.as_str()) else {
                return false;
            };
            if &session.learner_id != learner_id {
                return false;
            }
            let allowed = matches!(
                (expected, next),
                ("active", "paused") | ("paused", "active") | ("active", "completed")
            );
            if !allowed {
                return false;
            }
            let expected_status = if expected == "active" {
                RuntimeStatus::InProgress
            } else {
                RuntimeStatus::Paused
            };
            session.runtime_status == expected_status
        }))
    }

    async fn list_steps(
        &self,
        session_id: &EntityId,
    ) -> Result<Vec<StepStateRecord>, LearningError> {
        Ok(self.with_state(|state| {
            state
                .steps
                .get(session_id.as_str())
                .cloned()
                .unwrap_or_default()
        }))
    }

    async fn update_step(
        &self,
        step: &StepStateRecord,
        expected: StepStateStatus,
    ) -> Result<bool, LearningError> {
        Ok(self.with_state(|state| {
            let Some(steps) = state.steps.get_mut(step.lesson_session_id.as_str()) else {
                return false;
            };
            let Some(stored) = steps
                .iter_mut()
                .find(|stored| stored.step_id == step.step_id)
            else {
                return false;
            };
            if stored.status != expected {
                return false;
            }
            *stored = step.clone();
            true
        }))
    }

    async fn insert_baseline(&self, baseline: &BaselineRecord) -> Result<(), LearningError> {
        self.with_state(|state| {
            if state
                .baselines
                .contains_key(baseline.lesson_session_id.as_str())
            {
                return Err(LearningError::Conflict(
                    "baseline has already been recorded".to_owned(),
                ));
            }
            state.baselines.insert(
                baseline.lesson_session_id.as_str().to_owned(),
                baseline.clone(),
            );
            Ok(())
        })
    }

    async fn get_baseline(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<BaselineRecord>, LearningError> {
        Ok(self.with_state(|state| state.baselines.get(session_id.as_str()).cloned()))
    }

    async fn insert_adaptation(&self, decision: &AdaptationRecord) -> Result<(), LearningError> {
        self.with_state(|state| {
            state
                .adaptations
                .entry(decision.lesson_session_id.as_str().to_owned())
                .or_default()
                .push(decision.clone());
            Ok(())
        })
    }

    async fn latest_adaptation(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<AdaptationRecord>, LearningError> {
        Ok(self.with_state(|state| {
            state
                .adaptations
                .get(session_id.as_str())
                .and_then(|decisions| decisions.last().cloned())
        }))
    }

    async fn find_submission(
        &self,
        learner_id: &EntityId,
        client_mutation_id: &str,
    ) -> Result<Option<StoredSubmission>, LearningError> {
        Ok(self.with_state(|state| {
            state
                .submissions
                .iter()
                .find(|(stored_learner, mutation_id, _)| {
                    stored_learner == learner_id && mutation_id == client_mutation_id
                })
                .map(|(_, _, submission)| submission.clone())
        }))
    }

    async fn next_attempt_number(
        &self,
        session_id: &EntityId,
        question_version_id: &EntityId,
    ) -> Result<u32, LearningError> {
        Ok(self.with_state(|state| {
            state
                .attempts
                .get(&format!(
                    "{}:{}",
                    session_id.as_str(),
                    question_version_id.as_str()
                ))
                .copied()
                .unwrap_or(0)
                + 1
        }))
    }

    async fn insert_submission(
        &self,
        submission: &NewSubmission,
    ) -> Result<StoredSubmission, LearningError> {
        self.with_state(|state| {
            let stored = StoredSubmission {
                response_id: submission.response_id.clone(),
                feedback_id: submission.feedback_id.clone(),
                evidence_id: submission.evidence_id.clone(),
                step_id: submission.step_id.clone(),
                answer_class: submission.answer_class.clone(),
                feedback_message: submission.feedback_message.clone(),
                submitted_at: submission.submitted_at.clone(),
            };
            let key = format!(
                "{}:{}",
                submission.session.learning_session_id.as_str(),
                submission.question_version_id.as_str()
            );
            state.attempts.insert(key, submission.attempt_number);
            state.submissions.push((
                submission.session.learner_id.clone(),
                submission.client_mutation_id.clone(),
                stored.clone(),
            ));
            state.sessions.insert(
                submission.session.learning_session_id.as_str().to_owned(),
                submission.session.clone(),
            );
            if let Some(steps) = state
                .steps
                .get_mut(submission.session.learning_session_id.as_str())
            {
                if let Some(step) = steps
                    .iter_mut()
                    .find(|step| step.step_id == submission.updated_step.step_id)
                {
                    *step = submission.updated_step.clone();
                }
            }
            state.evidence.push((
                submission.session.learner_id.clone(),
                submission.objective_id.clone(),
                submission.session.learning_session_id.clone(),
                submission.direction.clone(),
            ));
            Ok(stored)
        })
    }

    async fn progress(&self, learner_id: &EntityId) -> Result<ProgressRecord, LearningError> {
        self.with_state(|state| {
            let mut by_objective: HashMap<String, ObjectiveProgress> = HashMap::new();
            for (owner, objective, _, direction) in &state.evidence {
                if owner != learner_id {
                    continue;
                }
                let entry = by_objective
                    .entry(objective.as_str().to_owned())
                    .or_insert_with(|| ObjectiveProgress {
                        objective_id: objective.clone(),
                        supporting_evidence: 0,
                        contradicting_evidence: 0,
                        inconclusive_evidence: 0,
                        distinct_sessions: 0,
                        mastery_status: None,
                    });
                match direction.as_str() {
                    "supports" => entry.supporting_evidence += 1,
                    "contradicts" => entry.contradicting_evidence += 1,
                    _ => entry.inconclusive_evidence += 1,
                }
                entry.distinct_sessions = state
                    .evidence
                    .iter()
                    .filter(|(owner, candidate, _, _)| {
                        owner == learner_id && candidate == objective
                    })
                    .map(|(_, _, session, _)| session.as_str())
                    .collect::<BTreeSet<_>>()
                    .len() as u64;
            }
            Ok(ProgressRecord {
                objectives: by_objective.into_values().collect(),
                note: "Evidence is shown by direction and objective. A single response is not mastery; insufficient evidence remains an explicit result."
                    .to_owned(),
            })
        })
    }
}
