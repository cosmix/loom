//! Tests for the freeze job and its application (`freeze`), against a real
//! repository with the stage worktree where loom puts it.
//!
//! A [`Fixture::new`] contract is a shell command (no test-runner adapter), so
//! the run's verdict is its exit code; it runs under loom's real confinement,
//! and its test skips where that cannot start. A [`Project`] contract is a
//! real pytest or cargo test. Its stage inherits the test's environment, as no
//! second boundary starts inside loom's own confinement: the job, its checkout
//! and its commands are the real ones.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use chrono::Utc;
use serial_test::serial;
use tempfile::TempDir;

use super::apply::Applied;
use super::freeze::{apply_freeze_result, run_freeze_job, FreezeRun, REPORTS_FILE};
use super::{digest, new_job_id, store, JobKind, JobRecord, JobResult, JobState};
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{load_stage, save_stage};
use crate::fs::work_dir::WorkDir;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, Stage, StageStatus};
use crate::plan::schema::ContractChoices;
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};
use crate::stage_cache::base_checkout::ensure_freeze_dirs;
use crate::stage_service::contracts::freeze_with_reports;
use crate::stage_service::{handle_freeze_contracts, Response};
use crate::test_git::git;
use crate::utils::sha256_hex;
use crate::verify::contracts::changes::stage_base;
use crate::verify::contracts::refusal::daemon_refusal;
use crate::verify::contracts::store::load_freeze;
use crate::verify::contracts::test_support::{
    contract_stage, contract_worktree, contract_worktree_with, pinned, red_reports,
    shell_contract_worktree, write_files, write_test_freeze, CONTRACT_FILE, PACKAGE_MANIFEST,
};
use crate::verify::criteria::{stage_cache_for, CachePolicy};

#[path = "tests_freeze_bound.rs"]
mod bound;

pub(super) const STAGE: &str = "s1";
pub(super) const HARNESS: &str = "harness.txt";

pub(super) fn confinement_unavailable(test_name: &str) -> bool {
    skip_unless(
        confined_commands_runnable(),
        test_name,
        "loom's confinement cannot start here",
    )
}

/// A project whose base answers 0 where its contract wants 42.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Project {
    Pytest,
    Cargo,
}

const PROJECTS: [Project; 2] = [Project::Pytest, Project::Cargo];

impl Project {
    fn unavailable(self, test_name: &str) -> bool {
        self == Self::Pytest && missing(test_name, "python3", &["-m", "pytest", "--version"])
    }

    fn runner(self) -> &'static str {
        match self {
            Self::Pytest => "pytest",
            Self::Cargo => "cargo-test",
        }
    }

    fn contract_file(self) -> &'static str {
        match self {
            Self::Pytest => "tests/test_new.py",
            Self::Cargo => "tests/new.rs",
        }
    }

    fn source_file(self) -> &'static str {
        match self {
            Self::Pytest => "app/service.py",
            Self::Cargo => "src/lib.rs",
        }
    }

    fn source(self, answer: u32) -> String {
        match self {
            Self::Pytest => format!("def answer():\n    return {answer}\n"),
            Self::Cargo => format!("pub fn answer() -> u32 {{\n    {answer}\n}}\n"),
        }
    }

    /// The contract's file; its test runs `prelude` first.
    fn contract(self, prelude: &str) -> String {
        match self {
            Self::Pytest => format!(
                "from app.service import answer\n\n\ndef test_new():\n{prelude}    \
                 assert answer() == 42\n"
            ),
            Self::Cargo => {
                format!(
                    "#[test]\nfn test_new() {{\n{prelude}    assert_eq!(fx::answer(), 42);\n}}\n"
                )
            }
        }
    }

    /// A statement appending a comment line to the file at `path`.
    fn append(self, path: &str) -> String {
        match self {
            Self::Pytest => format!("    open({path:?}, \"a\").write(\"# moved\\n\")\n"),
            Self::Cargo => format!(
                "    let mut moved = std::fs::OpenOptions::new().append(true).open({path:?}).unwrap();\n    \
                 std::io::Write::write_all(&mut moved, b\"// moved\\n\").unwrap();\n"
            ),
        }
    }

    fn remove(self, path: &str) -> String {
        match self {
            Self::Pytest => format!("    __import__(\"os\").remove({path:?})\n"),
            Self::Cargo => format!("    std::fs::remove_file({path:?}).unwrap();\n"),
        }
    }

    fn copy(self, from: &str, to: &str) -> String {
        match self {
            Self::Pytest => format!("    __import__(\"shutil\").copy({from:?}, {to:?})\n"),
            Self::Cargo => format!("    std::fs::copy({from:?}, {to:?}).unwrap();\n"),
        }
    }
}

