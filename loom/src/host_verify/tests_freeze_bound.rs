//! What a freeze run is bound to beside the bytes of its files: a deletion,
//! an executable bit, the order of the contracts, the run directory. Each
//! contract is a shell command unless a test names a [`Project`]. Every stage but
//! one inherits the test's environment, so its test never skips.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;

use serial_test::serial;

use super::*;
use crate::fs::stage_store::update_stage;
use crate::plan::schema::ContractSpec;

const MOVED: &str = "the contract files changed during the freeze:";
const CHECKOUT_CHANGED: &str = "a contract run changed bound files in the base checkout:";

/// A stage over a base of `files` with `harness` globs and the contracts
/// `(id, file, shell command)`.
fn shell(files: &[(&str, &str)], harness: &[&str], contracts: &[(&str, &str, &str)]) -> Fixture {
    let fx = Fixture::over(shell_contract_worktree, |stage| {
        let spec = |(id, file, test): &(&str, &str, &str)| ContractSpec {
            id: id.to_string(),
            file: file.to_string(),
            test: Some(test.to_string()),
            runner: None,
            ..stage.contracts[0].clone()
        };
        stage.contracts = contracts.iter().map(spec).collect();
        stage.harness = harness.iter().map(|glob| glob.to_string()).collect();
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    });
    fs::remove_file(fx.worktree.join(CONTRACT_FILE)).unwrap();
    for (path, body) in files {
        fx.write(path, body);
        commit_as_base(&fx, path);
    }
    fx
}

/// Commit `path` as the worktree holds it, and make that commit the base.
fn commit_as_base(fx: &Fixture, path: &str) {
    git(&fx.worktree, &["add", path]);
    let hooks_off = "core.hooksPath=/dev/null";
    let commit = ["-c", hooks_off, "commit", "-q", "-m", "next"];
    git(&fx.worktree, &commit);
    git(&fx.worktree, &["update-ref", "refs/heads/main", "HEAD"]);
}

fn set_mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn freeze(fx: &Fixture) -> (JobRecord, JobResult) {
    fx.run(fx.job(JobState::Running))
}

/// `a` turns `b`'s bound script red and `b` puts the bytes back, so a look
/// after the last contract alone sees nothing.
#[test]
#[serial]
fn a_contract_that_rewrites_the_next_ones_file_voids_the_run() {
    let contracts = [
        ("a", "tests/a.sh", "sh tests/a.sh"),
        ("b", "tests/b.sh", "sh tests/b.sh"),
    ];
    let fx = shell(&[], &[], &contracts);
    let rewrite = "cp tests/b.sh tests/b.keep\n\
                   printf 'mv tests/b.keep tests/b.sh\\nexit 1\\n' > tests/b.sh\nexit 1\n";
    fx.write("tests/a.sh", rewrite);
    fx.write("tests/b.sh", "exit 0\n");
    let (record, result) = freeze(&fx);
    let paths = listed_after(error_of(&result), CHECKOUT_CHANGED);
    assert_eq!(paths.trim(), "tests/b.sh");
    assert!(!verdicts(&result).contains(&("contract:b", true)));
    assert!(!fx.has_reports(&record));
}

const LEGACY: &str = "tests/data/legacy.txt";

/// The contract is green on the writer's files: only the deleted file would
/// make it red.
#[test]
#[serial]
fn a_base_harness_file_the_writer_deleted_is_not_in_the_checkout() {
    let test = format!("test ! -e {LEGACY}");
    let contracts = [("c", "tests/c.sh", test.as_str())];
    let fx = shell(&[(LEGACY, "legacy\n")], &["tests/data/**"], &contracts);
    fx.write("tests/c.sh", "\n");
    let before = fx.digest();
    fs::remove_file(fx.worktree.join(LEGACY)).unwrap();
    assert_ne!(fx.digest(), before, "a deletion is a new request");

    let (_, result) = freeze(&fx);
    assert_eq!(result.error, None);
    assert_eq!(verdicts(&result)[0], ("contract:c", false), "{result:?}");
    let restored = fx.in_checkout(LEGACY);
    assert_eq!(restored.as_deref(), Some("legacy\n"), "restored");
}

