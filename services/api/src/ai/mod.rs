//! Quira's AI infrastructure.
//!
//! The module is deliberately provider-independent. Educational contracts live
//! beside the harness, agent and orchestration machinery, but provider wire
//! formats stay inside adapter implementations. Nothing here exposes HTTP
//! routes: internal AI capabilities remain unavailable until authentication
//! (D-020) is implemented and AI data handling (O-006) is decided.

pub mod adapter;
pub mod error;
pub mod experiment;
pub mod governance;
pub mod orchestration;
pub mod redact;
pub mod time;
pub mod usage;

pub use adapter::{
    AdapterCapabilities, AdapterRequest, AdapterRequestConfig, AdapterResponse, MockAdapter,
    ModelAdapter,
};
pub use error::{AdapterError, AdapterErrorKind, AiError};
pub use experiment::{
    AgentRef, ConfigurationRef, DatasetRef, EscalationRecord, ExperimentDefinition,
    ExperimentEvaluation, ExperimentId, ExperimentParameters, ExperimentRun, ExperimentStore,
    ExperimentValidation, InMemoryExperimentStore, ModelRef, RetryInfo, RunId, StoreError,
    SyntheticCase,
};
pub use governance::{
    AiExecutionMetadata, AiGovernanceConfig, DataPolicyState, GovernedAiResult, GovernedAiService,
};
pub use orchestration::orchestrate_task;
pub use usage::{ModelPricing, TokenUsage};

/// Version of the infrastructure record formats, not of an educational
/// workload contract. Workload contracts carry their own versions.
pub const AI_INFRASTRUCTURE_VERSION: &str = "quira.ai.infrastructure.v1";