/// Whether `program` cannot be started with `args`, which skips `test_name`.
fn missing(test_name: &str, program: &str, args: &[&str]) -> bool {
    let found = Command::new(program).args(args).output();
    let found = found.is_ok_and(|output| output.status.success());
    skip_unless(found, test_name, &format!("{program} {args:?} fails here"))
}

/// The stage worktree holding the contract file and a harness file, the
/// stage's running contract session, and one contract whose test is the
/// shell `command`.
pub(super) struct Fixture {
    _cache_env: crate::test_cache_env::CacheEnv,
    _tmp: TempDir,
    pub(super) work_dir: PathBuf,
    pub(super) worktree: PathBuf,
    pub(super) session_id: String,
}

impl Fixture {
    pub(super) fn new(command: &str) -> Self {
        Self::over(shell_contract_worktree, |stage| {
            stage.contracts[0].runner = None;
            stage.contracts[0].test = Some(command.to_string());
        })
    }

    /// The fixture over a real cargo package (`make_worktree` is
    /// [`contract_worktree`]) with the stage `edit` leaves.
    pub(super) fn cargo(edit: impl FnOnce(&mut Stage)) -> Self {
        Self::over(contract_worktree, edit)
    }

    /// `project` with its contract and [`HARNESS`] written in the worktree.
    fn project(project: Project) -> Self {
        let fx = Self::project_with(project, &[], |_| {});
        fx.write(project.contract_file(), &project.contract(""));
        fx
    }

    /// `project`, whose base also commits `files`, with the stage `edit`
    /// leaves and no contract file yet.
    fn project_with(
        project: Project,
        files: &[(&str, &str)],
        edit: impl FnOnce(&mut Stage),
    ) -> Self {
        let source = project.source(0);
        let mut base = vec![(project.source_file(), source.as_str())];
        base.extend_from_slice(files);
        let make_worktree = |repo: &Path, stage: &str| contract_worktree_with(repo, stage, &base);
        let fx = Self::over(make_worktree, |stage| {
            let contract = &mut stage.contracts[0];
            contract.file = project.contract_file().to_string();
            contract.test = Some("test_new".to_string());
            contract.runner = Some(project.runner().to_string());
            stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
            edit(stage);
        });
        std::fs::remove_file(fx.worktree.join(CONTRACT_FILE)).unwrap();
        fx
    }

    fn over(
        make_worktree: impl FnOnce(&Path, &str) -> PathBuf,
        edit: impl FnOnce(&mut Stage),
    ) -> Self {
        let cache_env = crate::test_cache_env::CacheEnv::pin();
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().canonicalize().unwrap().join("repo");
        let worktree = make_worktree(&repo, STAGE);
        std::fs::write(worktree.join(HARNESS), "harness\n").unwrap();
        let workspace = WorkDir::new(&repo).unwrap();
        workspace.adopt_existing().unwrap();
        let work_dir = workspace.root().to_path_buf();
        let mut session = Session::new();
        session.session_type = SessionType::Contract;
        session.assign_to_stage(STAGE.to_string());
        session.status = SessionStatus::Running;
        save_session(&session, &work_dir).unwrap();
        let mut stage = contract_stage(STAGE, &session.id);
        stage.harness = vec![HARNESS.to_string()];
        edit(&mut stage);
        save_stage(&stage, &work_dir).unwrap();
        Self {
            _cache_env: cache_env,
            _tmp: tmp,
            work_dir,
            worktree,
            session_id: session.id,
        }
    }