/// The deleted path back in the checkout would reach the next contract; back
/// in the worktree it is another binding.
#[test]
#[serial]
fn a_deleted_harness_file_that_returns_during_the_run_voids_it() {
    for (in_worktree, mark) in [(false, CHECKOUT_CHANGED), (true, MOVED)] {
        let fx = shell(
            &[(LEGACY, "legacy\n")],
            &["tests/data/**"],
            &[("c", "tests/c.sh", "sh tests/c.sh")],
        );
        fs::remove_file(fx.worktree.join(LEGACY)).unwrap();
        let target = match in_worktree {
            true => fx.worktree.join(LEGACY),
            false => LEGACY.into(),
        };
        let body = format!(
            "mkdir -p tests/data\necho x > '{}'\nexit 1\n",
            target.display()
        );
        fx.write("tests/c.sh", &body);
        let (_, result) = freeze(&fx);
        assert_eq!(listed_after(error_of(&result), mark).trim(), LEGACY);
    }
}

const CHECK: &str = "tests/check.sh";

fn check_script(in_base: bool, body: &str) -> Fixture {
    let base: &[(&str, &str)] = if in_base {
        &[(CHECK, "#!/bin/sh\nexit 9\n")]
    } else {
        &[]
    };
    let fx = shell(base, &[], &[("c", CHECK, "./tests/check.sh")]);
    fx.write(CHECK, body);
    set_mode(&fx.worktree.join(CHECK), 0o755);
    fx
}

/// Exit 126, a script without the bit, is no red of the contract's.
#[test]
#[serial]
fn a_script_the_worktree_marks_executable_runs_in_the_checkout() {
    for (in_base, body) in [
        (true, "#!/bin/sh\nexit 0\n"),
        (false, "exit 0\n"),
        (false, "#!/bin/sh\nexit 0\n"),
    ] {
        let fx = check_script(in_base, body);
        let (_, result) = freeze(&fx);
        let outcome = &result.criteria[0];
        assert!(!outcome.passed, "{in_base}, {body:?}: {result:?}");
        assert!(outcome.summary.contains("exited 0"), "{outcome:?}");
        // The next freeze finds the checkout with the base's own mode.
        assert_eq!(fx.in_checkout(CHECK).is_some(), in_base);
    }
    let fx = check_script(false, "exit 3\n");
    let (_, result) = freeze(&fx);
    assert!(result.passed, "{result:?}");
    assert!(result.criteria[0].summary.contains("exit 3"), "{result:?}");
}

#[test]
#[serial]
fn a_changed_executable_bit_is_a_changed_file() {
    let fx = check_script(false, "exit 3\n");
    let before = fx.digest();
    set_mode(&fx.worktree.join(CHECK), 0o644);
    assert_ne!(fx.digest(), before, "a chmod is a new request");

    let fx = shell(&[], &[HARNESS], &[("c", "tests/c.sh", "sh tests/c.sh")]);
    for (target, mark) in [
        (HARNESS.into(), CHECKOUT_CHANGED),
        (fx.worktree.join(HARNESS), MOVED),
    ] {
        let body = format!("chmod +x '{}'\nexit 1\n", target.display());
        fx.write("tests/c.sh", &body);
        let (_, result) = freeze(&fx);
        assert_eq!(listed_after(error_of(&result), mark).trim(), HARNESS);
    }
}

