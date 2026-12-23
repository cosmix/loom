//! The freeze's checkout of the base (`freeze_base`): what is laid over it,
//! that nothing of the implementers is, and what a restore leaves. Each test
//! runs over a Python project at the repository's top and a Rust crate in a
//! working directory of its own. No test runs a confined command.

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};

use serial_test::serial;

use super::child_base::base_dirs;
use super::freeze_base::FreezeCheckout;
use super::freeze_base_lay::{read_overlays, Overlay};
use super::tests_child::{git, Fixture, STAGE};
use crate::models::stage::{Stage, StageType};
use crate::stage_cache::base_checkout::ensure_freeze_dirs;
use crate::utils::sha256_hex;
use crate::verify::contracts::collection::{ScaffoldEdit, ScaffoldModule};
use crate::verify::contracts::freeze::BASE_UNAVAILABLE_MARK;
use crate::verify::criteria::stage_cache_for;
use crate::verify::impact_tests::base::BaseCheckout;

/// A project committed at the stage's base, its paths relative to
/// `working_dir`.
#[derive(Debug, Clone, Copy)]
struct Project {
    working_dir: &'static str,
    files: &'static [(&'static str, &'static str)],
    /// The untracked contract file, in a directory the base has not.
    contract: &'static str,
    /// The tracked file a scaffold edit names; without a final newline.
    target: &'static str,
}

const PROJECTS: [Project; 2] = [
    Project {
        working_dir: ".",
        files: &[("pkg/__init__.py", "NAME = 'pkg'")],
        contract: "tests/test_new.py",
        target: "pkg/__init__.py",
    },
    Project {
        working_dir: "crates/svc",
        files: &[
            ("Cargo.toml", "[package]\nname = \"svc\"\n"),
            ("src/lib.rs", "pub fn answer() {}"),
        ],
        contract: "tests/new.rs",
        target: "src/lib.rs",
    },
];

impl Project {
    /// `path` from the repository root.
    fn rooted(&self, path: &str) -> String {
        match self.working_dir {
            "." => path.to_string(),
            dir => format!("{dir}/{path}"),
        }
    }

    /// The base text of [`Self::target`].
    fn target_text(&self) -> &'static str {
        let mut files = self.files.iter();
        files.find(|(path, _)| *path == self.target).unwrap().1
    }
}

/// The project committed as the stage's base, and its contract file written
/// in the stage worktree.
struct Site {
    fx: Fixture,
    project: Project,
    stage: Stage,
    base: String,
}

impl Site {
    fn new(project: Project) -> Self {
        let fx = Fixture::new(&[], StageType::Standard);
        for (path, text) in project.files {
            write(&fx.worktree.join(project.rooted(path)), text);
        }
        git(&fx.worktree, &["add", "."]);
        git(&fx.worktree, &["commit", "-q", "-m", "base"]);
        let base = git(&fx.worktree, &["rev-parse", "HEAD"]);
        let stage = Stage {
            id: STAGE.to_string(),
            worktree: Some(STAGE.to_string()),
            working_dir: Some(project.working_dir.to_string()),
            ..Default::default()
        };
        let site = Self {
            fx,
            project,
            stage,
            base,
        };
        write(&site.worktree_file(project.contract), "contract\n");
        site
    }

    fn worktree_file(&self, path: &str) -> PathBuf {
        self.fx.worktree.join(self.project.rooted(path))
    }

    fn prepare(&self) -> FreezeCheckout {
        FreezeCheckout::prepare(&self.fx.work_dir, &self.stage, &self.base).unwrap()
    }

    /// The overlays of `paths`, as the freeze job reads them.
    fn overlays(&self, paths: &[&str]) -> Vec<Overlay> {
        let paths: Vec<String> = paths.iter().map(|path| self.project.rooted(path)).collect();
        read_overlays(&self.fx.worktree, &paths).unwrap()
    }

    fn declare(&self) -> [ScaffoldEdit; 1] {
        [ScaffoldEdit::Declare {
            path: self.project.target.to_string(),
            module: module("contract_tests", true),
        }]
    }

    /// `path` in the checkout, through the directory a contract runs in.
    fn laid(&self, checkout: &FreezeCheckout, path: &str) -> PathBuf {
        checkout.run_root(self.project.working_dir).join(path)
    }
}

