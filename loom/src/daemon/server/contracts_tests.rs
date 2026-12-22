//! Tests for the freeze handler, against a real git repository with the
//! stage worktree where loom puts it.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{save_stage, update_stage};
use crate::fs::work_dir::WorkDir;
use crate::models::session::{Session, SessionStatus};
use crate::plan::schema::ContractSpec;
use crate::verify::contracts::freeze::prepare_contract;
use crate::verify::contracts::store::{frozen_file_path, load_freeze};
use crate::verify::contracts::test_support::{
    contract_stage, contract_worktree, liquidmon_contract, plant_foreign_git_dir, red_reports,
    shell_contract_worktree, write_files, write_liquidmon, CONTRACT_CONTENT, CONTRACT_FILE,
    LIQUIDMON_FILE,
};
use tempfile::TempDir;

const STAGE: &str = "s1";
const PYTHON_CONTRACT: &str = "tests/test_contract.py";

struct Fixture {
    _tmp: TempDir,
    work_dir: PathBuf,
    worktree: PathBuf,
    session: Session,
}

/// The stage worktree holding the contract file, and the stage's running
/// contract session.
fn fixture() -> Fixture {
    project_fixture(false)
}

fn project_fixture(python: bool) -> Fixture {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    let worktree = if python {
        let worktree = shell_contract_worktree(&repo, STAGE);
        write_files(
            &worktree,
            &[
                ("pytest.ini", "[pytest]\n"),
                (PYTHON_CONTRACT, "def test_rejects_x():\n    assert False\n"),
            ],
        );
        worktree
    } else {
        contract_worktree(&repo, STAGE)
    };
    let workspace = WorkDir::new(&repo).unwrap();
    workspace.adopt_existing().unwrap();
    let work_dir = workspace.root().to_path_buf();

    let mut session = Session::new();
    session.session_type = SessionType::Contract;
    session.assign_to_stage(STAGE.to_string());
    session.status = SessionStatus::Running;
    save_session(&session, &work_dir).unwrap();
    let mut stage = contract_stage(STAGE, &session.id);
    if python {
        stage.contracts[0].file = PYTHON_CONTRACT.to_string();
        stage.contracts[0].runner = Some("pytest".to_string());
        stage.contracts[0].test = Some(format!("{PYTHON_CONTRACT}::test_rejects_x"));
    }
    save_stage(&stage, &work_dir).unwrap();
    Fixture {
        _tmp: tmp,
        work_dir,
        worktree,
        session,
    }
}

/// Freeze from `reports`, as a host run that hashed the files as they stand
/// now would.
fn freeze(fx: &Fixture, reports: &[ContractRunReport]) -> Response {
    freeze_with_reports(
        &fx.work_dir,
        STAGE,
        &fx.session.id,
        reports,
        &run_dirs_now(fx),
        &hashed_now(fx),
    )
    .unwrap()
}

/// The directory a run over the files as they stand now gives each contract;
/// empty when the stage cannot be located.
fn run_dirs_now(fx: &Fixture) -> BTreeMap<String, String> {
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    let Ok(site) = locate(&fx.work_dir, &stage) else {
        return BTreeMap::new();
    };
    let run_dir = |contract: &ContractSpec| {
        let run = prepare_contract(&site.worktree_root, &site.working_dir, contract).ok()?;
        Some((contract.id.clone(), run.run_dir().to_string()))
    };
    stage.contracts.iter().filter_map(run_dir).collect()
}

/// The `(path, sha256)` of every file the freeze reads now; empty when the
/// stage cannot be located (the freeze then refuses for that reason).
fn hashed_now(fx: &Fixture) -> Vec<(String, String)> {
    let stage = load_stage(STAGE, &fx.work_dir).unwrap();
    let Ok(site) = locate(&fx.work_dir, &stage) else {
        return Vec::new();
    };
    read_files(&site, &stage)
        .map(|files| {
            files
                .iter()
                .map(|(path, bytes)| (path.clone(), sha256_hex(bytes)))
                .collect()
        })
        .unwrap_or_default()
}