/// Each change leaves a path loom cannot read as a bound file.
#[test]
#[serial]
fn a_bound_file_that_stops_being_a_plain_file_goes_back_to_the_writer() {
    for change in [
        "rm FILE; ln -s /etc/hostname FILE",
        "rm FILE; mkdir FILE; echo x > FILE/f",
        "head -c 60000000 /dev/zero > FILE",
    ] {
        let fx = shell(&[], &[HARNESS], &[("c", "tests/c.sh", "sh tests/c.sh")]);
        let file = format!("'{}'", fx.worktree.join(HARNESS).display());
        let body = format!("{}\nexit 1\n", change.replace("FILE", &file));
        fx.write("tests/c.sh", &body);
        let (record, result) = freeze(&fx);
        let paths = listed_after(error_of(&result), MOVED);
        assert_eq!(paths.trim(), HARNESS, "{change}");
        let message = refused_with(fx.apply(&record));
        assert!(
            message.starts_with("returned to the contract writer (1 of 3)"),
            "{change}: {message}"
        );
    }
}

#[test]
#[serial]
fn a_later_freeze_can_lay_a_file_where_an_earlier_one_made_a_directory() {
    let contracts = [("c", "tests/c.sh", "exit 1")];
    let fx = shell(&[], &["tests/data/**"], &contracts);
    fx.write("tests/c.sh", "\n");
    fx.write("tests/data/case/deep/input", "x\n");
    let (_, result) = freeze(&fx);
    assert!(result.passed, "{result:?}");
    fs::remove_dir_all(fx.worktree.join("tests/data/case")).unwrap();
    fx.write("tests/data/case", "x\n");
    let (_, result) = freeze(&fx);
    assert!(result.passed, "{result:?}");
}

/// The scaffold and the writer's files take one path to the same crate.
#[test]
#[serial]
fn a_symlinked_working_dir_is_one_directory() {
    let source = Project::Cargo.source(0);
    let files = [
        ("crates/service/Cargo.toml", PACKAGE_MANIFEST),
        ("crates/service/src/lib.rs", source.as_str()),
    ];
    for working_dir in ["link", "./crates/service/"] {
        let fx = Fixture::project_with(Project::Cargo, &files, |stage| {
            stage.working_dir = Some(working_dir.to_string());
            stage.harness = Vec::new();
            stage.contracts[0].file = "src/contract_tests.rs".to_string();
            stage.contracts[0].test = Some("contract_tests::test_new".to_string());
        });
        symlink("crates/service", fx.worktree.join("link")).unwrap();
        commit_as_base(&fx, "link");
        let body = "#[test]\nfn test_new() {\n    assert_eq!(crate::answer(), 42);\n}\n";
        fx.write("crates/service/src/contract_tests.rs", body);
        let (record, result) = freeze(&fx);
        assert!(result.passed, "{working_dir}: {result:?}");
        assert_eq!(fx.reported(&record), "failed", "{working_dir}");
    }
}

/// The implementer's manifest makes `tests` the run directory of the live
/// worktree; the contract ran in the checkout, which has none there.
#[test]
#[serial]
fn the_freeze_records_the_directory_the_contract_ran_in() {
    let fx = Fixture::project(Project::Cargo);
    fx.write("tests/Cargo.toml", PACKAGE_MANIFEST);
    let (record, result) = freeze(&fx);
    assert!(result.passed, "{result:?}");
    let applied = fx.apply(&record);
    assert!(matches!(applied, Applied::FreezeAccepted { .. }));
    let frozen = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(frozen.contracts[0].cwd.as_deref(), Some("."));
}

/// Nothing below the directory is the writer's.
#[test]
#[serial]
fn an_unreadable_directory_of_an_implementer_does_not_refuse_the_freeze() {
    for harness in ["tests/data/**", "**/*.json"] {
        let fx = shell(&[], &[harness], &[("c", "tests/c.sh", "exit 1")]);
        fx.write("tests/c.sh", "\n");
        fx.write("wip/x", "x");
        set_mode(&fx.worktree.join("wip"), 0);
        let (record, result) = freeze(&fx);
        assert!(result.passed, "{harness}: {result:?}");
        let applied = fx.apply(&record);
        set_mode(&fx.worktree.join("wip"), 0o755);
        assert!(
            matches!(applied, Applied::FreezeAccepted { files: 1 }),
            "{harness}: {applied:?}"
        );
    }
}

