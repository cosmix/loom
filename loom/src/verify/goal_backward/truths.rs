//! Truth verification - observable behaviors that must work

use anyhow::Result;
use std::path::Path;

use super::result::{GapType, VerificationGap};
use crate::plan::schema::{CommandConfinement, TruthCheck};
use crate::stage_cache::StageCache;
use crate::verify::criteria::assertions::{evaluate, AssertionSpec};
use crate::verify::criteria::slots;
use crate::verify::criteria::{run_spec_in_optional_stage, CommandSpec, DEFAULT_CHECK_TIMEOUT};

/// Verify enhanced truth checks with extended success criteria
///
/// `tree` is the stage worktree root the commands may use in full (`None`: the
/// working directory is the tree). `confinement` is the stage's resolved level
/// for plan-authored commands; a confined run also uses `cache`, the stage's
/// build caches. In a host job, a check marked `exclusive` holds every check
/// slot while its command runs.
pub fn verify_truth_checks(
    truth_checks: &[TruthCheck],
    working_dir: &Path,
    tree: Option<&Path>,
    confinement: CommandConfinement,
    cache: Option<&StageCache>,
) -> Result<Vec<VerificationGap>> {
    let mut gaps = Vec::new();
    for check in truth_checks {
        let spec = CommandSpec::shell(check.command.as_str());
        let timeout = check.timeout(DEFAULT_CHECK_TIMEOUT);
        let working_dir = Some(working_dir);
        let run =
            || run_spec_in_optional_stage(&spec, tree, working_dir, timeout, confinement, cache);
        let result = if check.exclusive {
            slots::exclusive(run)?
        } else {
            run()?
        };
        let assertions = AssertionSpec {
            expected_exit: check.exit_code.unwrap_or(0),
            stdout_contains: &check.stdout_contains,
            stdout_not_contains: &check.stdout_not_contains,
            stderr_empty: check.stderr_empty == Some(true),
            ..Default::default()
        };
        for failure in evaluate(&assertions, &result).failures {
            gaps.push(VerificationGap::new(
                GapType::TruthFailed,
                format!(
                    "Truth check failed: {}: {failure}",
                    check.description.as_deref().unwrap_or(&check.command)
                ),
                format!("Check command: {}", check.command),
            ));
        }
    }
    Ok(gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::verify::criteria::slots::{JobPool, Pool, SlotMode};
    use std::env;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// A check of `command` that asks for nothing beyond exit 0.
    fn plain_check(command: &str) -> TruthCheck {
        TruthCheck {
            command: command.to_string(),
            stdout_contains: vec![],
            stdout_not_contains: vec![],
            stderr_empty: None,
            exit_code: None,
            timeout_secs: None,
            description: None,
            exclusive: false,
        }
    }

    #[test]
    fn test_verify_truth_checks_exit_code_success() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            exit_code: Some(0),
            description: Some("Test exit code 0".to_string()),
            ..plain_check("echo 'test' && exit 0")
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert!(result.is_empty(), "Expected no gaps for successful check");
    }

    #[test]
    fn test_verify_truth_checks_exit_code_failure() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            exit_code: Some(0),
            description: Some("Test exit code failure".to_string()),
            ..plain_check("exit 1")
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1, "Expected one gap for failed exit code");
        assert!(result[0].description.contains("Truth check failed"));
    }

    #[test]
    fn test_verify_truth_checks_stdout_contains_success() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            command: "echo 'Hello World'".to_string(),
            stdout_contains: vec!["Hello".to_string(), "World".to_string()],
            stdout_not_contains: vec![],
            stderr_empty: None,
            exit_code: None,
            timeout_secs: None,
            description: Some("Test stdout contains".to_string()),
            exclusive: false,
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert!(
            result.is_empty(),
            "Expected no gaps when stdout contains patterns"
        );
    }

    #[test]
    fn test_verify_truth_checks_stdout_contains_failure() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            stdout_contains: vec!["World".to_string()],
            description: Some("Test stdout missing pattern".to_string()),
            ..plain_check("echo 'Hello'")
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1, "Expected one gap for missing pattern");
        assert!(result[0].description.contains("missing expected pattern"));
    }

    #[test]
    fn test_verify_truth_checks_stdout_not_contains_success() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            command: "echo 'Hello World'".to_string(),
            stdout_contains: vec![],
            stdout_not_contains: vec!["ERROR".to_string()],
            stderr_empty: None,
            exit_code: None,
            timeout_secs: None,
            description: Some("Test stdout not contains".to_string()),
            exclusive: false,
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert!(
            result.is_empty(),
            "Expected no gaps when stdout doesn't contain forbidden patterns"
        );
    }

    #[test]
    fn test_verify_truth_checks_stdout_not_contains_failure() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            command: "echo 'ERROR: something went wrong'".to_string(),
            stdout_contains: vec![],
            stdout_not_contains: vec!["ERROR".to_string()],
            stderr_empty: None,
            exit_code: None,
            timeout_secs: None,
            description: Some("Test stdout forbidden pattern".to_string()),
            exclusive: false,
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1, "Expected one gap for forbidden pattern");
        assert!(result[0].description.contains("forbidden pattern"));
    }

    #[test]
    fn test_verify_truth_checks_stderr_empty_success() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            command: "echo 'test'".to_string(),
            stdout_contains: vec![],
            stdout_not_contains: vec![],
            stderr_empty: Some(true),
            exit_code: None,
            timeout_secs: None,
            description: Some("Test stderr empty".to_string()),
            exclusive: false,
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert!(result.is_empty(), "Expected no gaps when stderr is empty");
    }

    #[test]
    fn test_verify_truth_checks_stderr_empty_failure() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            stderr_empty: Some(true),
            description: Some("Test stderr not empty".to_string()),
            ..plain_check("echo 'error' >&2")
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert_eq!(result.len(), 1, "Expected one gap for non-empty stderr");
        assert!(result[0].description.contains("stderr was not empty"));
    }

    #[test]
    fn test_verify_truth_checks_multiple_criteria() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let checks = vec![TruthCheck {
            command: "echo 'Success: operation completed'".to_string(),
            stdout_contains: vec!["Success".to_string()],
            stdout_not_contains: vec!["ERROR".to_string(), "FAIL".to_string()],
            stderr_empty: Some(true),
            exit_code: Some(0),
            timeout_secs: None,
            description: Some("Test all criteria".to_string()),
            exclusive: false,
        }];

        let working_dir = env::temp_dir();
        let result = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::default(),
            None,
        )
        .unwrap();
        assert!(result.is_empty(), "Expected no gaps when all criteria pass");
    }

    #[test]
    fn a_truth_check_times_out_after_its_own_timeout_secs() {
        let checks = vec![TruthCheck {
            timeout_secs: Some(1),
            ..plain_check("sleep 2")
        }];

        let working_dir = env::temp_dir();
        let gaps = verify_truth_checks(
            &checks,
            &working_dir,
            None,
            CommandConfinement::Inherit,
            None,
        )
        .unwrap();
        assert!(
            gaps.iter().any(|gap| gap.description.contains("timed out")),
            "a 2 s command must miss a 1 s timeout: {gaps:?}"
        );
    }

    /// A check that reports `up-<name>` and ends once `go-<name>` exists.
    fn check_until_released(name: &str, exclusive: bool) -> TruthCheck {
        let command = format!(
            "touch up-{name}; n=0; while [ ! -e go-{name} ]; do n=$((n+1)); \
             [ $n -le 300 ] || exit 1; sleep 0.05; done"
        );
        TruthCheck {
            exclusive,
            ..plain_check(&command)
        }
    }

    /// Whether `other` finds a free slot while the check `name` runs in `dir`;
    /// ends the check.
    fn slot_free_beside(name: &str, dir: &Path, other: &Pool) -> bool {
        let start = Instant::now();
        while !dir.join(format!("up-{name}")).exists() {
            assert!(start.elapsed() < Duration::from_secs(15), "it never ran");
            std::thread::sleep(Duration::from_millis(10));
        }
        let free = other.try_one().unwrap().is_some();
        std::fs::write(dir.join(format!("go-{name}")), "").unwrap();
        free
    }

    #[test]
    fn an_exclusive_truth_check_holds_every_slot() {
        let root = tempfile::TempDir::new().unwrap();
        let checkout = tempfile::TempDir::new().unwrap();
        let dir = checkout.path();
        let pool = || Pool::new(root.path(), Arc::new(|| 4)).unwrap();
        let other = pool();
        let _job = slots::enter_job_pool(JobPool {
            pool: pool(),
            mode: SlotMode::One,
            on_wait: Arc::new(|_| {}),
        });
        for (name, exclusive) in [("alone", true), ("beside", false)] {
            let checks = [check_until_released(name, exclusive)];
            let (free, gaps) = std::thread::scope(|scope| {
                let poll = scope.spawn(|| slot_free_beside(name, dir, &other));
                let inherit = CommandConfinement::Inherit;
                let gaps = verify_truth_checks(&checks, dir, None, inherit, None);
                (poll.join().unwrap(), gaps.unwrap())
            });
            assert!(gaps.is_empty(), "{gaps:?}");
            assert_eq!(free, !exclusive, "a slot free beside check '{name}'");
        }
    }

    // Tests for truncate moved to verify/utils.rs
}
