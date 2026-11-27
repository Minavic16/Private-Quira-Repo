//! Experiment definition, execution and record.
//!
//! An experiment records a controlled invocation of an AI task against a
//! specific model, agent, prompt, contract and dataset. The infrastructure
//! preserves enough information to reproduce, compare and analyse the run.
//! Subsequent experiments must not silently overwrite previous records.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::ai::{AdapterErrorKind, TokenUsage};

/// Unique identifier for an experiment.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ExperimentId(pub String);

impl ExperimentId {
    pub fn generate() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A versioned experiment definition. It captures everything needed to
/// reproduce a run: the task, models, agents, prompt/contract versions,
/// input dataset, execution parameters and evaluation criteria.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentDefinition {
    /// Unique identifier for this experiment.
    pub experiment_id: ExperimentId,

    /// Human-readable purpose and hypothesis.
    pub purpose: String,

    /// The AI task being evaluated. This describes what the model/agent should
    /// do (e.g. "interpret student response", "diagnose misconception", "propose
    /// follow-up question").
    pub task: String,

    /// The model(s) involved. For single-model experiments, one entry. For
    /// multi-model comparisons, multiple entries keyed by a label.
    pub models: BTreeMap<String, ModelRef>,

    /// The agent(s) involved, if any. Keyed by a label.
    pub agents: BTreeMap<String, AgentRef>,

    /// Prompt version(s) used. Keyed by a label that maps to a stored prompt
    /// file or inline prompt string.
    pub prompt_versions: BTreeMap<String, String>,

    /// Contract version(s) used for input/output validation. Keyed by the
    /// contract identifier.
    pub contract_versions: BTreeMap<String, String>,

    /// Input dataset. References a versioned dataset that supplies the
    /// concrete inputs for the experiment runs.
    pub dataset: DatasetRef,

    /// Execution parameters shared by all runs in this experiment.
    pub parameters: ExperimentParameters,

    /// How many times each run-configuration should be executed.
    pub repetitions: u32,

    /// Success and failure conditions, expressed as criteria the evaluation
    /// infrastructure will check after each run.
    pub success_conditions: Vec<String>,

    /// Expected outputs for comparison. Keyed by run identifier.
    pub expected_outputs: BTreeMap<String, serde_json::Value>,
}

/// A reference to a model configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelRef {
    /// Provider identifier (e.g. "anthropic", "deepseek", "openai").
    pub provider: String,

    /// Model identifier as advertised by the provider (e.g. "claude-opus-5-5").
    pub model: String,

    /// Optional adapter configuration or version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter_version: Option<String>,
}

/// A reference to an agent configuration.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AgentRef {
    /// Human-readable agent responsibility.
    pub responsibility: String,

    /// The model(s) the agent uses, or "none" if the agent operates without
    /// a model call (pure logic/rule-based).
    pub model_assignment: String,

    /// Optional agent version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_version: Option<String>,
}

/// A reference to a dataset version.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DatasetRef {
    /// Identifier of the dataset (e.g. a path or logical name).
    pub name: String,

    /// Version tag.
    pub version: String,

    /// Optional path on disk or in object storage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// Execution parameters shared by all repetitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentParameters {
    /// Request timeout.
    #[serde(default)]
    pub timeout_seconds: u64,

    /// Optional maximum retries for transient failures.
    #[serde(default)]
    pub max_retries: u32,

    /// Optional escalation trigger conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escalation_trigger: Option<Vec<String>>,

    /// Cost ceiling in USD. If an experiment run exceeds this, it is
    /// terminated and flagged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_ceiling_usd: Option<f64>,
}

