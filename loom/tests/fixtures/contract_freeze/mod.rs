//! Fixture of the `contract-freeze` contracts: a repository with one base
//! commit, the stage worktree where loom puts it, the state directory, the
//! running contract session, and the freeze job driven as the daemon drives it.
//!
//! A contract test runs inside loom's confinement, where no second boundary
//! can start, so the fixture stage inherits the test's environment
//! (`CommandConfinement::Inherit`): the freeze job, its checkout and its
//! commands are the real ones, without the OS sandbox around each command.

// bespoke-git-fixture: `isolate_process` sets the process-wide GIT_CONFIG_GLOBAL and GIT_CONFIG_NOSYSTEM (set_var) so the git the freeze job starts from inside the test process inherits that isolation; the shared runner isolates only the git it spawns itself.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;
use std::time::Duration;

use chrono::Utc;
use loom::fs::session_files::save_session;
use loom::fs::stage_store::save_stage;
use loom::host_verify::apply::Applied;
use loom::host_verify::freeze::{apply_freeze_result, run_freeze_job};
use loom::host_verify::wait::{wait_or_request, WaitOutcome, WaitSite};
use loom::host_verify::{new_job_id, store, JobKind, JobRecord, JobResult, JobState};
use loom::models::session::{Session, SessionStatus, SessionType};
use loom::models::stage::{CommandConfinement, Stage, StageStatus, StageType};
use loom::plan::schema::ContractSpec;
use loom::process::sandbox_probe::skip_unless;
use loom::verify::contracts::refusal::{daemon_refusal, DaemonRefusal};
use loom::verify::contracts::store::{load_freeze, FreezeRecord};
use loom::verify::criteria::CachePolicy;
use tempfile::TempDir;

#[path = "../../test_support/mod.rs"]
mod test_support;
use test_support::git_repo::{git, git_checked, TestRepo};

mod projects;
pub use projects::{Contract, Project, Source, EXPECTED, MISSING_SYMBOL};

pub const STAGE: &str = "stage-a";
pub const CONTRACT_ID: &str = "rejects-x";
const DEPENDENCY: &str = "stage-before";
const REPORTS_FILE: &str = "contract-reports.json";

/// What a relayed freeze request names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub head: String,
    pub tree_digest: String,
}

pub struct Fixture {
    _tmp: TempDir,
    pub project: Project,
    pub base: String,
    pub worktree: PathBuf,
    work_dir: PathBuf,
    cache_home: PathBuf,
    scratch_dir: PathBuf,
    session_id: String,
}

impl Fixture {
    /// The stage of `project` with `contract` and its harness file written in
    /// the worktree, and no dependency.
    pub fn new(project: Project, contract: Contract) -> Self {
        Self::with_dependency(project, contract, None)
    }

    /// [`Self::new`] for a stage behind one completed stage of type `dependency`.
    pub fn with_dependency(
        project: Project,
        contract: Contract,
        dependency: Option<StageType>,
    ) -> Self {
        isolate_process();
        let tmp = TempDir::new().expect("create the fixture directory");
        let top = tmp.path().canonicalize().expect("canonical fixture dir");
        let (repo, cache_home) = (top.join("repo"), top.join("cache"));
        fs::create_dir_all(&repo).expect("create the repository directory");
        fs::create_dir_all(&cache_home).expect("create the cache home");
        std::env::set_var("XDG_CACHE_HOME", &cache_home);
        let (base, worktree) = commit_base(&repo, project);
        let work_dir = write_state_dir(&repo);
        let session_id = write_records(&work_dir, project, dependency);
        let fixture = Self {
            _tmp: tmp,
            project,
            base,
            worktree,
            work_dir,
            cache_home,
            scratch_dir: top.join("scratch"),
            session_id,
        };
        fixture.write(project.harness_file(), &format!("{EXPECTED}\n"));
        fixture.write(project.contract_file(), &project.contract(contract));
        fixture
    }

    /// Write `body` at `path` in the stage worktree.
    pub fn write(&self, path: &str, body: &str) {
        write_file(&self.worktree, path, body);
    }

    /// Leave `source` in the implementer's file of the worktree.
    pub fn implement(&self, source: Source) {
        self.write(self.project.source_file(), self.project.source(source));
    }

    /// Commit `path` on the stage branch, as the stage session does.
    pub fn commit(&self, path: &str) {
        git(&self.worktree, &["add", "--", path]);
        git(&self.worktree, &["commit", "-q", "-m", "implement"]);
    }