fn module(name: &str, test_only: bool) -> ScaffoldModule {
    ScaffoldModule {
        name: name.to_string(),
        test_only,
    }
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
#[serial]
fn freeze_dirs_survive_an_at_base_run() {
    for project in PROJECTS {
        let site = Site::new(project);
        let checkout = site.prepare();
        let marker = checkout.run_root("").join("marker");
        write(&marker, "kept");
        let at_base = base_dirs(&site.fx.work_dir, STAGE, &site.base).unwrap();
        assert!(marker.exists(), "{project:?}");
        assert_ne!(at_base.checkout, checkout.run_root(""));
        assert_ne!(at_base.cache.root(), checkout.cache().root());
        assert!(checkout.cache().root().is_dir(), "the cache stays too");
    }
}

#[test]
#[serial]
fn overlay_writes_the_bytes_read() {
    for project in PROJECTS {
        let site = Site::new(project);
        let files = site.overlays(&[project.contract]);
        write(&site.worktree_file(project.contract), "moved on\n");
        let mut checkout = site.prepare();
        checkout.lay(&files, &[]).unwrap();
        let laid = read(&site.laid(&checkout, project.contract));
        assert_eq!(laid, "contract\n", "{project:?}");
        assert_eq!(files[0].sha256, sha256_hex(b"contract\n"));
        assert_eq!(files[0].path, project.rooted(project.contract));
    }
}

/// A script run by path fails without the bit, for no fault of the contract:
/// the bit is the worktree's, whatever the base or a `#!` line says, and a
/// scaffold target, which no worktree copy decides, keeps the base's.
#[test]
#[serial]
fn a_laid_file_has_the_worktrees_executable_bit() {
    for project in PROJECTS {
        let site = Site::new(project);
        write(&site.worktree_file("run.sh"), "exit 1\n");
        write(&site.worktree_file("data.sh"), "#!/bin/sh\n");
        for path in ["run.sh", project.files[0].0, project.target] {
            let file = site.worktree_file(path);
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let mut paths = vec!["run.sh", "data.sh"];
        let mut expected = vec![true, false];
        if project.files[0].0 != project.target {
            paths.push(project.files[0].0);
            expected.push(true);
        }
        let mut checkout = site.prepare();
        let files = site.overlays(&paths);
        checkout.lay(&files, &site.declare()).unwrap();
        paths.push(project.target);
        expected.push(false);
        let executable: Vec<bool> = (paths.iter())
            .map(|path| {
                let meta = fs::metadata(site.laid(&checkout, path)).unwrap();
                meta.permissions().mode() & 0o100 != 0
            })
            .collect();
        assert_eq!(executable, expected, "{project:?}: {paths:?}");
        let root = checkout.run_root("");
        checkout.restore_base().unwrap();
        let again = BaseCheckout::kept(&root, &site.fx.worktree, &site.base).unwrap();
        assert!(again.reused(), "{project:?}: the base's modes are back");
    }
}

#[test]
#[serial]
fn scaffold_edit_touches_only_the_base_copy() {
    for project in PROJECTS {
        let site = Site::new(project);
        let implementer = format!("{}\nimplementer line\n", project.target_text());
        write(&site.worktree_file(project.target), &implementer);
        let mut edits = site.declare().to_vec();
        edits.push(ScaffoldEdit::CreateRoot {
            paths: vec!["extra/mod.rs".to_string(), "extra.rs".to_string()],
            modules: vec![module("a", false), module("b", true)],
        });
        let mut checkout = site.prepare();
        let files = site.overlays(&[project.contract]);
        checkout.lay(&files, &edits).unwrap();
        assert_eq!(
            read(&site.laid(&checkout, project.target)),
            format!(
                "{}\n#[cfg(test)]\nmod contract_tests;\n",
                project.target_text()
            )
        );
        let created = read(&site.laid(&checkout, "extra/mod.rs"));
        assert_eq!(created, "mod a;\n#[cfg(test)]\nmod b;\n");
        assert!(!site.laid(&checkout, "extra.rs").exists());
        assert_eq!(read(&site.worktree_file(project.target)), implementer);
    }
}

#[test]
#[serial]
fn a_scaffold_edit_of_an_overlaid_file_is_skipped() {
    for project in PROJECTS {
        let site = Site::new(project);
        let declared = "mod contract_tests;\n";
        write(&site.worktree_file(project.target), declared);
        write(&site.worktree_file("extra.rs"), declared);
        let mut edits = site.declare().to_vec();
        edits.push(ScaffoldEdit::CreateRoot {
            paths: vec!["extra/mod.rs".to_string(), "extra.rs".to_string()],
            modules: vec![module("contract_tests", true)],
        });
        let mut checkout = site.prepare();
        let files = site.overlays(&[project.target, "extra.rs"]);
        checkout.lay(&files, &edits).unwrap();
        for path in [project.target, "extra.rs"] {
            assert_eq!(read(&site.laid(&checkout, path)), declared, "{path}");
        }
        assert!(!site.laid(&checkout, "extra/mod.rs").exists());
    }
}

#[test]
#[serial]
fn restore_leaves_a_clean_checkout() {
    for project in PROJECTS {
        let site = Site::new(project);
        write(&site.worktree_file("conftest"), "harness\n");
        let mut checkout = site.prepare();
        let files = site.overlays(&[project.contract, "conftest"]);
        checkout.lay(&files, &site.declare()).unwrap();
        let root = checkout.run_root("");
        let [target, contract, harness] =
            [project.target, project.contract, "conftest"].map(|p| site.laid(&checkout, p));
        assert_ne!(read(&target), project.target_text());
        // A run may delete a file laid for it; the restore still does the rest.
        fs::remove_file(&harness).unwrap();
        checkout.restore_base().unwrap();
        assert_eq!(read(&target), project.target_text(), "{project:?}");
        assert!(!contract.exists(), "{project:?}");
        let again = BaseCheckout::kept(&root, &site.fx.worktree, &site.base).unwrap();
        assert!(again.reused(), "{project:?}: the checkout was not clean");
    }
}

#[test]
#[serial]
fn overlay_refuses_a_link() {
    for project in PROJECTS {
        let site = Site::new(project);
        let files = site.overlays(&[project.contract]);
        let elsewhere = site.fx.work_dir.join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();

        let mut checkout = site.prepare();
        let parent = site.laid(&checkout, "tests");
        symlink(&elsewhere, &parent).unwrap();
        assert!(checkout.lay(&files, &[]).is_err(), "{project:?}: a parent");
        assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
        fs::remove_file(&parent).unwrap();
        fs::create_dir(&parent).unwrap();
        let outside = elsewhere.join("file");
        fs::write(&outside, "outside").unwrap();
        symlink(&outside, site.laid(&checkout, project.contract)).unwrap();
        assert!(checkout.lay(&files, &[]).is_err(), "{project:?}: the file");
        assert_eq!(read(&outside), "outside");

        let contract = site.worktree_file(project.contract);
        let paths = [project.rooted(project.contract)];
        fs::remove_file(&contract).unwrap();
        symlink(&outside, &contract).unwrap();
        assert!(read_overlays(&site.fx.worktree, &paths).is_err());
        fs::remove_dir_all(contract.parent().unwrap()).unwrap();
        fs::write(elsewhere.join(contract.file_name().unwrap()), "x").unwrap();
        symlink(&elsewhere, contract.parent().unwrap()).unwrap();
        assert!(read_overlays(&site.fx.worktree, &paths).is_err());
    }
}

#[test]
#[serial]
fn overlay_refuses_an_escaping_path() {
    for project in PROJECTS {
        let site = Site::new(project);
        write(&site.fx.worktree.parent().unwrap().join("x"), "outside");
        let contract = project.rooted(project.contract);
        let absolute = site.fx.worktree.join(&contract);
        for path in [
            "",
            "../x",
            "/etc/x",
            absolute.to_str().unwrap(),
            &format!("./{contract}"),
            &format!("pkg/../{contract}"),
            &contract.replace("tests/", "tests/./"),
            &contract.replace("tests/", "tests//"),
            "a\0b",
        ] {
            let read = read_overlays(&site.fx.worktree, &[path.to_string()]);
            let error = read.err().unwrap_or_else(|| panic!("{path:?} was read"));
            let error = format!("{error:#}");
            assert!(error.contains("plain relative path"), "{path:?}: {error}");
        }
        let missing = read_overlays(&site.fx.worktree, &["no/such".to_string()]);
        let error = format!("{:#}", missing.err().expect("a missing file"));
        assert!(error.contains("no/such"), "{error}");
    }
}

#[test]
#[serial]
fn moved_names_a_file_the_run_changed() {
    for project in PROJECTS {
        let site = Site::new(project);
        for name in ["gone", "kept"] {
            write(&site.worktree_file(name), name);
        }
        let files = site.overlays(&[project.contract, "gone", "kept"]);
        let mut checkout = site.prepare();
        checkout.lay(&files, &[]).unwrap();
        assert_eq!(checkout.moved(&files).unwrap(), Vec::<String>::new());
        write(&site.worktree_file("kept"), "the worktree copy moves on");
        write(&site.laid(&checkout, project.contract), "contract\nmore\n");
        fs::remove_file(site.laid(&checkout, "gone")).unwrap();
        assert_eq!(
            checkout.moved(&files).unwrap(),
            [project.contract, "gone"].map(|path| project.rooted(path))
        );
    }
}

/// Prepare with entries of digest `wanted`; whether they ran, and the checkout.
fn prepared(site: &Site, wanted: &str) -> (bool, FreezeCheckout) {
    let mut ran = false;
    let made = FreezeCheckout::prepare_with(
        &site.fx.work_dir,
        &site.stage,
        &site.base,
        wanted,
        |_, checkout, cache| {
            ran = true;
            let empty = fs::read_dir(cache.root())?.next().is_none();
            anyhow::ensure!(empty, "the cache is fresh");
            anyhow::ensure!(!checkout.root().join(PLANTED).exists(), "so is the tree");
            Ok(())
        },
    );
    (ran, made.unwrap())
}

/// An ignored path a contract can leave where a provision entry would run it.
const PLANTED: &str = ".venv/bin/python";

/// The writer's code ran in the checkout and with the cache, so an entry, which
/// has the network, runs over neither again.
#[test]
#[serial]
fn provision_runs_only_in_a_checkout_no_contract_has_run_in() {
    let project = Project {
        files: &[(".gitignore", ".venv/\n"), ("pkg/__init__.py", "")],
        ..PROJECTS[0]
    };
    let site = Site::new(project);
    let run_contract = |checkout: FreezeCheckout| {
        write(&checkout.run_root("").join(PLANTED), "planted");
        let modules = checkout.cache().root().join("go-mod/dep");
        write(&modules.join("a.go"), "planted");
        fs::set_permissions(&modules, fs::Permissions::from_mode(0o555)).unwrap();
        checkout
    };
    let (ran, checkout) = prepared(&site, "one");
    assert!(ran, "the first freeze");
    run_contract(checkout).restore_base().unwrap();

    let (ran, checkout) = prepared(&site, "one");
    assert!(!ran, "the same entries: provisioned already");
    assert!(checkout.run_root("").join(PLANTED).exists(), "warm");
    assert!(checkout.cache().root().join("go-mod").exists(), "warm");
    run_contract(checkout).restore_base().unwrap();

    let (ran, checkout) = prepared(&site, "two");
    assert!(ran, "other entries");
    // Killed before its restore: the next job finds the checkout dirty.
    write(&checkout.run_root("").join("laid"), "x");
    run_contract(checkout);
    let (ran, checkout) = prepared(&site, "two");
    assert!(ran, "a dirty checkout was made again");
    run_contract(checkout).restore_base().unwrap();

    let stage_cache = stage_cache_for(&site.fx.work_dir, STAGE).unwrap();
    let dirs = ensure_freeze_dirs(&stage_cache, &site.base).unwrap();
    fs::remove_file(dirs.stamp()).unwrap();
    assert!(prepared(&site, "two").0, "a stamp that is gone");
}

/// A provision that fails leaves no stamp, so the next freeze runs it again.
#[test]
#[serial]
fn a_failed_provision_is_not_taken_for_done() {
    let site = Site::new(PROJECTS[0]);
    let (work_dir, stage) = (&site.fx.work_dir, &site.stage);
    let failed = FreezeCheckout::prepare_with(work_dir, stage, &site.base, "one", |_, _, _| {
        anyhow::bail!("no network")
    });
    assert!(failed.is_err());
    assert!(prepared(&site, "one").0);
}

/// The boundary of a contract run grants its checkout and its cache for
/// writing, and nothing that holds or is the stamp.
#[cfg(target_os = "linux")]
#[test]
#[serial]
fn a_confined_contract_run_cannot_write_the_stamp() {
    use crate::process::sandbox_probe::skip_unless;
    use crate::verify::criteria::{confined_policy, host_launcher, CommandSpec};

    let name = "a_confined_contract_run_cannot_write_the_stamp";
    if skip_unless(host_launcher().is_some(), name, "no OS sandbox launcher") {
        return;
    }
    let site = Site::new(PROJECTS[0]);
    let (_, checkout) = prepared(&site, "one");
    let stage_cache = stage_cache_for(&site.fx.work_dir, STAGE).unwrap();
    let stamp = ensure_freeze_dirs(&stage_cache, &site.base)
        .unwrap()
        .stamp();
    assert_eq!(read(&stamp), "one");
    let root = checkout.run_root("");
    let command = CommandSpec::shell("true");
    let policy = confined_policy(&command, &root, checkout.cache()).unwrap();
    let writable: Vec<&str> = (policy.args.windows(3))
        .filter(|window| matches!(window[0].as_str(), "--bind" | "--bind-try"))
        .map(|window| window[2].as_str())
        .collect();
    for granted in [&root, checkout.cache().root()] {
        let granted = granted.to_str().unwrap();
        assert!(writable.contains(&granted), "{granted}: {writable:?}");
    }
    let reached = writable.iter().find(|dir| stamp.starts_with(dir));
    assert_eq!(reached, None, "{writable:?}");
}

#[test]
#[serial]
fn a_base_that_cannot_be_checked_out_names_the_base_first() {
    let site = Site::new(PROJECTS[0]);
    let unknown = "0123456789".repeat(4);
    for base in [unknown.as_str(), "HEAD"] {
        let made = FreezeCheckout::prepare(&site.fx.work_dir, &site.stage, base);
        let error = format!("{:#}", made.err().expect("no such base"));
        assert!(error.starts_with(BASE_UNAVAILABLE_MARK), "{error}");
    }
}