/// The result of a single experiment run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentRun {
    /// Link back to the experiment definition.
    pub experiment_id: ExperimentId,

    /// Unique identifier for this run.
    pub run_id: RunId,

    /// Which model/agent/configuration was used.
    pub configuration: ConfigurationRef,

    /// The input that was presented to the model/agent.
    pub input: serde_json::Value,

    /// The structured output returned by the model/agent.
    pub output: serde_json::Value,

    /// Validation results (contract adherence, schema validity).
    pub validation: ExperimentValidation,

    /// Evaluation results (educational correctness, reasoning quality, etc.).
    pub evaluation: Option<ExperimentEvaluation>,

    /// Token usage recorded during the run.
    pub token_usage: TokenUsage,

    /// Estimated cost in USD (derived from configured pricing; null if unknown).
    pub cost_usd: Option<f64>,

    /// Latency in milliseconds.
    pub latency_ms: u64,

    /// Retry information.
    pub retry_info: RetryInfo,

    /// Escalation information, if applicable.
    pub escalation: Option<EscalationRecord>,

    /// Execution timestamp.
    pub executed_at: String,

    /// Human-readable run notes.
    pub notes: Option<String>,
}

/// A unique identifier for a single run within an experiment.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RunId(pub String);

impl RunId {
    pub fn generate() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

/// A reference to a specific model/agent configuration used in a run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ConfigurationRef {
    /// Label from the experiment definition's `models` or `agents` map.
    pub label: String,

    /// The model or agent that was actually used.
    pub entity: String,
}

/// Validation results for an experiment run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperimentValidation {
    /// Whether the output passed the JSON schema / contract check.
    pub contract_passed: bool,

    /// Whether the output adheres to permitted actions / prohibited conclusions
    /// defined in the contract.
    pub contract_adherence: bool,

    /// Provider and model provenance captured in the output.
    pub provenance: Option<crate::domain::provenance::Provenance>,

    /// Any contract-specific warnings.
    pub warnings: Vec<String>,
}

/// Evaluation results for an experiment run (educational quality assessment).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentEvaluation {
    /// Educational correctness assessment.
    pub educational_correctness: Option<String>,

    /// Contract adherence assessment.
    pub contract_adherence: Option<String>,

    /// Reasoning quality assessment.
    pub reasoning_quality: Option<String>,

    /// Consistency check: does the output match what was observed in prior
    /// runs under similar conditions?
    pub consistency: Option<String>,

    /// Operational performance notes (latency, token consumption, cost).
    pub operational_performance: Option<String>,

    /// Any failure classification.
    pub failure_classification: Option<String>,
}

/// Retry information for a run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryInfo {
    /// How many retry attempts were made.
    pub attempts: u32,

    /// Whether the final attempt succeeded.
    pub final_success: bool,

    /// The kind of the last error, if any.
    pub last_error_kind: Option<AdapterErrorKind>,

    /// How long we waited before each retry (backoff strategy).
    pub backoff_ms: Vec<u64>,
}

/// Escalation record for a run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscalationRecord {
    /// Why the model/agent was escalated.
    pub reason: String,

    /// What target was escalated to (model, agent or human).
    pub target: String,

    /// Output from the escalation target, if any.
    pub subsequent_output: Option<serde_json::Value>,

    /// Final decision after escalation.
    pub final_decision: Option<String>,

    /// Additional cost and latency incurred by escalation.
    pub additional_cost_usd: Option<f64>,
    pub additional_latency_ms: Option<u64>,
}

/// Persistent store for experiment definitions and run records.
///
/// This trait isolates the persistence mechanism so the harness logic stays
/// provider-independent. Implementations can use file-based storage, a
/// lightweight embedded database or an object-store-anchored ledger.
pub trait ExperimentStore: Send + Sync + 'static {
    /// Store an experiment definition. Must not overwrite an existing
    /// definition with the same ID.
    fn store_definition(&self, definition: &ExperimentDefinition) -> Result<(), StoreError>;

    /// Retrieve a stored experiment definition.
    fn retrieve_definition(
        &self,
        experiment_id: &ExperimentId,
    ) -> Result<Option<ExperimentDefinition>, StoreError>;

    /// Store a run record.
    fn store_run(&self, run: &ExperimentRun) -> Result<(), StoreError>;

    /// Retrieve all run records for a given experiment.
    fn retrieve_runs(&self, experiment_id: &ExperimentId)
    -> Result<Vec<ExperimentRun>, StoreError>;

    /// Retrieve the most recent run for an experiment, if any.
    fn retrieve_latest_run(
        &self,
        experiment_id: &ExperimentId,
    ) -> Result<Option<ExperimentRun>, StoreError>;

    /// Remove a run record (for cleanup; idempotent).
    fn remove_run(&self, experiment_id: &ExperimentId, run_id: &RunId) -> Result<(), StoreError>;
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("experiment {experiment_id} already exists")]
    AlreadyExists { experiment_id: String },

    #[error("run {run_id} already exists for experiment {experiment_id}")]
    RunAlreadyExists {
        experiment_id: String,
        run_id: String,
    },

    #[error("experiment {experiment_id} not found")]
    NotFound { experiment_id: String },

    #[error("IO error: {0}")]
    Io(String),

    #[error("serialization error: {0}")]
    Serialization(String),
}

