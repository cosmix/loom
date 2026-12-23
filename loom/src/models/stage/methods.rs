use chrono::{DateTime, Utc};

use super::checks::{AcceptanceCriterion, PlanIdentity};
use super::shared_fields::{copy_shared_stage_fields, declares_goal_checks};
use super::DEFAULT_HUNG_TIMEOUT_SECS;
use super::{Stage, StageOutput, StageStatus, StageType};
use crate::plan::schema::{detect_stage_type, StageDefinition};

impl Stage {
    pub fn new(name: String, description: Option<String>) -> Self {
        Self {
            id: Self::generate_id(&name),
            name,
            description,
            ..Self::default()
        }
    }

    /// Build the canonical runtime record for a parsed plan stage.
    ///
    /// Runtime-only fields use defaults unless initialized from the plan.
    pub fn from_definition(definition: &StageDefinition, plan: &PlanIdentity<'_>) -> Self {
        let mut stage = Self::default();
        copy_shared_stage_fields!(definition => stage);
        stage.status = if definition.dependencies.is_empty() {
            StageStatus::Queued
        } else {
            StageStatus::WaitingForDeps
        };
        stage.stage_type = detect_stage_type(definition);
        stage.plan_id = Some(plan.id.to_string());
        stage.plan_version = plan.version;
        stage.ratchet_files = plan.ratchet_files.to_vec();
        stage.working_dir = Some(definition.working_dir.clone());
        stage
    }

    /// The stage's own `model` if the plan set one, else the stage-type default.
    /// A launched session resolves further, through `crate::fs::work_dir::resolve_stage_model_effort`.
    pub fn effective_model(&self) -> &str {
        self.model
            .as_deref()
            .unwrap_or_else(|| self.stage_type.default_model())
    }

    /// Returns the effective reasoning effort for this stage.
    /// Uses the explicit override if set, otherwise falls back to the stage-type
    /// default, which varies per type — see `crate::fs::work_dir::resolve_stage_model_effort`.
    pub fn effective_reasoning_effort(&self) -> &str {
        if let Some(effort) = self.reasoning_effort.as_deref() {
            return effort;
        }
        self.stage_type.default_reasoning_effort()
    }

    /// Returns the effective subagent response budget for this stage, in seconds.
    /// Uses the plan's explicit override if set, otherwise the built-in default.
    ///
    /// This is the single resolution point for the budget — the orchestrator's
    /// heartbeat check and the signal generator both call it, so a stage can
    /// never be measured against one threshold while being told another.
    pub fn effective_subagent_timeout_secs(&self) -> u64 {
        self.subagent_timeout_secs
            .unwrap_or(DEFAULT_HUNG_TIMEOUT_SECS)
    }

    pub fn generate_id(name: &str) -> String {
        let timestamp = Utc::now().timestamp();
        format!(
            "stage-{}-{}",
            name.to_lowercase().replace(' ', "-"),
            timestamp
        )
    }

    pub fn add_dependency(&mut self, stage_id: String) {
        if !self.dependencies.contains(&stage_id) {
            self.dependencies.push(stage_id);
            self.updated_at = Utc::now();
        }
    }

    pub fn add_acceptance_criterion(&mut self, criterion: AcceptanceCriterion) {
        self.acceptance.push(criterion);
        self.updated_at = Utc::now();
    }

    pub fn add_file_pattern(&mut self, pattern: String) {
        if !self.files.contains(&pattern) {
            self.files.push(pattern);
            self.updated_at = Utc::now();
        }
    }

    pub fn set_worktree(&mut self, worktree_id: Option<String>) {
        self.worktree = worktree_id;
        self.updated_at = Utc::now();
    }

    pub fn set_resolved_base(&mut self, base: Option<String>) {
        self.resolved_base = base;
        self.updated_at = Utc::now();
    }

    pub fn assign_session(&mut self, session_id: String) {
        self.session = Some(session_id);
        self.updated_at = Utc::now();
    }

    pub fn release_session(&mut self) {
        self.session = None;
        self.unit_record.contract_session = None;
        self.updated_at = Utc::now();
    }

    /// Increment the fix attempt counter and return the new count.
    pub fn increment_fix_attempts(&mut self) -> u32 {
        self.fix_attempts += 1;
        self.updated_at = Utc::now();
        self.fix_attempts
    }

