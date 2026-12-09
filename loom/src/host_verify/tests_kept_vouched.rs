//! Kept test-runner criteria through the host job (`child::run_job`), over a
//! small cargo crate with no dependencies: a completion accepts an earlier
//! pass of a test-runner criterion without running it only when the
//! impact-selected tests gate vouches for every file changed since.
//!
//! The criteria run under loom's confinement (`CommandConfinement::Confined`):
//! an inherited command has no execution digest and is never kept past a
//! passing job. Every test therefore skips where confined commands cannot
//! start (inside a stage's own confinement) and fails instead under
//! `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`; where they start, a cargo that cannot
//! start fails the test. Every test is serial: the fixture pins `HOME`.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serial_test::serial;

use super::child::{completion_config, run_job, JobTree, Progress};
use super::tests_complete_support::{git, Fixture, STAGE};
use super::{new_job_id, store, CriterionOutcome, JobKind, JobResult, JobState, RunOrigin};
use crate::context::graph_store::GraphStore;
use crate::context::refresh::{reconcile_source_graph, SourceGraphScope};
use crate::context::store::{ContextStore, CACHE_RELATIVE_DIR};
use crate::context::worktree_graph::build_for_worktree;
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, StageType, TruthCheck};
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};
use crate::verify::criteria::{run_acceptance_with_config, CachePolicy};

const MANIFEST: &str = "[package]\nname = \"vouch_crate\"\nversion = \"0.1.0\"\n\
                        edition = \"2021\"\n\n[features]\nextra = []\n\n[workspace]\n";

const LIB: &str = "pub mod alpha;\npub mod beta;\npub mod gamma;\n";

const ALPHA: &str = "pub fn alpha_double(value: u32) -> u32 {\n    value * 2\n}\n\n\
                     #[cfg(test)]\n#[path = \"alpha_tests.rs\"]\nmod tests;\n";

/// The alpha test leaves a witness file in the ignored target directory.
const ALPHA_TESTS: &str = "use super::*;\n\n#[test]\nfn alpha_double_doubles() {\n    \
                           let doubled = alpha_double(2);\n    \
                           let witness = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/target/alpha-witness\");\n    \
                           std::fs::write(witness, \"ran\\n\").unwrap();\n    \
                           assert_eq!(doubled, 4);\n}\n";

const BETA: &str = "pub fn beta_triple(value: u32) -> u32 {\n    value * 3\n}\n\n\
                    #[cfg(test)]\n#[path = \"beta_tests.rs\"]\nmod tests;\n";

const BETA_TESTS: &str = "use super::*;\n\n#[test]\nfn beta_triple_triples() {\n    \
                          let tripled = beta_triple(2);\n    assert_eq!(tripled, 6);\n}\n";

/// The only test that reaches `beta_triple` is ignored; another one keeps the
/// criterion from running no test at all.
const BETA_TESTS_IGNORED: &str = "use super::*;\n\n#[test]\n#[ignore]\n\
                                  fn beta_triple_triples() {\n    \
                                  let tripled = beta_triple(2);\n    assert_eq!(tripled, 6);\n}\n\n\
                                  #[test]\nfn beta_name_is_short() {\n    \
                                  let name = \"beta\";\n    assert_eq!(name.len(), 4);\n}\n";

const GAMMA: &str = "pub fn gamma_value() -> u32 {\n    3\n}\n";

const SCRIPT: &str = "scripts/run.sh";

const VOUCHED: &str = "kept: the impact-selected tests cover the change since it ran";

