//! A compile rejection is red only for stages without a standard dependency.
//! Stopped builds and runs without an exit code are refused.

use std::time::Duration;

use crate::fs::stage_store::save_stage;
use crate::models::stage::{Stage, StageType};
use crate::plan::schema::ContractSpec;
use crate::testrun::{registry, TestRunnerAdapter};
use crate::verify::contracts::freeze::{has_base, judge_prepared_result, BUILD_FAILED};
use crate::verify::contracts::test_support::contract;
use crate::verify::criteria::CriterionResult;

fn ignore(_: &str) {}

fn run(stdout: &str, stderr: &str, exit_code: Option<i32>) -> CriterionResult {
    CriterionResult::new(
        "cargo test".to_string(),
        false,
        stdout.to_string(),
        stderr.to_string(),
        exit_code,
        Duration::ZERO,
        false,
    )
}

pub(crate) const BASE_REFUSAL: &str =
    "does not build at the stage's base, and this stage has a base";

pub(crate) struct BuildRejection {
    runner: &'static str,
    file: &'static str,
    stdout: &'static str,
    stderr: &'static str,
    exit: i32,
    pub(crate) diagnostic: &'static str,
}

impl BuildRejection {
    pub(crate) fn adapter(&self) -> &'static dyn TestRunnerAdapter {
        registry::by_name(self.runner).expect("fixture runner is registered")
    }

    pub(crate) fn contract(&self) -> ContractSpec {
        ContractSpec {
            id: self.runner.to_string(),
            file: self.file.to_string(),
            runner: Some(self.runner.to_string()),
            ..contract()
        }
    }

    pub(crate) fn run(&self) -> CriterionResult {
        CriterionResult::new(
            self.runner.to_string(),
            false,
            self.stdout.to_string(),
            self.stderr.to_string(),
            Some(self.exit),
            Duration::ZERO,
            false,
        )
    }
}

pub(crate) const BUILD_REJECTIONS: [BuildRejection; 3] = [
    BuildRejection {
        runner: "cargo-test",
        file: "tests/x_contract.rs",
        stdout: "",
        stderr: "error[E0432]: unresolved import `fx::x`\n\
                 error: could not compile `fx` (test \"x_contract\") due to 1 previous error\n",
        exit: 101,
        diagnostic: "error[E0432]: unresolved import",
    },
    BuildRejection {
        runner: "pytest",
        file: "tests/test_x.py",
        stdout: "================ ERRORS ================\n\
                 ERROR collecting tests/test_x.py\n\
                 ImportError: cannot import name 'x'\n\
                 Interrupted: 1 error during collection\n",
        stderr: "",
        exit: 2,
        diagnostic: "ImportError: cannot import name 'x'",
    },
    BuildRejection {
        runner: "go-test",
        file: "x_contract_test.go",
        stdout: "FAIL\texample.com/m [build failed]\n",
        stderr: "# example.com/m [build failed]\n./x_contract_test.go:7:2: undefined: Foo\n",
        exit: 1,
        diagnostic: "undefined: Foo",
    },
];

#[test]
fn a_build_stopped_before_the_compiler_is_refused() {
    let adapter = registry::by_name("cargo-test");
    assert!(adapter.is_some(), "the cargo-test adapter is registered");
    let run = run(
        "",
        "error: failed to run `rustc` to learn about target-specific information\n",
        Some(101),
    );
    for build_failed_is_red in [true, false] {
        let judged = judge_prepared_result(&contract(), adapter, &run, ignore, build_failed_is_red);
        let message = judged
            .judged
            .expect_err("the compiler never judged the code");
        assert!(
            message.contains("before the compiler judged the code"),
            "{message}"
        );
    }
}