fn refusal(response: Response) -> String {
    match response {
        Response::Error { message } => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn freeze_handler_records_hashes_and_copies() {
    let mut fx = fixture();

    let response = freeze(&fx, &red_reports());

    assert!(
        matches!(response, Response::ContractsFrozen { files: 1 }),
        "{response:?}"
    );
    let record = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(record.session_id, fx.session.id);
    assert_eq!(record.files.len(), 1);
    assert_eq!(record.files[0].path, CONTRACT_FILE);
    assert_eq!(record.files[0].sha256, sha256_hex(CONTRACT_CONTENT));
    assert_eq!(record.contracts[0].outcome, "failed");
    assert_eq!(record.contracts[0].cwd.as_deref(), Some("."));
    let copy = frozen_file_path(&fx.work_dir, STAGE, CONTRACT_FILE);
    assert_eq!(std::fs::read(copy).unwrap(), CONTRACT_CONTENT);

    fx.session.session_type = SessionType::Stage;
    save_session(&fx.session, &fx.work_dir).unwrap();
    let message = refusal(freeze(&fx, &red_reports()));
    assert!(message.contains("contract session"), "{message}");
}

/// A contract whose file sits in a sub-workspace with its own runner config
/// runs from that sub-workspace, and the record says so.
#[test]
fn freeze_handler_records_the_run_dir_holding_the_runner_config() {
    let fx = fixture();
    std::fs::remove_file(fx.worktree.join(CONTRACT_FILE)).unwrap();
    let web = fx.worktree.join("apps/web");
    std::fs::create_dir_all(web.join("src")).unwrap();
    std::fs::write(web.join("bunfig.toml"), "").unwrap();
    std::fs::write(web.join("src/a.contract.test.ts"), "test('x', () => {});\n").unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts[0].file = "apps/web/src/a.contract.test.ts".to_string();
        stage.contracts[0].runner = Some("bun-test".to_string());
        stage.harness = vec!["apps/web/bunfig.toml".to_string()];
        Ok(())
    })
    .unwrap();
    let mut reports = red_reports();
    reports[0].adapter = Some("bun-test".to_string());

    let response = freeze(&fx, &reports);

    assert!(
        matches!(response, Response::ContractsFrozen { .. }),
        "{response:?}"
    );
    let record = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(record.contracts[0].cwd.as_deref(), Some("apps/web"));
    let file = record.contracts[0].file.as_deref();
    assert_eq!(file, Some("apps/web/src/a.contract.test.ts"));
}

#[test]
fn a_freeze_leaves_a_waiting_stage_waiting() {
    for python in [false, true] {
        let fx = project_fixture(python);
        let reason = "which service should the implementation use?";
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.try_mark_waiting_for_input()?;
            stage.review_reason = Some(reason.to_string());
            Ok(())
        })
        .unwrap();

        let response = freeze(&fx, &reports_for(python));

        assert!(
            matches!(response, Response::ContractsFrozen { .. }),
            "{response:?}"
        );
        let stage = load_stage(STAGE, &fx.work_dir).unwrap();
        assert_eq!(stage.status, StageStatus::WaitingForInput);
        assert_eq!(stage.review_reason.as_deref(), Some(reason));
    }
}

fn reports_for(python: bool) -> Vec<ContractRunReport> {
    let mut reports = red_reports();
    if python {
        reports[0].adapter = Some("pytest".to_string());
        reports[0].exit_code = Some(1);
    }
    reports
}

#[test]
fn freeze_ignores_changes_outside_contracts_and_harness() {
    for python in [false, true] {
        let fx = project_fixture(python);
        let (contract, harness, implementation) = if python {
            (
                PYTHON_CONTRACT,
                "tests/support/helper.py",
                ("app/service.py", "ready = True\n"),
            )
        } else {
            (
                CONTRACT_FILE,
                "tests/support/helper.rs",
                ("src/lib.rs", "pub fn x() {}\n"),
            )
        };
        write_files(&fx.worktree, &[(harness, "\n"), implementation]);
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.harness = vec!["tests/support/*".to_string()];
            Ok(())
        })
        .unwrap();

        let response = freeze(&fx, &reports_for(python));

        assert_eq!(response, Response::ContractsFrozen { files: 2 });
        let record = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
        let paths: BTreeSet<_> = record.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, BTreeSet::from([contract, harness]));
    }
}

/// The scaffold edits a contract in a new module needs are not frozen: only
/// the contract file (and harness matches) are recorded.
#[test]
fn accepted_freeze_with_scaffold_records_only_contract_and_harness() {
    let fx = fixture();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts = vec![liquidmon_contract()];
        Ok(())
    })
    .unwrap();
    write_liquidmon(&fx.worktree);

    let response = freeze(&fx, &red_reports());

    assert!(
        matches!(response, Response::ContractsFrozen { files: 1 }),
        "{response:?}"
    );
    let record = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    let paths: Vec<&str> = record.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, [LIQUIDMON_FILE]);
}

#[test]
fn a_scaffold_file_an_implementer_edited_does_not_refuse_the_freeze() {
    let fx = fixture();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts = vec![liquidmon_contract()];
        Ok(())
    })
    .unwrap();
    write_liquidmon(&fx.worktree);
    write_files(
        &fx.worktree,
        &[(
            "src/device_lock/mod.rs",
            "#[cfg(test)]\nmod contract_tests;\npub fn implementation() {}\n",
        )],
    );

    assert_eq!(
        freeze(&fx, &red_reports()),
        Response::ContractsFrozen { files: 1 }
    );
}