/// `CARGO_HOME` and `RUSTUP_HOME` pinned to the toolchain of the real `HOME`
/// before the fixture pins `HOME` to a temporary directory, so the confined
/// cargo finds its toolchain; restored on drop.
struct Toolchain {
    saved: Vec<(&'static str, Option<OsString>)>,
}

impl Toolchain {
    fn pin() -> Self {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let saved = [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")]
            .into_iter()
            .map(|(name, default)| {
                let saved = std::env::var_os(name);
                let fallback = home.as_ref().map(|home| home.join(default));
                if let Some(dir) = fallback.filter(|dir| saved.is_none() && dir.is_dir()) {
                    std::env::set_var(name, dir);
                }
                (name, saved)
            })
            .collect();
        Self { saved }
    }
}

impl Drop for Toolchain {
    fn drop(&mut self) {
        for (name, value) in &self.saved {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
    }
}

#[derive(Default)]
struct Options {
    no_base_layer: bool,
    beta_ignored: bool,
}

/// A version 2 standard stage whose merge base holds the crate.
struct Crate {
    fx: Fixture,
    _toolchain: Toolchain,
}

impl Crate {
    fn new(options: &Options, acceptance: Vec<AcceptanceCriterion>) -> Self {
        let toolchain = Toolchain::pin();
        let fx = Fixture::new(StageType::Standard, 2);
        let beta_tests = if options.beta_ignored {
            BETA_TESTS_IGNORED
        } else {
            BETA_TESTS
        };
        let files = [
            (".gitignore", ".loom/\n.worktrees/\ntarget/\nCargo.lock\n"),
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", LIB),
            ("src/alpha.rs", ALPHA),
            ("src/alpha_tests.rs", ALPHA_TESTS),
            ("src/beta.rs", BETA),
            ("src/beta_tests.rs", beta_tests),
            ("src/gamma.rs", GAMMA),
            (SCRIPT, "#!/bin/sh\necho base\n"),
        ];
        for (path, content) in files {
            write(&fx.repo, path, content);
        }
        git(&fx.repo, &["add", "."]);
        git(&fx.repo, &["commit", "-q", "-m", "the crate"]);
        if !options.no_base_layer {
            publish_base_layer(&fx.repo, &fx.work_dir);
        }
        git(&fx.worktree, &["merge", "-q", "--ff-only", "main"]);
        let degraded = build_for_worktree(&fx.worktree)
            .expect("the graph")
            .degraded;
        assert_eq!(degraded.is_none(), !options.no_base_layer, "{degraded:?}");
        let krate = Self {
            fx,
            _toolchain: toolchain,
        };
        krate.set_acceptance(acceptance);
        krate.require_cargo();
        krate
    }

    fn set_acceptance(&self, acceptance: Vec<AcceptanceCriterion>) {
        update_stage(STAGE, &self.fx.work_dir, |stage| {
            stage.acceptance = acceptance;
            Ok(())
        })
        .expect("set the acceptance criteria");
    }

    /// Run `cargo --version` through the runner a job uses; fail with its
    /// output when it does not start.
    fn require_cargo(&self) {
        let mut stage = self.fx.load_stage();
        stage.acceptance = vec![simple("cargo --version")];
        let work_dir = &self.fx.work_dir;
        let tree = JobTree::resolve(&stage, work_dir).expect("the job's tree");
        let progress = Arc::new(Progress::new(work_dir, STAGE, &new_job_id()));
        let config = completion_config(&stage, &tree, work_dir, CachePolicy::Bypass, &progress)
            .expect("the job's configuration");
        let dir = tree.paths.acceptance_dir.as_deref();
        let ran = run_acceptance_with_config(&stage, dir, &config).expect("run cargo --version");
        let result = &ran.results()[0];
        assert!(
            result.success,
            "cargo does not start under loom's confinement: exit {:?}\n{}\n{}",
            result.exit_code, result.stdout, result.stderr
        );
    }

    fn commit(&self, path: &str, content: &str) {
        write(&self.fx.worktree, path, content);
        git(&self.fx.worktree, &["add", path]);
        git(&self.fx.worktree, &["commit", "-q", "-m", path]);
    }

    fn job(&self, kind: JobKind) -> JobResult {
        let record = self.fx.record(kind, JobState::Running);
        store::save_current(&self.fx.work_dir, &record).expect("save the record");
        run_job(&self.fx.work_dir, STAGE, &record.id).expect("run_job")
    }