    /// One call of the writer's freeze command: the request it relayed as
    /// `id`, if any, and what the call ended with.
    pub fn call(&self, id: &str) -> (Option<Request>, WaitOutcome) {
        let site = WaitSite {
            work_dir: &self.work_dir,
            stage_id: STAGE,
            session_id: &self.session_id,
            checkout: &self.worktree,
            knowledge: false,
            kind: JobKind::Freeze,
            cache: CachePolicy::Use,
            criteria: None,
            contracts: None,
            at_base: false,
            scratch_dir: &self.scratch_dir,
            budget: Duration::ZERO,
        };
        let mut relayed = None;
        let outcome = wait_or_request(
            &site,
            &mut |request| {
                relayed = Some(Request {
                    id: id.to_string(),
                    head: request.head.clone(),
                    tree_digest: request.tree_digest.clone(),
                });
                Ok(id.to_string())
            },
            &mut Vec::new(),
        )
        .expect("the wait answers with an outcome");
        (relayed, outcome)
    }

    /// The first request of the writer's freeze command.
    pub fn request(&self) -> Request {
        let (request, outcome) = self.call("r1");
        request.unwrap_or_else(|| panic!("the first call relays a request, got {outcome:?}"))
    }

    /// The running job the daemon queued for `request`.
    pub fn start(&self, request: &Request) -> JobRecord {
        let record = JobRecord {
            id: new_job_id(),
            submission_order: 1,
            stage_id: STAGE.to_string(),
            session_id: self.session_id.clone(),
            kind: JobKind::Freeze,
            head: request.head.clone(),
            tree_digest: request.tree_digest.clone(),
            cache: CachePolicy::Use,
            criteria: None,
            contracts: false,
            at_base: false,
            state: JobState::Running,
            requests: vec![request.id.clone()],
            queued_at: Utc::now(),
            started_at: Some(Utc::now()),
            finished_at: None,
            pid: None,
            detail: None,
        };
        store::save_current(&self.work_dir, &record).expect("save the running job");
        record
    }

    /// Run `record` and end it as the runner does from its result.
    pub fn run(&self, mut record: JobRecord) -> (JobRecord, JobResult) {
        let result = run_freeze_job(&self.work_dir, &record).expect("the job saves its result");
        record.state = if result.passed {
            JobState::Passed
        } else {
            JobState::Failed
        };
        record.finished_at = Some(Utc::now());
        store::save_current(&self.work_dir, &record).expect("save the finished job");
        (record, result)
    }

    /// Request a freeze and run its job.
    pub fn freeze(&self) -> (JobRecord, JobResult) {
        self.run(self.start(&self.request()))
    }

    pub fn apply(&self, record: &JobRecord) -> Applied {
        apply_freeze_result(&self.work_dir, record).expect("apply the finished job")
    }

    /// Apply `record`, which passed, and return the freeze it recorded.
    pub fn frozen(&self, record: &JobRecord, result: &JobResult) -> FreezeRecord {
        assert!(result.passed, "{:?}: {result:?}", self.project);
        let applied = self.apply(record);
        assert!(
            matches!(applied, Applied::FreezeAccepted { files: 2 }),
            "{:?}: {applied:?}",
            self.project
        );
        self.freeze_record().expect("a freeze is recorded")
    }

    pub fn freeze_record(&self) -> Option<FreezeRecord> {
        load_freeze(&self.work_dir, STAGE).expect("read the freeze record")
    }

    /// Apply `record`, which failed, and return the refusal's text.
    pub fn refused(&self, record: &JobRecord) -> String {
        match self.apply(record) {
            Applied::FreezeRefused(message) => message,
            other => panic!("{:?}: expected a refusal, got {other:?}", self.project),
        }
    }

    pub fn refusal(&self) -> DaemonRefusal {
        daemon_refusal(&self.work_dir, STAGE)
            .expect("read the refusal record")
            .expect("a refusal is recorded")
    }

    /// Whether the job left reports for its application.
    pub fn has_reports(&self, record: &JobRecord) -> bool {
        store::load_job_file(&self.work_dir, STAGE, &record.id, REPORTS_FILE)
            .expect("read the job's reports")
            .is_some()
    }

    /// The stage's one freeze checkout of the base commit.
    pub fn freeze_checkout(&self) -> PathBuf {
        let parent = self.cache_home.join("loom").join("stage-freeze");
        let stages = fs::read_dir(&parent)
            .unwrap_or_else(|error| panic!("no freeze checkout below {parent:?}: {error}"));
        let checkouts: Vec<PathBuf> = stages
            .map(|entry| entry.expect("list the checkouts").path().join(&self.base))
            .filter(|path| path.is_dir())
            .collect();
        let [checkout] = checkouts.as_slice() else {
            panic!("expected one freeze checkout of the base, got {checkouts:?}");
        };
        checkout.clone()
    }

    /// Every path the base commit tracks, with its blob's bytes.
    pub fn base_blobs(&self) -> Vec<(String, Vec<u8>)> {
        let listed = git(
            &self.worktree,
            &["ls-tree", "-r", "--name-only", &self.base],
        );
        let paths = listed.lines().map(str::to_string);
        paths
            .map(|path| {
                let blob = format!("{}:{path}", self.base);
                let bytes = git_checked(&self.worktree, &["show", &blob]).stdout;
                (path, bytes)
            })
            .collect()
    }
}

