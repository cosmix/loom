//! Complete acceptance-criterion contracts and certified cache records.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::time::Duration;

use super::assertions::{self, AssertionSpec};
use super::cache_fingerprint::InputFingerprint;
use super::confine::CommandSpec;
use super::result::CriterionResult;
use crate::models::stage::CommandConfinement;
use crate::plan::schema::AcceptanceCriterion;
use crate::utils::text::clamp_from_front;

pub(super) const CACHE_RECORD_VERSION: u32 = 6;
pub(super) const DIAGNOSTIC_TAIL_BYTES: usize = 4 * 1024;
/// Sized to leave room under the 32 KiB record cap for the two 4 KiB output
/// tails; `store_pass` drops the names when escaping still pushes a record over.
pub(super) const MAX_PASSED_NAMES_BYTES: usize = 12 * 1024;

pub(super) fn bounded_names(names: Vec<String>) -> Option<Vec<String>> {
    let bytes: usize = names.iter().map(|name| name.len() + 12).sum();
    (bytes <= MAX_PASSED_NAMES_BYTES).then_some(names)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ContractCommand {
    Shell(String),
    Program { program: String, args: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum CriterionKind {
    Simple,
    Extended,
}

/// Lossless, deterministic description of everything that changes a verdict.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct CriterionContract {
    command: ContractCommand,
    kind: CriterionKind,
    expected_exit: i32,
    stdout_contains: Vec<String>,
    stdout_not_contains: Vec<String>,
    stderr_must_be_empty: bool,
    timeout_secs: u64,
    timeout_nanos: u32,
    confinement: CommandConfinement,
    zero_test_guard: bool,
}

impl CriterionContract {
    pub(super) fn new(
        spec: &CommandSpec,
        criterion: &AcceptanceCriterion,
        timeout: Duration,
        confinement: CommandConfinement,
    ) -> Self {
        let command = match spec {
            CommandSpec::Shell(line) => ContractCommand::Shell(line.clone()),
            CommandSpec::Program { program, args } => ContractCommand::Program {
                program: program.clone(),
                args: args.clone(),
            },
        };
        let (kind, expected_exit, contains, not_contains, stderr_empty) = match criterion {
            AcceptanceCriterion::Simple(_) => {
                (CriterionKind::Simple, 0, Vec::new(), Vec::new(), false)
            }
            AcceptanceCriterion::Extended(check) => (
                CriterionKind::Extended,
                check.exit_code.unwrap_or(0),
                check.stdout_contains.clone(),
                check.stdout_not_contains.clone(),
                check.stderr_empty == Some(true),
            ),
        };
        Self {
            command,
            kind,
            expected_exit,
            stdout_contains: contains,
            stdout_not_contains: not_contains,
            stderr_must_be_empty: stderr_empty,
            timeout_secs: timeout.as_secs(),
            timeout_nanos: timeout.subsec_nanos(),
            confinement,
            zero_test_guard: false,
        }
    }

    /// Fail a run whose test runner selected zero tests (DESIGN D10; plan v2).
    pub(super) fn with_zero_test_guard(mut self, enabled: bool) -> Self {
        self.zero_test_guard = enabled;
        self
    }

    pub(super) fn guards_zero_tests(&self) -> bool {
        self.zero_test_guard
    }

    /// Whether the zero-test guard fails a run that executed `tests_executed`.
    pub(super) fn rejects_zero_tests(&self, tests_executed: Option<u64>) -> bool {
        self.zero_test_guard && tests_executed == Some(0)
    }

    pub(super) fn digest(&self) -> Option<String> {
        let encoded = serde_json::to_vec(self).ok()?;
        Some(crate::utils::sha256_hex(&encoded))
    }

    pub(super) fn expected_exit(&self) -> i32 {
        self.expected_exit
    }

    pub(super) fn stdout_contains(&self) -> &[String] {
        &self.stdout_contains
    }

    pub(super) fn stdout_not_contains(&self) -> &[String] {
        &self.stdout_not_contains
    }

    pub(super) fn timeout(&self) -> Duration {
        Duration::new(self.timeout_secs, self.timeout_nanos)
    }

    pub(super) fn verdict(&self, result: &CriterionResult) -> AssertionVerdict {
        let evaluated = assertions::evaluate(
            &AssertionSpec {
                expected_exit: self.expected_exit,
                stdout_contains: &self.stdout_contains,
                stdout_not_contains: &self.stdout_not_contains,
                stderr_empty: self.stderr_must_be_empty,
                ..Default::default()
            },
            result,
        );
        AssertionVerdict {
            passed: evaluated.passed,
            timed_out: result.timed_out,
            output_complete: evaluated.output_complete,
            exit_code_matched: evaluated.exit_code_matched,
            stdout_contains_matched: evaluated.stdout_contains_matched,
            stdout_not_contains_matched: evaluated.stdout_not_contains_matched,
            stderr_empty_matched: evaluated.stderr_empty_matched,
            tests_executed: None,
            passed_tests: None,
        }
    }

    /// [`Self::verdict`] for a run whose test runner reported `tests_executed`.
    pub(super) fn verdict_with_tests(
        &self,
        result: &CriterionResult,
        tests_executed: Option<u64>,
    ) -> AssertionVerdict {
        let mut verdict = self.verdict(result);
        verdict.passed &= !self.rejects_zero_tests(tests_executed);
        verdict.tests_executed = tests_executed;
        verdict
    }
}

/// Per-assertion proof retained by a certified pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AssertionVerdict {
    pub(super) passed: bool,
    pub(super) timed_out: bool,
    pub(super) output_complete: bool,
    pub(super) exit_code_matched: bool,
    pub(super) stdout_contains_matched: Vec<bool>,
    pub(super) stdout_not_contains_matched: Vec<bool>,
    pub(super) stderr_empty_matched: Option<bool>,
    /// Tests the run executed, when the zero-test guard read a count.
    pub(super) tests_executed: Option<u64>,
    /// Passed test names read from the original output within the cache budget.
    pub(super) passed_tests: Option<Vec<String>>,
}

impl AssertionVerdict {
    fn certifies(&self, contract: &CriterionContract) -> bool {
        self.passed
            && !self.timed_out
            && self.output_complete
            && self.exit_code_matched
            && all_true_with_len(
                &self.stdout_contains_matched,
                contract.stdout_contains.len(),
            )
            && all_true_with_len(
                &self.stdout_not_contains_matched,
                contract.stdout_not_contains.len(),
            )
            && self.stderr_empty_matched == contract.stderr_must_be_empty.then_some(true)
            && !contract.rejects_zero_tests(self.tests_executed)
    }
}

/// Versioned evidence that one fully evaluated criterion passed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CachedCriterionPass {
    pub(super) version: u32,
    pub(super) contract_digest: String,
    pub(super) input_context_digest: String,
    pub(super) original_duration_ms: u64,
    pub(super) actual_exit: i32,
    pub(super) verdict: AssertionVerdict,
    pub(super) stdout_tail: String,
    pub(super) stdout_tail_truncated: bool,
    pub(super) stderr_tail: String,
    pub(super) stderr_tail_truncated: bool,
    pub(super) recorded_at: DateTime<Utc>,
}

