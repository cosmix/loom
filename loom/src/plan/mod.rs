//! Plan parsing and schema validation
//!
//! This module handles:
//! - Parsing plan documents (markdown with YAML metadata)
//! - Validating stage definitions
//! - Building execution graphs

pub mod amendment;
mod amendment_catch_up;
pub(crate) mod amendment_fields;
pub mod claims;
pub mod graph;
pub(crate) mod inputs;
pub mod parser;
pub mod regenerated;
pub mod schema;

#[cfg(test)]
pub mod tests;

// Re-export commonly used types
pub use amendment::{
    apply_amendment, verify_plan_versions_consistency, AmendmentField, AmendmentPatch,
    AmendmentRequest, AmendmentResult,
};
pub use graph::{ExecutionGraph, StageNode};
pub use parser::{load_stage_definition_from_plan, parse_plan, parse_plan_content, ParsedPlan};
pub use schema::{validate, LoomConfig, LoomMetadata, StageDefinition, ValidationError};