    fn write(&self, path: &str, body: &str) {
        write_files(&self.worktree, &[(path, body)]);
    }

    fn base(&self) -> String {
        stage_base(&pinned(&self.worktree), &self.work_dir).unwrap()
    }

    /// The digest a freeze request of the writer carries now.
    pub(super) fn digest(&self) -> String {
        digest::freeze_digest(&self.work_dir, STAGE, &self.worktree).unwrap()
    }

    /// `path` in the stage's kept freeze checkout, `None` when it is absent.
    fn in_checkout(&self, path: &str) -> Option<String> {
        let cache = stage_cache_for(&self.work_dir, STAGE).unwrap();
        let dirs = ensure_freeze_dirs(&cache, &self.base()).unwrap();
        assert!(dirs.checkout.join("README.md").exists(), "a checkout");
        std::fs::read_to_string(dirs.checkout.join(path)).ok()
    }

    /// The outcome the job's reports hold for its one contract.
    fn reported(&self, record: &JobRecord) -> String {
        let bytes = store::load_job_file(&self.work_dir, STAGE, &record.id, REPORTS_FILE).unwrap();
        let file: serde_json::Value = serde_json::from_slice(&bytes.unwrap()).unwrap();
        file["reports"][0]["outcome"].as_str().unwrap().to_string()
    }

    fn has_reports(&self, record: &JobRecord) -> bool {
        let file = store::load_job_file(&self.work_dir, STAGE, &record.id, REPORTS_FILE);
        file.unwrap().is_some()
    }

    /// A current freeze job in `state` for the worktree as it stands now.
    pub(super) fn job(&self, state: JobState) -> JobRecord {
        let record = JobRecord {
            id: new_job_id(),
            submission_order: 0,
            stage_id: STAGE.to_string(),
            session_id: self.session_id.clone(),
            kind: JobKind::Freeze,
            head: self.base(),
            tree_digest: self.digest(),
            cache: CachePolicy::Use,
            criteria: None,
            contracts: false,
            state,
            requests: vec!["r1".to_string()],
            queued_at: Utc::now(),
            started_at: Some(Utc::now()),
            finished_at: None,
            pid: None,
            detail: None,
            at_base: false,
        };
        store::save_current(&self.work_dir, &record).unwrap();
        record
    }

    /// Run `record` and end it as the runner would from its result.
    pub(super) fn run(&self, mut record: JobRecord) -> (JobRecord, JobResult) {
        let result = run_freeze_job(&self.work_dir, &record).unwrap();
        record.state = if result.passed {
            JobState::Passed
        } else {
            JobState::Failed
        };
        record.finished_at = Some(Utc::now());
        store::save_current(&self.work_dir, &record).unwrap();
        (record, result)
    }

    pub(super) fn apply(&self, record: &JobRecord) -> Applied {
        apply_freeze_result(&self.work_dir, record).unwrap()
    }

    pub(super) fn status(&self) -> StageStatus {
        load_stage(STAGE, &self.work_dir).unwrap().status
    }

    pub(super) fn frozen(&self) -> bool {
        load_freeze(&self.work_dir, STAGE).unwrap().is_some()
    }

    /// A passing run, not yet applied.
    pub(super) fn passed_run(&self) -> JobRecord {
        let (record, result) = self.run(self.job(JobState::Running));
        assert!(result.passed, "{result:?}");
        record
    }
}

pub(super) fn verdicts(result: &JobResult) -> Vec<(&str, bool)> {
    let outcomes = result.criteria.iter();
    outcomes.map(|o| (o.label.as_str(), o.passed)).collect()
}

pub(super) fn refused_with(applied: Applied) -> String {
    match applied {
        Applied::FreezeRefused(message) => message,
        other => panic!("expected a refused freeze, got {other:?}"),
    }
}