    fn witness(&self) -> PathBuf {
        self.fx.worktree.join("target").join("alpha-witness")
    }
}

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().expect("a parent")).expect("create the directory");
    fs::write(path, content).expect("write the file");
}

/// Publish the source-graph base layer of `repo`'s HEAD where
/// `build_for_worktree` reads it.
fn publish_base_layer(repo: &Path, work_dir: &Path) {
    let revision = git(repo, &["rev-parse", "HEAD"]);
    let store = ContextStore::with_root(repo.join(CACHE_RELATIVE_DIR));
    let graph_store = GraphStore::new(store.root(), work_dir);
    let scope = SourceGraphScope::Base { revision };
    reconcile_source_graph(&store, &graph_store, repo, scope).expect("publish the base layer");
}

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.to_string())
}

fn standard_acceptance() -> Vec<AcceptanceCriterion> {
    [
        "cargo test --lib alpha::",
        "cargo test --lib beta::",
        "sh -c true",
    ]
    .map(simple)
    .to_vec()
}

fn outcome<'a>(result: &'a JobResult, label: &str) -> &'a CriterionOutcome {
    result
        .criteria
        .iter()
        .find(|outcome| outcome.label == label)
        .unwrap_or_else(|| panic!("no outcome for {label}: {result:?}"))
}

fn kept(result: &JobResult, index: usize) -> bool {
    outcome(result, &format!("acceptance-{index}")).origin == Some(RunOrigin::Kept)
}

fn confinement_unavailable(test_name: &str) -> bool {
    skip_unless(
        confined_commands_runnable(),
        test_name,
        "loom's confinement cannot start here",
    )
}

fn alpha_fixed() -> String {
    ALPHA.replace("value * 2", "value + value")
}

#[test]
#[serial]
fn a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for() {
    let name = "a_small_fix_keeps_the_test_criteria_the_impact_gate_vouches_for";
    if confinement_unavailable(name) {
        return;
    }
    let krate = Crate::new(&Options::default(), standard_acceptance());
    let check = krate.job(JobKind::Check);
    assert!(check.passed, "{check:?}");
    krate.commit("src/alpha.rs", &alpha_fixed());
    fs::remove_file(krate.witness()).expect("the check ran the alpha test");

    let completion = krate.job(JobKind::Complete);

    assert!(completion.passed, "{completion:?}");
    for index in [0, 1] {
        let held = outcome(&completion, &format!("acceptance-{index}"));
        assert_eq!(held.origin, Some(RunOrigin::Kept), "{held:?}");
        assert!(held.summary.contains(VOUCHED), "{held:?}");
    }
    assert!(!kept(&completion, 2), "{completion:?}");
    assert!(
        outcome(&completion, "impact-tests").passed,
        "{completion:?}"
    );
    assert!(
        krate.witness().exists(),
        "the gate never ran the alpha test"
    );

    let manifest = format!("# a comment\n{MANIFEST}");
    krate.commit("Cargo.toml", &manifest);
    let again = krate.job(JobKind::Complete);

    assert!(again.passed, "{again:?}");
    assert!((0..3).all(|index| !kept(&again, index)), "{again:?}");
}

/// A check, `change`, then a completion that passes.
fn completion_after(
    name: &str,
    options: &Options,
    acceptance: Vec<AcceptanceCriterion>,
    change: impl FnOnce(&Crate),
) -> Option<JobResult> {
    if confinement_unavailable(name) {
        return None;
    }
    let krate = Crate::new(options, acceptance);
    let check = krate.job(JobKind::Check);
    assert!(check.passed, "{check:?}");
    change(&krate);
    let completion = krate.job(JobKind::Complete);
    assert!(completion.passed, "{completion:?}");
    Some(completion)
}

fn fix_alpha(krate: &Crate) {
    krate.commit("src/alpha.rs", &alpha_fixed());
}