impl CachedCriterionPass {
    pub(super) fn from_result(
        contract: &CriterionContract,
        fingerprint: &InputFingerprint,
        result: &CriterionResult,
        original_duration: Duration,
        verdict: AssertionVerdict,
    ) -> Option<Self> {
        let contract_digest = contract.digest()?;
        let actual_exit = result.exit_code?;
        if actual_exit != contract.expected_exit || !verdict.certifies(contract) {
            return None;
        }
        let (stdout_tail, stdout_tail_truncated) = diagnostic_tail(&result.stdout);
        let (stderr_tail, stderr_tail_truncated) = diagnostic_tail(&result.stderr);
        Some(Self {
            version: CACHE_RECORD_VERSION,
            contract_digest,
            input_context_digest: fingerprint.digest.clone(),
            original_duration_ms: millis(original_duration),
            actual_exit,
            verdict,
            stdout_tail,
            stdout_tail_truncated,
            stderr_tail,
            stderr_tail_truncated,
            recorded_at: Utc::now(),
        })
    }

    pub(super) fn certifies(
        &self,
        contract: &CriterionContract,
        fingerprint: &InputFingerprint,
    ) -> bool {
        self.version == CACHE_RECORD_VERSION
            && contract.digest().as_deref() == Some(self.contract_digest.as_str())
            && self.input_context_digest == fingerprint.digest
            && self.actual_exit == contract.expected_exit
            && self.stdout_tail.len() <= DIAGNOSTIC_TAIL_BYTES
            && self.stderr_tail.len() <= DIAGNOSTIC_TAIL_BYTES
            && self.verdict.certifies(contract)
    }
}

fn all_true_with_len(values: &[bool], expected_len: usize) -> bool {
    values.len() == expected_len && values.iter().all(|matched| *matched)
}

fn diagnostic_tail(value: &str) -> (String, bool) {
    (
        clamp_from_front(value, DIAGNOSTIC_TAIL_BYTES).to_string(),
        value.len() > DIAGNOSTIC_TAIL_BYTES,
    )
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod digest_tests {
    use super::*;

    #[test]
    fn contract_digest_is_stable() {
        let contract = CriterionContract {
            command: ContractCommand::Shell("echo ok".into()),
            kind: CriterionKind::Simple,
            expected_exit: 0,
            stdout_contains: vec![],
            stdout_not_contains: vec![],
            stderr_must_be_empty: false,
            timeout_secs: 1,
            timeout_nanos: 0,
            confinement: CommandConfinement::Confined,
            zero_test_guard: false,
        };
        assert_eq!(
            contract.digest().as_deref(),
            Some("878de22bba82a06ce24282f1a356c9fe62d5f08a6e096019b8c74c1cea91cf96")
        );
    }
}
