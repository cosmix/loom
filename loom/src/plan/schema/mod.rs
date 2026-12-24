//! Plan YAML schema definitions and validation

mod detect;
mod host_paths;
mod structural_checks;
mod types;
mod types_v2;
pub(crate) mod validation;
mod validation_suite;

#[cfg(test)]
mod dependency_cycle_contract_tests;
#[cfg(test)]
mod path_component_contract_tests;
#[cfg(test)]
mod tests;

pub use detect::{detect_stage_type, detect_stage_type_from_id_name, is_sole_standard_stage};
pub use host_paths::stage_host_path_errors;
pub(crate) use structural_checks::glob_scope::{
    is_wild, literal_prefix, matches_declared_files, normalize_path,
};
pub(crate) use structural_checks::shape::plan_shape;
pub use structural_checks::shape::{PlanShape, ShapeEdge, TierCounts};
pub(crate) use structural_checks::{
    extract_brief_paths, extract_prefixed_paths, transitive_dependencies,
};
pub use types::{
    AcceptanceCriterion, AdjudicationConfig, CodeReviewConfig, CommandConfinement, ContractSpec,
    DeadCodeCheck, FilesystemConfig, Implementer, Implementers, Lane, LinuxConfig, LoomConfig,
    LoomMetadata, NetworkConfig, PermissionMode, ReachableCheck, RegressionTest, RiskClass,
    SandboxConfig, StageDefinition, StageSandboxConfig, StageType, SuccessCriteria, TruthCheck,
    UnitFacts, UnitSpec, ValidationError, WaivedPath, WiringCheck, WiringTest,
    ALLOWED_REASONING_EFFORTS,
};
pub use types_v2::{ContractChoice, ContractChoices, ProvisionEntry, RegeneratedPath};
#[cfg(test)]
pub use validation::validate_structural_preflight;
pub(crate) use validation::{base_tree, v2_fields::split_lint_findings, v2_lints};
pub use validation::{
    check_knowledge_recommendations, check_sandbox_recommendations, validate,
    validate_structural_preflight_with,
};
pub(crate) use validation_suite::full_suite_runner;