/// Under loom's own boundary: the contract may write its checkout, and the
/// stamp that keeps provision from running there again stays as loom wrote it.
#[test]
#[serial]
fn a_confined_contract_cannot_change_the_provision_stamp() {
    if confinement_unavailable("a_confined_contract_cannot_change_the_provision_stamp") {
        return;
    }
    let fx = Fixture::new("exit 1");
    let cache = stage_cache_for(&fx.work_dir, STAGE).unwrap();
    let dirs = ensure_freeze_dirs(&cache, &fx.base()).unwrap();
    let stamp = dirs.stamp();
    let written = stamp.display();
    // Seatbelt's refusals print "operation not permitted", which the freeze
    // reads as a red for an environment reason: they are discarded.
    let command = format!(
        "echo x > .git/written; {{ echo x > '{written}'; rm -f '{written}'; \
         mv '{written}' '{written}.gone'; }} 2>/dev/null; exit 1"
    );
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.contracts[0].test = Some(command);
        Ok(())
    })
    .unwrap();
    let (_, result) = freeze(&fx);
    assert!(result.passed, "{result:?}");
    assert!(dirs.checkout.join(".git/written").exists(), "it ran");
    assert_eq!(fs::read_to_string(&stamp).unwrap().len(), 64);
}

const HELPER: &str = "tests/support/helper.sh";

/// A red contract whose test runs a helper only the `harness` glob covers.
fn helper_fixture(glob: &str) -> Fixture {
    let contracts = [("c", "tests/c.sh", "sh tests/support/helper.sh")];
    let fx = shell(&[], &[glob], &contracts);
    fx.write("tests/c.sh", "\n");
    fx.write(HELPER, "exit 1\n");
    fx
}

#[test]
#[serial]
fn a_harness_glob_with_a_dot_prefix_binds_the_helper() {
    let fx = helper_fixture("./tests/support/**");
    let (record, result) = freeze(&fx);
    assert_eq!(result.error, None);
    assert!(matches!(fx.apply(&record), Applied::FreezeAccepted { .. }));
    let frozen = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    let paths: Vec<&str> = frozen.files.iter().map(|file| file.path.as_str()).collect();
    assert!(paths.contains(&HELPER), "{paths:?}");
}

#[test]
#[serial]
fn a_harness_glob_with_a_bracketed_directory_name_binds_its_files() {
    const DATA: &str = "app/[id]/fixtures/a.json";
    let contracts = [(
        "c",
        "tests/c.sh",
        "sh -c 'cat app/*/fixtures/a.json; exit 1'",
    )];
    let fx = shell(&[], &["app/[id]/**"], &contracts);
    fx.write("tests/c.sh", "\n");
    fx.write(DATA, "{}\n");
    let (record, result) = freeze(&fx);
    assert_eq!(result.error, None);
    assert!(matches!(fx.apply(&record), Applied::FreezeAccepted { .. }));
    let frozen = load_freeze(&fx.work_dir, STAGE).unwrap().unwrap();
    assert!(frozen.files.iter().any(|file| file.path == DATA));
}

#[test]
#[serial]
fn a_helper_hidden_by_an_uncommitted_gitignore_returns_to_the_writer() {
    let fx = helper_fixture("tests/support/**");
    let job = fx.job(JobState::Running);
    fx.write("tests/.gitignore", "support/\n");
    let names_both = |text: &str| text.contains(HELPER) && text.contains("tests/.gitignore");

    let refused = digest::freeze_digest(&fx.work_dir, STAGE, &fx.worktree);
    let error = format!(
        "{:#}",
        refused.expect_err("the digest drops no file silently")
    );
    assert!(names_both(&error), "{error}");

    let (record, result) = fx.run(job);
    assert!(names_both(error_of(&result)), "{result:?}");
    let message = refused_with(fx.apply(&record));
    assert!(
        message.starts_with("returned to the contract writer (1 of"),
        "{message}"
    );
}
