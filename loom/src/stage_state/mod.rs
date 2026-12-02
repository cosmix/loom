//! Stage state transitions and dependency triggering.

mod state;

#[cfg(test)]
mod tests;

pub use state::{
    are_all_dependencies_satisfied, are_all_dependencies_satisfied_cached,
    describe_dependency_block, transition_stage, trigger_dependents, DependencyBlock,
};
