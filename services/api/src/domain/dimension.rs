//! The shared mastery-dimension vocabulary.
//!
//! Evidence, assessment, diagnosis, mastery and future AI contracts must refer to
//! the same dimensions. Keeping the enum in its own module prevents `evidence`
//! and `mastery` from depending on each other in a cycle.

use serde::{Deserialize, Serialize};

/// Mastery is evaluated per objective and per dimension. There is deliberately
/// no universal percentage or single global score.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteryDimension {
    ConceptualUnderstanding,
    ProceduralCompetence,
    Application,
    AnalysisReasoning,
    Transfer,
    Retention,
    IndependenceReliability,
}

impl MasteryDimension {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConceptualUnderstanding => "conceptual_understanding",
            Self::ProceduralCompetence => "procedural_competence",
            Self::Application => "application",
            Self::AnalysisReasoning => "analysis_reasoning",
            Self::Transfer => "transfer",
            Self::Retention => "retention",
            Self::IndependenceReliability => "independence_reliability",
        }
    }

    pub fn all() -> [Self; 7] {
        [
            Self::ConceptualUnderstanding,
            Self::ProceduralCompetence,
            Self::Application,
            Self::AnalysisReasoning,
            Self::Transfer,
            Self::Retention,
            Self::IndependenceReliability,
        ]
    }
}
