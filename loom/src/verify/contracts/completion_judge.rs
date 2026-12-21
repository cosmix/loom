use crate::plan::schema::ContractSpec;
use crate::testrun::{classify, RunOutcome, RunOutput, TestRunnerAdapter};
use crate::verify::criteria::{CachedRun, ProbeRun};

/// Why `run` does not count as a pass, if it does not.
pub(super) fn judge(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    command: &str,
    run: &ProbeRun,
) -> Option<String> {
    let id = &contract.id;
    if run.timed_out {
        return Some(format!("contract '{id}' timed out running `{command}`"));
    }
    if !run.output_complete {
        return Some(format!(
            "contract '{id}' output capture was incomplete: `{command}`"
        ));
    }
    if let Some(cached) = &run.cached {
        return judge_cached(contract, adapter, command, run.exit_code, cached);
    }
    let output = RunOutput {
        stdout: &run.stdout,
        stderr: &run.stderr,
        exit_code: run.exit_code,
    };
    let outcome = adapter.map(|adapter| classify(&adapter.parse(&output), run.exit_code));
    match outcome {
        Some(RunOutcome::Passed) => None,
        Some(RunOutcome::Failed) => Some(format!("contract '{id}' fails: `{command}`")),
        Some(RunOutcome::BuildFailed) => {
            Some(format!("contract '{id}' does not build: `{command}`"))
        }
        Some(RunOutcome::NotSelected) => Some(format!(
            "contract '{id}': contract test not selected; `{command}` ran no test named '{}'",
            contract.test.as_deref().unwrap_or_default()
        )),
        Some(RunOutcome::Unparsed) | None => judge_exit_code(id, adapter, command, run.exit_code),
    }
}

/// A certified cache hit already proved the exit code and, under the
/// zero-test guard, the count of tests run. Its output is a tail that may hold
/// only the trailing `running 0 tests` blocks of other test binaries, so the
/// recorded count decides instead of a re-parse.
fn judge_cached(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    command: &str,
    exit_code: Option<i32>,
    cached: &CachedRun,
) -> Option<String> {
    let id = &contract.id;
    match cached.tests_executed {
        Some(0) => Some(format!(
            "contract '{id}': contract test not selected; `{command}` ran no test named '{}'",
            contract.test.as_deref().unwrap_or_default()
        )),
        Some(_) if exit_code == Some(0) => None,
        _ => judge_exit_code(id, adapter, command, exit_code),
    }
}

/// No readable test counts: the exit code decides, and a pass says so.
fn judge_exit_code(
    id: &str,
    adapter: Option<&dyn TestRunnerAdapter>,
    command: &str,
    exit_code: Option<i32>,
) -> Option<String> {
    let runner = adapter.map_or("no test-runner adapter", |adapter| adapter.name());
    if exit_code == Some(0) {
        eprintln!(
            "warning: contract '{id}' passed on its exit code alone ({runner} output not parsed)"
        );
        return None;
    }
    let exit = exit_code.map_or_else(|| "a signal".to_string(), |code| format!("exit {code}"));
    Some(format!(
        "contract '{id}' ended with {exit} ({runner} output not parsed): `{command}`"
    ))
}
