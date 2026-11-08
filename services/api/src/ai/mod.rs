//! Quira's AI infrastructure.
//!
//! The module is deliberately provider-independent. Educational contracts live
//! beside the harness, agent and orchestration machinery, but provider wire
//! formats stay inside adapter implementations. Nothing here exposes HTTP
//! routes: Phase 3 is an internal capability until authentication (O-002) and
//! AI data handling (O-006) are decided.

pub mod error;
pub mod redact;
pub mod time;
pub mod usage;

pub use error::{AdapterError, AdapterErrorKind, AiError};

/// Version of the infrastructure record formats, not of an educational
/// workload contract. Workload contracts carry their own versions.
pub const AI_INFRASTRUCTURE_VERSION: &str = "quira.ai.infrastructure.v1";