/// Whether a scenario's `project` can run here. The cargo crate always can:
/// cargo runs the scenario itself.
pub fn runnable(project: Project, scenario: &str) -> bool {
    let probe: &[&str] = match project {
        Project::Cargo => return true,
        Project::Pytest => &["python3", "-m", "pytest", "--version"],
        Project::Go => &["go", "version"],
    };
    let found = Command::new(probe[0])
        .args(&probe[1..])
        .output()
        .is_ok_and(|output| output.status.success());
    let runner = project.runner();
    !skip_unless(found, scenario, &format!("{runner} is not installed here"))
}

/// Keep the test's own cargo run, session and host configuration out of the
/// commands a freeze job starts.
fn isolate_process() {
    static ISOLATED: Once = Once::new();
    ISOLATED.call_once(|| {
        for (key, _) in std::env::vars_os() {
            let name = key.to_string_lossy();
            if name.starts_with("LOOM_") || name.starts_with("GIT_") {
                std::env::remove_var(&key);
            }
        }
        for name in [
            "CARGO_TARGET_DIR",
            "CARGO_BUILD_TARGET_DIR",
            "CARGO_BUILD_BUILD_DIR",
            "GOFLAGS",
            "PYTEST_ADDOPTS",
        ] {
            std::env::remove_var(name);
        }
        // The freeze job runs git in this process, so the shared git isolation is
        // read off a command and applied to the process environment.
        let mut git_isolation = Command::new("git");
        test_support::git_repo::isolate(&mut git_isolation);
        for (name, value) in git_isolation.get_envs() {
            match value {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
        for (name, value) in [
            ("RUSTC_WRAPPER", ""),
            ("CARGO_NET_OFFLINE", "true"),
            ("GOTOOLCHAIN", "local"),
            ("GOPROXY", "off"),
            ("PYTEST_DISABLE_PLUGIN_AUTOLOAD", "1"),
        ] {
            std::env::set_var(name, value);
        }
        test_support::isolated_loom_home();
    });
}

fn write_file(root: &Path, path: &str, body: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().expect("the file has a parent")).expect("create dirs");
    fs::write(&full, body).expect("write the file");
}

/// The base commit of `project` on `main` and the stage worktree on its branch.
fn commit_base(repo: &Path, project: Project) -> (String, PathBuf) {
    TestRepo::builder().no_seed().init_in(repo);
    for (path, body) in project.base_files() {
        write_file(repo, path, body);
        git(repo, &["add", "--", path]);
    }
    git(repo, &["commit", "-q", "-m", "base"]);
    let base = git(repo, &["rev-parse", "HEAD"]);
    let worktree = repo.join(".worktrees").join(STAGE);
    let branch = format!("loom/{STAGE}");
    let target = worktree.to_str().expect("a UTF-8 worktree path");
    git(repo, &["worktree", "add", "-q", "-b", &branch, target]);
    (base, worktree)
}

/// The state directory: the main checkout's identity, the merge target and
/// the plan's provision snapshot, which holds no entry.
fn write_state_dir(repo: &Path) -> PathBuf {
    let work_dir = repo.join(".loom").join("work");
    test_support::write_main_checkout_identity(repo, &work_dir);
    let config = "[plan]\nsource_path = \"PLAN-freeze.md\"\nplan_id = \"freeze\"\n\
                  plan_name = \"freeze\"\nbase_branch = \"main\"\n\n\
                  [plan_provision]\nentries = []\n";
    fs::write(work_dir.join("config.toml"), config).expect("write config.toml");
    work_dir
}

/// The stage, the stage it depends on and its running contract session, whose
/// id is returned.
fn write_records(work_dir: &Path, project: Project, dependency: Option<StageType>) -> String {
    let mut session = Session::new();
    session.session_type = SessionType::Contract;
    session.assign_to_stage(STAGE.to_string());
    session.status = SessionStatus::Running;
    save_session(&session, work_dir).expect("save the contract session");
    if let Some(stage_type) = dependency {
        let before = Stage {
            id: DEPENDENCY.to_string(),
            name: DEPENDENCY.to_string(),
            status: StageStatus::Completed,
            stage_type,
            plan_version: 2,
            ..Stage::default()
        };
        save_stage(&before, work_dir).expect("save the dependency");
    }
    let mut stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        status: StageStatus::Executing,
        plan_version: 2,
        session: Some(session.id.clone()),
        worktree: Some(STAGE.to_string()),
        working_dir: Some(".".to_string()),
        dependencies: dependency
            .map(|_| DEPENDENCY.to_string())
            .into_iter()
            .collect(),
        contracts: vec![ContractSpec {
            id: CONTRACT_ID.to_string(),
            file: project.contract_file().to_string(),
            test: Some(project.test().to_string()),
            runner: Some(project.runner().to_string()),
            cwd: None,
            scenario: "x arrives".to_string(),
            rejects: "accepting x".to_string(),
        }],
        harness: vec![project.harness_glob().to_string()],
        ..Stage::default()
    };
    stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    save_stage(&stage, work_dir).expect("save the stage");
    session.id
}