#[test]
#[serial]
fn red_contracts_pass_and_are_frozen() {
    if confinement_unavailable("red_contracts_pass_and_are_frozen") {
        return;
    }
    let fx = Fixture::new("exit 1");
    let (record, result) = fx.run(fx.job(JobState::Running));
    assert_eq!(
        verdicts(&result),
        [("contract:rejects-x", true), ("format", true)]
    );
    assert_eq!(record.state, JobState::Passed);
    let applied = fx.apply(&record);
    assert!(
        matches!(applied, Applied::FreezeAccepted { files: 2 }),
        "{applied:?}"
    );
    assert!(fx.frozen());
}

#[test]
#[serial]
fn each_contract_outcome_is_appended_to_the_job_progress() {
    if confinement_unavailable("each_contract_outcome_is_appended_to_the_job_progress") {
        return;
    }
    let fx = Fixture::new("exit 1");
    let (record, _) = fx.run(fx.job(JobState::Running));
    let progress = store::read_progress(&fx.work_dir, STAGE, &record.id).unwrap();
    let contract_lines: Vec<_> = progress
        .iter()
        .filter(|outcome| outcome.label.starts_with("contract:"))
        .collect();
    assert_eq!(contract_lines.len(), 1, "{progress:?}");
    assert_eq!(contract_lines[0].label, "contract:rejects-x");
    assert!(contract_lines[0].passed);
}

fn error_of(result: &JobResult) -> &str {
    let error = result.error.as_deref();
    error.unwrap_or_else(|| panic!("the run has no error: {result:?}"))
}

/// The paths `error` lists after `mark`.
fn listed_after<'a>(error: &'a str, mark: &str) -> &'a str {
    let found = error.split_once(mark);
    found.unwrap_or_else(|| panic!("no {mark:?} in {error}")).1
}

#[test]
#[serial]
fn a_bound_file_edited_during_the_run_voids_the_freeze() {
    for project in PROJECTS {
        if project.unavailable("a_bound_file_edited_during_the_run_voids_the_freeze") {
            continue;
        }
        for change in [Project::append, Project::remove] {
            let fx = Fixture::project(project);
            let file = project.contract_file();
            let target = fx.worktree.join(file);
            let prelude = change(project, target.to_str().unwrap());
            let body = project.contract(&prelude);
            fx.write(file, &body);

            let (record, result) = fx.run(fx.job(JobState::Running));
            let now = std::fs::read_to_string(&target).ok();
            assert_ne!(now, Some(body), "the contract ran: {result:?}");
            let paths = listed_after(
                error_of(&result),
                "the contract files changed during the freeze:",
            );
            assert_eq!(paths.trim(), file, "{project:?}");
            assert_eq!(record.state, JobState::Failed);
            assert!(!fx.has_reports(&record), "{project:?}");
        }
    }
}

#[test]
#[serial]
fn a_contract_passing_on_the_worktree_but_failing_at_base_is_red() {
    for project in PROJECTS {
        if project.unavailable("a_contract_passing_on_the_worktree_but_failing_at_base_is_red") {
            continue;
        }
        let fx = Fixture::project(project);
        fx.write(project.source_file(), &project.source(42));
        let (record, result) = fx.run(fx.job(JobState::Running));
        assert!(result.passed, "{project:?}: {result:?}");
        assert_eq!(fx.reported(&record), "failed", "{project:?}");
    }
}

#[test]
#[serial]
fn the_bytes_run_are_the_bytes_bound() {
    for project in PROJECTS {
        if project.unavailable("the_bytes_run_are_the_bytes_bound") {
            continue;
        }
        let fx = Fixture::project(project);
        let file = project.contract_file();
        let seen = fx.work_dir.join("seen");
        let body = project.contract(&project.copy(file, seen.to_str().unwrap()));
        fx.write(file, &body);

        let record = fx.job(JobState::Running);
        let job = FreezeRun::open(&fx.work_dir, &record).unwrap();
        let (mut bound, overlays) = job.bind().unwrap();
        fx.write(file, "changed after the read");
        job.prove_red(&mut bound, &overlays, &[], &mut Vec::new())
            .unwrap();

        assert_eq!(bound.reports[0].outcome, "failed", "{project:?}");
        let ran = std::fs::read_to_string(&seen).unwrap();
        assert_eq!(ran, body, "{project:?}: the bytes read are the bytes run");
        assert_eq!(bound.binding.files[file], sha256_hex(ran.as_bytes()));
    }
}