/// A deterministic in-memory store for tests and mock-only harness runs.
///
/// This is deliberately not a production persistence implementation: it does
/// not survive process restart and does not write learner data. A durable store
/// remains part of the deferred Stage 5 harness work.
#[derive(Debug, Default)]
pub struct InMemoryExperimentStore {
    definitions: Mutex<BTreeMap<ExperimentId, ExperimentDefinition>>,
    runs: Mutex<BTreeMap<ExperimentId, Vec<ExperimentRun>>>,
}

impl InMemoryExperimentStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ExperimentStore for InMemoryExperimentStore {
    fn store_definition(&self, definition: &ExperimentDefinition) -> Result<(), StoreError> {
        let mut definitions = self
            .definitions
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        if definitions.contains_key(&definition.experiment_id) {
            return Err(StoreError::AlreadyExists {
                experiment_id: definition.experiment_id.0.clone(),
            });
        }
        definitions.insert(definition.experiment_id.clone(), definition.clone());
        Ok(())
    }

    fn retrieve_definition(
        &self,
        experiment_id: &ExperimentId,
    ) -> Result<Option<ExperimentDefinition>, StoreError> {
        let definitions = self
            .definitions
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        Ok(definitions.get(experiment_id).cloned())
    }

    fn store_run(&self, run: &ExperimentRun) -> Result<(), StoreError> {
        let definitions = self
            .definitions
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        if !definitions.contains_key(&run.experiment_id) {
            return Err(StoreError::NotFound {
                experiment_id: run.experiment_id.0.clone(),
            });
        }
        drop(definitions);

        let mut runs = self
            .runs
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        let entries = runs.entry(run.experiment_id.clone()).or_default();
        if entries.iter().any(|existing| existing.run_id == run.run_id) {
            return Err(StoreError::RunAlreadyExists {
                experiment_id: run.experiment_id.0.clone(),
                run_id: run.run_id.0.clone(),
            });
        }
        entries.push(run.clone());
        Ok(())
    }

    fn retrieve_runs(
        &self,
        experiment_id: &ExperimentId,
    ) -> Result<Vec<ExperimentRun>, StoreError> {
        let runs = self
            .runs
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        Ok(runs.get(experiment_id).cloned().unwrap_or_default())
    }

    fn retrieve_latest_run(
        &self,
        experiment_id: &ExperimentId,
    ) -> Result<Option<ExperimentRun>, StoreError> {
        let runs = self
            .runs
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        Ok(runs
            .get(experiment_id)
            .and_then(|entries| entries.last())
            .cloned())
    }

    fn remove_run(&self, experiment_id: &ExperimentId, run_id: &RunId) -> Result<(), StoreError> {
        let mut runs = self
            .runs
            .lock()
            .map_err(|_| StoreError::Io("experiment store lock poisoned".to_owned()))?;
        if let Some(entries) = runs.get_mut(experiment_id) {
            entries.retain(|run| &run.run_id != run_id);
            if entries.is_empty() {
                runs.remove(experiment_id);
            }
        }
        Ok(())
    }
}

/// A synthetic educational case that forms part of a versioned dataset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntheticCase {
    /// Human-readable description of the scenario.
    pub scenario: String,

    /// The question or prompt presented to the model.
    pub input: String,

    /// The "ground truth" educational interpretation, for evaluation purposes.
    pub expected_interpretation: String,

    /// The diagnostic hypothesis or finding, if applicable.
    pub expected_diagnosis: Option<String>,

    /// The adaptive follow-up question, if applicable.
    pub expected_followup: Option<String>,

    /// Expected evidence classifications.
    pub expected_evidence: Vec<String>,

    /// Difficulty level (1 = straightforward, 5 = very ambiguous).
    pub difficulty: u8,

    /// Tags for categorisation and filtering.
    pub tags: Vec<String>,
}