    /// Check if the stage has reached its fix attempt limit.
    pub fn is_at_fix_limit(&self) -> bool {
        self.fix_attempts >= self.get_effective_max_fix_attempts()
    }

    /// Get the effective maximum fix attempts (default 3 if not set).
    pub fn get_effective_max_fix_attempts(&self) -> u32 {
        self.max_fix_attempts.unwrap_or(3)
    }

    pub fn hold(&mut self) {
        if !self.held {
            self.held = true;
            self.updated_at = Utc::now();
        }
    }

    pub fn release(&mut self) {
        if self.held {
            self.held = false;
            self.updated_at = Utc::now();
        }
    }

    /// Add or update an output for this stage.
    ///
    /// If an output with the same key already exists, it will be replaced.
    ///
    /// # Arguments
    /// * `output` - The output to add or update
    ///
    /// # Returns
    /// `true` if the output was added, `false` if it replaced an existing output
    pub fn set_output(&mut self, output: StageOutput) -> bool {
        self.updated_at = Utc::now();

        // Check if an output with this key already exists
        if let Some(existing) = self.outputs.iter_mut().find(|o| o.key == output.key) {
            *existing = output;
            false
        } else {
            self.outputs.push(output);
            true
        }
    }

    /// Get an output by key.
    ///
    /// # Arguments
    /// * `key` - The key of the output to retrieve
    ///
    /// # Returns
    /// The output if found, None otherwise
    pub fn get_output(&self, key: &str) -> Option<&StageOutput> {
        self.outputs.iter().find(|o| o.key == key)
    }

    /// Remove an output by key.
    ///
    /// # Arguments
    /// * `key` - The key of the output to remove
    ///
    /// # Returns
    /// `true` if an output was removed, `false` if no output with that key existed
    pub fn remove_output(&mut self, key: &str) -> bool {
        let len_before = self.outputs.len();
        self.outputs.retain(|o| o.key != key);
        if self.outputs.len() != len_before {
            self.updated_at = Utc::now();
            true
        } else {
            false
        }
    }

    /// Check if an output key already exists in this stage.
    ///
    /// # Arguments
    /// * `key` - The key to check
    ///
    /// # Returns
    /// `true` if the key exists, `false` otherwise
    pub fn has_output(&self, key: &str) -> bool {
        self.outputs.iter().any(|o| o.key == key)
    }

    /// Whether the daemon fills a unit queue for the stage: a standard stage with
    /// units. Signals and the queue filler must agree on this.
    pub fn has_unit_queue(&self) -> bool {
        self.stage_type == StageType::Standard && !self.unit_record.units.is_empty()
    }

    /// Whether the stage declares any goal-backward verification checks.
    pub fn has_any_goal_checks(&self) -> bool {
        declares_goal_checks(
            &self.artifacts,
            &self.wiring,
            &self.wiring_tests,
            self.dead_code_check.as_ref(),
            self.regression_test.as_ref(),
            &self.reachable,
        )
    }

    /// Begin a new execution attempt: bank one still open (an approved
    /// NeedsHumanReview attempt never ended), set `attempt_started_at` and
    /// initialize `execution_secs` to 0 if unset.
    pub fn begin_attempt(&mut self, now: DateTime<Utc>) {
        self.accumulate_attempt_time(now);
        self.attempt_started_at = Some(now);
        if self.execution_secs.is_none() {
            self.execution_secs = Some(0);
        }
    }

    /// Accumulate time from the current execution attempt.
    ///
    /// Adds the time since `attempt_started_at` to `execution_secs` and clears
    /// it. No-op if `attempt_started_at` is None.
    pub fn accumulate_attempt_time(&mut self, now: DateTime<Utc>) {
        if let Some(start) = self.attempt_started_at.take() {
            let elapsed = now.signed_duration_since(start).num_seconds().max(0);
            let current = self.execution_secs.unwrap_or(0);
            self.execution_secs = Some(current.saturating_add(elapsed));
        }
    }
}

#[cfg(test)]
#[path = "methods_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "methods_attempt_tests.rs"]
mod methods_attempt_tests;

#[cfg(test)]
#[path = "methods_v2_tests.rs"]
mod methods_v2_tests;