#[test]
#[serial]
fn a_request_binding_that_differs_from_the_job_binding_is_refused() {
    let edit_contract = |fx: &Fixture, project: Project| {
        fx.write(project.contract_file(), "changed after the request");
    };
    let move_base = |fx: &Fixture, project: Project| {
        fx.write(project.source_file(), &project.source(1));
        git(&fx.worktree, &["add", project.source_file()]);
        let hooks_off = "core.hooksPath=/dev/null";
        git(
            &fx.worktree,
            &["-c", hooks_off, "commit", "-q", "-m", "next"],
        );
        git(&fx.worktree, &["update-ref", "refs/heads/main", "HEAD"]);
    };
    let changes: [fn(&Fixture, Project); 2] = [edit_contract, move_base];
    for project in PROJECTS {
        for change in changes {
            let fx = Fixture::project(project);
            let record = fx.job(JobState::Running);
            change(&fx, project);
            let result = run_freeze_job(&fx.work_dir, &record).unwrap();
            let error = error_of(&result);
            assert!(error.contains("does not match the request"), "{error}");
            assert!(result.criteria.is_empty(), "no contract ran: {result:?}");
        }
    }
}

/// A cargo contract compiled in the crate's module at `dir` ("" is the root),
/// over a base that also holds `files`, with `harness` as its harness glob.
fn module_contract(dir: &str, files: &[(&str, &str)], harness: &str) -> Fixture {
    let file = format!("src/{dir}contract_tests.rs");
    let fx = Fixture::project_with(Project::Cargo, files, |stage| {
        stage.contracts[0].file = file.clone();
        let module = dir.replace('/', "::");
        stage.contracts[0].test = Some(format!("{module}contract_tests::test_new"));
        stage.harness = vec![harness.to_string()];
    });
    let body = "#[test]\nfn test_new() {\n    assert_eq!(crate::answer(), 42);\n}\n";
    fx.write(&file, body);
    fx
}

#[test]
#[serial]
fn an_implementer_edit_of_a_scaffold_target_does_not_refuse_the_freeze() {
    let base = Project::Cargo.source(0);
    let worktree =
        format!("{base}\npub fn added() {{}}\n\n#[cfg(test)]\nmod contract_tests;\nmod other;\n");
    let fx = module_contract("", &[], HARNESS);
    fx.write("src/lib.rs", &worktree);
    fx.write("src/other.rs", "");
    let (record, result) = fx.run(fx.job(JobState::Running));
    assert!(result.passed, "{result:?}");
    assert_eq!(fx.reported(&record), "failed", "the base builds and fails");
    let applied = fx.apply(&record);
    assert!(
        matches!(applied, Applied::FreezeAccepted { files: 2 }),
        "{applied:?}"
    );
    assert_eq!(fx.in_checkout("src/lib.rs"), Some(base), "restored");
}

/// The base already declares `mod device;`, so `src/lib.rs` is no scaffold
/// target and the strict diff never reads it: only the chain check refuses it.
#[test]
#[serial]
fn a_harness_file_that_breaks_the_module_chain_refuses_the_run() {
    let base = format!("mod device;\n{}", Project::Cargo.source(0));
    let files = [("src/lib.rs", base.as_str()), ("src/device/mod.rs", "")];
    let fx = module_contract("device/", &files, "src/lib.rs");
    fx.write("src/lib.rs", &format!("#![cfg(not(test))]\n{base}"));
    let (_, result) = fx.run(fx.job(JobState::Running));
    let problem = listed_after(error_of(&result), "scaffold is not accepted");
    assert!(problem.contains("#![cfg(not(test))]"), "{problem}");
    assert!(result.criteria.is_empty(), "no contract ran: {result:?}");
}