impl SyntheticCase {
    /// Construct a synthetic case. The explicit arguments mirror the
    /// documented dataset schema; grouping them would obscure the record.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        scenario: String,
        input: String,
        expected_interpretation: String,
        expected_diagnosis: Option<String>,
        expected_followup: Option<String>,
        expected_evidence: Vec<String>,
        difficulty: u8,
        tags: Vec<String>,
    ) -> Self {
        Self {
            scenario,
            input,
            expected_interpretation,
            expected_diagnosis,
            expected_followup,
            expected_evidence,
            difficulty,
            tags,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn definition() -> ExperimentDefinition {
        ExperimentDefinition {
            experiment_id: ExperimentId("experiment-1".to_owned()),
            purpose: "Exercise the in-memory harness store.".to_owned(),
            task: "interpret student response".to_owned(),
            models: BTreeMap::new(),
            agents: BTreeMap::new(),
            prompt_versions: BTreeMap::new(),
            contract_versions: BTreeMap::new(),
            dataset: DatasetRef {
                name: "synthetic".to_owned(),
                version: "1".to_owned(),
                path: None,
            },
            parameters: ExperimentParameters {
                timeout_seconds: 30,
                max_retries: 0,
                escalation_trigger: None,
                cost_ceiling_usd: None,
            },
            repetitions: 1,
            success_conditions: Vec::new(),
            expected_outputs: BTreeMap::new(),
        }
    }

    fn run(run_id: &str) -> ExperimentRun {
        ExperimentRun {
            experiment_id: ExperimentId("experiment-1".to_owned()),
            run_id: RunId(run_id.to_owned()),
            configuration: ConfigurationRef {
                label: "mock".to_owned(),
                entity: "mock-v1".to_owned(),
            },
            input: serde_json::json!({"prompt": "fixture"}),
            output: serde_json::json!({"text": "fixture"}),
            validation: ExperimentValidation {
                contract_passed: true,
                contract_adherence: true,
                provenance: None,
                warnings: Vec::new(),
            },
            evaluation: None,
            token_usage: TokenUsage::new(10, 5),
            cost_usd: None,
            latency_ms: 1,
            retry_info: RetryInfo {
                attempts: 1,
                final_success: true,
                last_error_kind: None,
                backoff_ms: Vec::new(),
            },
            escalation: None,
            executed_at: "2026-10-30T10:00:00Z".to_owned(),
            notes: None,
        }
    }

    #[test]
    fn definitions_are_immutable_after_storage() {
        let store = InMemoryExperimentStore::new();
        store
            .store_definition(&definition())
            .expect("store definition");

        let error = store
            .store_definition(&definition())
            .expect_err("duplicate definition must fail");
        assert!(matches!(error, StoreError::AlreadyExists { .. }));
    }

    #[test]
    fn runs_require_a_stored_definition() {
        let store = InMemoryExperimentStore::new();
        let error = store
            .store_run(&run("run-1"))
            .expect_err("definition must exist");
        assert!(matches!(error, StoreError::NotFound { .. }));
    }

    #[test]
    fn runs_can_be_stored_retrieved_and_removed() {
        let store = InMemoryExperimentStore::new();
        store
            .store_definition(&definition())
            .expect("store definition");
        store.store_run(&run("run-1")).expect("store run");

        let runs = store
            .retrieve_runs(&ExperimentId("experiment-1".to_owned()))
            .expect("retrieve runs");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].run_id, RunId("run-1".to_owned()));

        store
            .remove_run(
                &ExperimentId("experiment-1".to_owned()),
                &RunId("run-1".to_owned()),
            )
            .expect("remove run");
        assert!(
            store
                .retrieve_runs(&ExperimentId("experiment-1".to_owned()))
                .expect("retrieve runs")
                .is_empty()
        );
    }
}