#[test]
fn a_compiler_rejection_is_an_accepted_red() {
    let adapter = registry::by_name("cargo-test");
    assert!(adapter.is_some(), "the cargo-test adapter is registered");
    let run = run(
        "",
        "error[E0425]: cannot find value `x` in this scope\n\
         error: could not compile `fx` (test \"x_contract\") due to 1 previous error\n",
        Some(101),
    );
    let without_base = judge_prepared_result(&contract(), adapter, &run, ignore, true);
    match &without_base.judged {
        Ok(report) => assert_eq!(report.outcome, BUILD_FAILED),
        Err(message) => panic!("a compiler rejection was refused: {message}"),
    }
    assert!(
        without_base.compile_failed,
        "the adapter reads a compiler rejection"
    );

    let with_base = judge_prepared_result(&contract(), adapter, &run, ignore, false);
    let message = with_base.judged.expect_err("the stage has a base");
    assert!(message.contains(BASE_REFUSAL), "{message}");
}

#[test]
fn build_failed_is_refused_with_a_standard_dependency() {
    for fixture in BUILD_REJECTIONS {
        let judged = judge_prepared_result(
            &fixture.contract(),
            Some(fixture.adapter()),
            &fixture.run(),
            ignore,
            false,
        );
        assert!(judged.compile_failed, "{}", fixture.runner);
        let message = judged.judged.expect_err(fixture.runner);
        assert!(message.contains(BASE_REFUSAL), "{message}");
        assert!(message.contains(fixture.diagnostic), "{message}");
    }
}

#[test]
fn build_failed_is_red_without_one() {
    for fixture in BUILD_REJECTIONS {
        let judged = judge_prepared_result(
            &fixture.contract(),
            Some(fixture.adapter()),
            &fixture.run(),
            ignore,
            true,
        );
        assert!(judged.compile_failed, "{}", fixture.runner);
        assert_eq!(judged.judged.unwrap().outcome, BUILD_FAILED);
    }
}

fn stage_with_contracts() -> Stage {
    Stage {
        id: "feature".to_string(),
        contracts: BUILD_REJECTIONS
            .iter()
            .map(BuildRejection::contract)
            .collect(),
        ..Stage::default()
    }
}

#[test]
fn has_base_is_true_with_a_standard_dependency() {
    let work_dir = tempfile::tempdir().unwrap();
    let skeleton = Stage {
        id: "skeleton".to_string(),
        ..Stage::default()
    };
    save_stage(&skeleton, work_dir.path()).unwrap();

    let mut stage = stage_with_contracts();
    stage.dependencies.push(skeleton.id);
    assert!(has_base(work_dir.path(), &stage).unwrap());
}

#[test]
fn has_base_is_false_without_one() {
    let work_dir = tempfile::tempdir().unwrap();
    let knowledge = Stage {
        id: "research".to_string(),
        stage_type: StageType::Knowledge,
        ..Stage::default()
    };
    save_stage(&knowledge, work_dir.path()).unwrap();

    let mut stage = stage_with_contracts();
    assert!(!has_base(work_dir.path(), &stage).unwrap());
    stage.dependencies.push(knowledge.id);
    assert!(!has_base(work_dir.path(), &stage).unwrap());
}

#[test]
fn has_base_names_an_unreadable_dependency() {
    let work_dir = tempfile::tempdir().unwrap();
    let mut stage = stage_with_contracts();
    stage.dependencies.push("missing-skeleton".to_string());
    let error = has_base(work_dir.path(), &stage).unwrap_err();
    assert!(error.to_string().contains("missing-skeleton"), "{error:#}");
}

#[test]
fn a_run_without_an_exit_code_is_refused() {
    let adapter = registry::by_name("cargo-test");
    assert!(adapter.is_some(), "the cargo-test adapter is registered");
    let stdout = "running 1 test\ntest tests::rejects_x ... FAILED\n\nfailures:\n    \
                  tests::rejects_x\n\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; \
                  0 measured; 0 filtered out; finished in 0.00s\n";
    let judged = judge_prepared_result(&contract(), adapter, &run(stdout, "", None), ignore, true);
    let message = match judged.judged {
        Ok(report) => panic!(
            "a run without an exit code froze as outcome `{}`",
            report.outcome
        ),
        Err(message) => message,
    };
    assert!(message.contains("without an exit code"), "{message}");
}