#[test]
fn freeze_handler_refuses_a_fifo_at_a_harness_path() {
    for python in [false, true] {
        let fx = project_fixture(python);
        let bound = if python {
            "tests/support/pipe.py"
        } else {
            "tests/support/pipe.rs"
        };
        let unrelated = if python {
            "app/deep/service.py"
        } else {
            "src/deep/lib.rs"
        };
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.harness = vec!["tests/support/*".to_string()];
            Ok(())
        })
        .unwrap();
        for path in [bound, unrelated] {
            let fifo = fx.worktree.join(path);
            std::fs::create_dir_all(fifo.parent().unwrap()).unwrap();
            nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();
        }
        let reports = reports_for(python);

        let message = refusal(freeze(&fx, &reports));
        assert!(message.contains("FIFO, socket or device node"), "{message}");
        assert!(message.contains(bound), "{message}");
        assert!(!message.contains(unrelated), "{message}");
        assert!(load_freeze(&fx.work_dir, STAGE).unwrap().is_none());

        std::fs::remove_file(fx.worktree.join(bound)).unwrap();
        assert_eq!(
            freeze(&fx, &reports),
            Response::ContractsFrozen { files: 1 }
        );
    }
}

/// The daemon derives the base through the registered git directory.
#[test]
fn freeze_handler_ignores_a_repointed_git_file() {
    for python in [false, true] {
        let fx = project_fixture(python);
        let stage = load_stage(STAGE, &fx.work_dir).unwrap();
        let site = locate(&fx.work_dir, &stage).unwrap();
        let base = changes::stage_base(&site.git, &fx.work_dir).unwrap();
        let marker = plant_foreign_git_dir(&fx.worktree);

        let response = freeze(&fx, &reports_for(python));

        assert_eq!(response, Response::ContractsFrozen { files: 1 });
        assert_eq!(
            load_freeze(&fx.work_dir, STAGE).unwrap().unwrap().base,
            base
        );
        assert!(!marker.exists(), "the daemon ran the stage's clean filter");
    }
}

#[test]
fn a_freeze_by_the_contract_session_the_stage_names_is_admitted_and_the_stage_session_is_refused() {
    for python in [false, true] {
        let mut fx = project_fixture(python);
        let stage = load_stage(STAGE, &fx.work_dir).unwrap();
        let site = locate(&fx.work_dir, &stage).unwrap();
        let base = changes::stage_base(&site.git, &fx.work_dir).unwrap();
        let binding =
            crate::host_verify::digest::freeze_digest(&fx.work_dir, STAGE, &fx.worktree).unwrap();
        let request = |session_id: &str| {
            handle_freeze_contracts(
                &fx.work_dir,
                STAGE,
                session_id,
                &base,
                &binding,
                "r1",
                &ContractChoices::default(),
            )
            .unwrap()
        };

        fx.session.session_type = SessionType::Stage;
        save_session(&fx.session, &fx.work_dir).unwrap();
        let message = refusal(request(&fx.session.id));
        assert!(
            message.contains("only the stage's running contract session may freeze"),
            "{message}"
        );

        fx.session.session_type = SessionType::Contract;
        save_session(&fx.session, &fx.work_dir).unwrap();
        assert_eq!(request(&fx.session.id), Response::Ok);

        let mut stage = stage;
        stage.session = Some("implementer".to_string());
        stage.unit_record.contract_session = Some(fx.session.id.clone());
        assert!(check_freeze_attempt(&stage, &fx.session.id).is_ok());
        assert!(check_freeze_attempt(&stage, "unrelated").is_err());
        assert!(check_freeze_attempt(&stage, "").is_err());
    }
}

#[test]
fn freeze_handler_refuses_a_passing_or_missing_report() {
    let fx = fixture();
    let mut passing = red_reports();
    passing[0].outcome = "passed".to_string();

    assert!(refusal(freeze(&fx, &passing)).contains("only while it fails"));
    assert!(refusal(freeze(&fx, &[])).contains("exactly one run report"));
    assert!(load_freeze(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
fn freeze_handler_refuses_a_stage_that_is_not_standard() {
    let fx = fixture();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.stage_type = StageType::IntegrationVerify;
        Ok(())
    })
    .unwrap();

    let message = refusal(freeze(&fx, &red_reports()));

    assert!(message.contains("no contracts to freeze"), "{message}");
    assert!(load_freeze(&fx.work_dir, STAGE).unwrap().is_none());
}