#[test]
#[serial]
fn an_unformatted_implementer_file_does_not_refuse_the_freeze() {
    let name = "an_unformatted_implementer_file_does_not_refuse_the_freeze";
    for project in PROJECTS {
        let (formatter, unformatted) = match project {
            Project::Pytest => ("black", "def  answer( ):\n    return 0\n"),
            Project::Cargo => ("rustfmt", "pub fn  answer( )->u32{0}\n"),
        };
        if project.unavailable(name) || missing(name, formatter, &["--version"]) {
            continue;
        }
        let check = match project {
            Project::Pytest => "black --check .",
            Project::Cargo => "cargo fmt --check",
        };
        for contract_is_formatted in [true, false] {
            let fx = Fixture::project_with(project, &[], |stage| {
                stage.acceptance = vec![AcceptanceCriterion::Simple(check.to_string())];
            });
            fx.write(project.source_file(), unformatted);
            let mut body = project.contract("");
            if !contract_is_formatted {
                body = body.replace("test_new()", "test_new(  )");
            }
            fx.write(project.contract_file(), &body);
            let (_, result) = fx.run(fx.job(JobState::Running));
            assert_eq!(result.error, None, "{project:?}");
            assert_eq!(
                verdicts(&result),
                [
                    ("contract:rejects-x", true),
                    ("format", contract_is_formatted)
                ],
                "{project:?}: {result:?}"
            );
        }
    }
}

#[test]
#[serial]
fn a_contract_run_that_changes_a_bound_file_is_refused() {
    for project in PROJECTS {
        if project.unavailable("a_contract_run_that_changes_a_bound_file_is_refused") {
            continue;
        }
        let fx = Fixture::project(project);
        let file = project.contract_file();
        fx.write(file, &project.contract(&project.append(HARNESS)));
        let (record, result) = fx.run(fx.job(JobState::Running));
        let paths = listed_after(
            error_of(&result),
            "a contract run changed bound files in the base checkout:",
        );
        assert_eq!(paths.trim(), HARNESS, "{project:?}");
        assert_eq!(record.state, JobState::Failed);
        assert!(!fx.has_reports(&record), "{project:?}");
        let kept = std::fs::read_to_string(fx.worktree.join(HARNESS)).unwrap();
        assert_eq!(kept, "harness\n", "{project:?}: the worktree is untouched");
        // A failed run restores its checkout too.
        assert_eq!(fx.in_checkout(HARNESS), None, "{project:?}");
        assert_eq!(fx.in_checkout(file), None, "{project:?}");
    }
}

#[test]
#[serial]
fn a_working_dir_selects_its_own_contract_file() {
    for project in PROJECTS {
        if project.unavailable("a_working_dir_selects_its_own_contract_file") {
            continue;
        }
        let (dir, manifest) = match project {
            Project::Pytest => ("services/api", ""),
            Project::Cargo => ("crates/service", PACKAGE_MANIFEST),
        };
        let file = project.contract_file();
        let beneath = |path: &str| format!("{dir}/{path}");
        // The repository's own test of the same name passes at the base.
        let passing = project.contract("").replace("42", "0");
        let files = [
            (file.to_string(), passing.clone()),
            (beneath("Cargo.toml"), manifest.to_string()),
            (beneath(project.source_file()), project.source(0)),
        ];
        let files = files.each_ref().map(|(p, b)| (p.as_str(), b.as_str()));
        let fx = Fixture::project_with(project, &files, |stage| {
            stage.working_dir = Some(dir.to_string());
            stage.harness = Vec::new();
        });
        let body = project.contract("");
        fx.write(&beneath(file), &body);

        let (record, result) = fx.run(fx.job(JobState::Running));
        assert!(result.passed, "{project:?}: {result:?}");
        assert_eq!(fx.reported(&record), "failed", "{project:?}");
        fx.apply(&record);
        let frozen = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap().files;
        let frozen: Vec<_> = frozen.iter().map(|f| (&*f.path, &*f.sha256)).collect();
        assert_eq!(frozen, [(file, &*sha256_hex(body.as_bytes()))]);
        assert_eq!(fx.in_checkout(file), Some(passing), "{project:?}");
        assert_eq!(fx.in_checkout(&beneath(file)), None, "{project:?}");
    }
}