#[test]
#[serial]
fn a_change_no_test_reaches_runs_both_cargo_criteria() {
    let name = "a_change_no_test_reaches_runs_both_cargo_criteria";
    let gamma = GAMMA.replace("    3", "    1 + 2");
    let change = |krate: &Crate| krate.commit("src/gamma.rs", &gamma);
    let options = Options::default();
    let Some(completion) = completion_after(name, &options, standard_acceptance(), change) else {
        return;
    };
    assert!(
        !kept(&completion, 0) && !kept(&completion, 1),
        "{completion:?}"
    );
}

#[test]
#[serial]
fn a_compound_with_a_formatter_runs_after_the_fix() {
    let name = "a_compound_with_a_formatter_runs_after_the_fix";
    let acceptance = vec![simple("cargo fmt --check && cargo test --lib alpha::")];
    let Some(completion) = completion_after(name, &Options::default(), acceptance, fix_alpha)
    else {
        return;
    };
    assert!(!kept(&completion, 0), "{completion:?}");
}

#[test]
#[serial]
fn a_feature_flag_runs_after_the_fix() {
    let name = "a_feature_flag_runs_after_the_fix";
    let acceptance = vec![simple("cargo test --lib alpha:: --features extra")];
    let Some(completion) = completion_after(name, &Options::default(), acceptance, fix_alpha)
    else {
        return;
    };
    assert!(!kept(&completion, 0), "{completion:?}");
}

#[test]
#[serial]
fn an_output_expectation_runs_after_the_fix() {
    let name = "an_output_expectation_runs_after_the_fix";
    let acceptance = vec![AcceptanceCriterion::Extended(TruthCheck {
        command: "cargo test --lib alpha::".to_string(),
        stdout_contains: vec!["test result: ok".to_string()],
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
    })];
    let Some(completion) = completion_after(name, &Options::default(), acceptance, fix_alpha)
    else {
        return;
    };
    assert!(!kept(&completion, 0), "{completion:?}");
}

#[test]
#[serial]
fn an_inconclusive_gate_sends_both_cargo_criteria_through_the_runner() {
    let name = "an_inconclusive_gate_sends_both_cargo_criteria_through_the_runner";
    let options = Options {
        no_base_layer: true,
        ..Options::default()
    };
    let Some(completion) = completion_after(name, &options, standard_acceptance(), |_| {}) else {
        return;
    };
    for index in [0, 1] {
        let origin = outcome(&completion, &format!("acceptance-{index}")).origin;
        let through_runner = matches!(origin, Some(RunOrigin::Ran | RunOrigin::Cached));
        assert!(through_runner, "{completion:?}");
    }
}

#[test]
#[serial]
fn a_mode_change_beside_the_fix_runs_both_cargo_criteria() {
    let name = "a_mode_change_beside_the_fix_runs_both_cargo_criteria";
    if confinement_unavailable(name) {
        return;
    }
    let krate = Crate::new(&Options::default(), standard_acceptance());
    krate.commit(SCRIPT, "#!/bin/sh\necho stage\n");
    let check = krate.job(JobKind::Check);
    assert!(check.passed, "{check:?}");
    git(&krate.fx.worktree, &["update-index", "--chmod=+x", SCRIPT]);
    set_executable(&krate.fx.worktree.join(SCRIPT));
    fix_alpha(&krate);

    let completion = krate.job(JobKind::Complete);

    assert!(completion.passed, "{completion:?}");
    assert!(
        !kept(&completion, 0) && !kept(&completion, 1),
        "{completion:?}"
    );
}

fn set_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("set the executable bit");
}

#[test]
#[serial]
fn an_ignored_witness_vouches_for_nothing() {
    let name = "an_ignored_witness_vouches_for_nothing";
    let options = Options {
        beta_ignored: true,
        ..Options::default()
    };
    let beta = BETA.replace("value * 3", "value + value + value");
    let change = |krate: &Crate| krate.commit("src/beta.rs", &beta);
    let Some(completion) = completion_after(name, &options, standard_acceptance(), change) else {
        return;
    };
    assert!(!kept(&completion, 1), "{completion:?}");
}
