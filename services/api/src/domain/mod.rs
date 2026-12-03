//! Quira's educational domain.
//!
//! These modules are deliberately independent of HTTP, SQL and AI provider
//! SDKs. Constructors validate the invariants that must remain true no matter
//! which adapter or workflow is calling them.

pub mod assessment;
pub mod audit;
pub mod content;
pub mod contracts;
pub mod curriculum;
pub mod diagnosis;
pub mod dimension;
pub mod error;
pub mod evidence;
pub mod ids;
pub mod interpretation;
pub mod intervention;
pub mod learning;
pub mod mastery;
pub mod provenance;
pub mod response;
pub mod time;

pub use error::DomainError;
pub use ids::EntityId;
