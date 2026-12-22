//! Environment markers refuse environment failures. A compile rejection
//! follows the stage's build-at-base rule.

use super::*;
use crate::testrun::registry;
use crate::verify::contracts::freeze_red_contract_tests::{BASE_REFUSAL, BUILD_REJECTIONS};

fn spec() -> ContractSpec {
    ContractSpec {
        id: "no-follow".to_string(),
        file: "tests/no_follow.rs".to_string(),
        test: Some("no_follow::rejects_symlink".to_string()),
        runner: Some("cargo-test".to_string()),
        cwd: None,
        scenario: "a symlink planted in the path".to_string(),
        rejects: "an open that follows symlinks".to_string(),
    }
}

fn red() -> RunSummary {
    RunSummary {
        executed: Some(1),
        passed: Some(0),
        failed: Some(1),
        ..RunSummary::default()
    }
}

fn judge(summary: RunSummary, stdout: &str, stderr: &str) -> Result<ContractRunReport, String> {
    let compile_rejected = summary.build_failed;
    judge_run(
        &spec(),
        registry::by_name("cargo-test"),
        summary,
        Some(101),
        Some((stdout, stderr)),
        compile_rejected,
        true,
    )
}

#[test]
fn a_red_caused_by_a_refused_sandbox_is_refused() {
    let refused = "sandbox-exec: sandbox_apply: Operation not permitted";

    let error = judge(red(), "", refused).expect_err("an environment red");

    assert!(error.contains("contract 'no-follow' fails for an environment reason"));
    assert!(error.contains("(operation not permitted)"));
    assert!(error.contains("no nested OS sandbox"));
    assert!(judge(RunSummary::default(), refused, "").is_err());
}

#[test]
fn a_red_that_is_the_tests_own_failure_is_accepted() {
    let panic = "assertion `left == right` failed\n  left: 1\n right: 2";

    let report = judge(red(), "", panic).expect("an ordinary red");

    assert_eq!(report.outcome, "failed");
}

#[test]
fn a_build_failure_stays_an_accepted_red_even_with_a_marker_in_its_output() {
    for fixture in BUILD_REJECTIONS {
        let run = fixture.run();
        let stderr = format!("{}\nread-only file system\n", run.stderr);
        let output = RunOutput {
            stdout: &run.stdout,
            stderr: &stderr,
            exit_code: run.exit_code,
        };
        let adapter = fixture.adapter();
        let judge = |build_failed_is_red| {
            judge_run(
                &fixture.contract(),
                Some(adapter),
                adapter.parse(&output),
                output.exit_code,
                Some((output.stdout, output.stderr)),
                adapter.compile_rejected(&output),
                build_failed_is_red,
            )
        };
        assert_eq!(judge(true).unwrap().outcome, BUILD_FAILED);
        let message = judge(false).unwrap_err();
        assert!(message.contains(BASE_REFUSAL), "{message}");
        assert!(message.contains(fixture.diagnostic), "{message}");
    }
}

#[test]
fn a_build_refusal_keeps_the_last_forty_lines_and_caps_bytes() {
    for fixture in BUILD_REJECTIONS {
        let mut run = fixture.run();
        run.stderr.push_str("outside the last forty lines\n");
        run.stderr.push_str(&"line\n".repeat(39));
        run.stderr.push_str("last line\n");
        let judge = |run: &crate::verify::criteria::CriterionResult| {
            judge_prepared_result(
                &fixture.contract(),
                Some(fixture.adapter()),
                run,
                |_| {},
                false,
            )
            .judged
            .unwrap_err()
        };
        let refusal = judge(&run);
        assert!(
            !refusal.contains("outside the last forty lines"),
            "{refusal}"
        );
        assert_eq!(refusal.matches("line\\n").count(), 39, "{refusal}");
        assert!(refusal.ends_with("last line"), "{refusal}");

        run.stderr.push_str(&"é".repeat(2200));
        run.stderr.push_str("last bytes");
        let refusal = judge(&run);
        let output = refusal
            .lines()
            .last()
            .unwrap()
            .strip_prefix("run-output: ")
            .unwrap();
        assert!(output.len() <= 4000, "output has {} bytes", output.len());
        assert!(output.ends_with("last bytes"));
        assert!(!output.contains("last line"));
    }
}

#[test]
fn a_counted_assertion_naming_eperm_keeps_its_verdict() {
    let counted = "running 1 test\ntest signals::kills_child ... FAILED\n\nfailures:\n\n\
                   ---- signals::kills_child stdout ----\nassertion `left == right` failed\n  \
                   left: \"EPERM\"\n right: \"ESRCH\"\n\nfailures:\n    signals::kills_child\n\n\
                   test result: FAILED. 0 passed; 1 failed; 0 ignored\n";

    let report = judge(red(), counted, "");

    assert_eq!(
        report
            .expect("a counted failure is the test's own red")
            .outcome,
        "failed",
        "a counted assertion keeps its verdict"
    );
    let refused = "Error: kill EPERM\nbwrap: setting up uid map: refused";
    assert!(
        judge(RunSummary::default(), "", refused).is_err(),
        "a launcher refusal is still an environment red"
    );
}