/// The stage's own cache is one the implementers write.
#[test]
#[serial]
fn the_contracts_run_with_the_freeze_cache() {
    if confinement_unavailable("the_contracts_run_with_the_freeze_cache") {
        return;
    }
    let fx = Fixture::new(r#"case "$GOCACHE" in */stage-freeze/*) exit 1;; *) exit 0;; esac"#);
    let (_, result) = fx.run(fx.job(JobState::Running));
    assert!(result.passed, "{result:?}");
}

#[test]
#[serial]
fn files_that_differ_from_the_verified_hashes_are_not_frozen() {
    let fx = Fixture::new("exit 1");
    let verified = vec![
        (CONTRACT_FILE.to_string(), "0".repeat(64)),
        (HARNESS.to_string(), "0".repeat(64)),
    ];
    let response = freeze_with_reports(
        &fx.work_dir,
        STAGE,
        &fx.session_id,
        &red_reports(),
        &BTreeMap::new(),
        &verified,
    )
    .unwrap();
    let Response::Error { message } = response else {
        panic!("expected a refusal, got {response:?}");
    };
    assert!(
        message.contains("differ from the ones the contract run verified"),
        "{message}"
    );
    assert!(message.contains(CONTRACT_FILE), "{message}");
    assert!(!fx.frozen());
}

#[test]
#[serial]
fn a_superseded_job_is_ignored_and_records_nothing() {
    let fx = Fixture::new("exit 1");
    let mut record = fx.job(JobState::Cancelled);
    record.detail = Some("superseded by abc".to_string());
    let applied = fx.apply(&record);
    assert!(
        matches!(&applied, Applied::Ignored(why) if why == "cancelled: superseded by abc"),
        "{applied:?}"
    );
    assert_eq!(fx.status(), StageStatus::Executing);
    assert_eq!(daemon_refusal(&fx.work_dir, STAGE).unwrap(), None);
}

#[test]
#[serial]
fn a_frozen_stage_is_ignored_and_records_nothing() {
    let fx = Fixture::new("exit 1");
    write_test_freeze(&fx.work_dir, STAGE, &fx.session_id);
    let mut record = fx.job(JobState::Failed);
    record.detail = Some("deadline of 1 s passed".to_string());
    let applied = fx.apply(&record);
    assert!(
        matches!(&applied, Applied::Ignored(why) if why == "already frozen"),
        "{applied:?}"
    );
    assert_eq!(fx.status(), StageStatus::Executing);
    assert_eq!(daemon_refusal(&fx.work_dir, STAGE).unwrap(), None);
}

#[test]
#[serial]
fn only_the_contract_writer_queues_a_freeze_job() {
    let fx = Fixture::new("exit 1");
    let (head, tree) = (fx.base(), fx.digest());
    let request = |session: &str, id: &str| {
        let choices = ContractChoices::new();
        handle_freeze_contracts(&fx.work_dir, STAGE, session, &head, &tree, id, &choices).unwrap()
    };

    let refused = request("someone-else", "r0");
    assert!(matches!(refused, Response::Error { .. }), "{refused:?}");
    assert!(store::load_current(&fx.work_dir, STAGE).unwrap().is_none());

    assert_eq!(request(&fx.session_id, "r1"), Response::Ok);
    assert_eq!(request(&fx.session_id, "r2"), Response::Ok);
    let current = store::load_current(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(current.kind, JobKind::Freeze);
    assert_eq!(current.state, JobState::Queued);
    assert_eq!(current.requests, ["r1", "r2"], "the second request joins");
}
