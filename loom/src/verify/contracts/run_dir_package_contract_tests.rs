//! Contract (D1): a vitest contract with no `cwd` and no vitest config runs
//! from the package root that names vitest, never from the stage working
//! directory, where the package's dependencies do not resolve.

use anyhow::Result;
use tempfile::TempDir;

use crate::plan::schema::ContractSpec;
use crate::testrun::{registry, TestRunnerAdapter};
use crate::verify::contracts::run_dir::{resolve_run, ContractRun};
use crate::verify::contracts::test_support::contract;

/// A worktree holding `dirs` and the empty files `files`.
fn worktree(dirs: &[&str], files: &[&str]) -> TempDir {
    let tmp = TempDir::new().unwrap();
    for dir in dirs {
        std::fs::create_dir_all(tmp.path().join(dir)).unwrap();
    }
    for file in files {
        std::fs::write(tmp.path().join(file), "").unwrap();
    }
    tmp
}

fn spec(file: &str, cwd: Option<&str>) -> ContractSpec {
    ContractSpec {
        file: file.to_string(),
        test: Some("t".to_string()),
        cwd: cwd.map(str::to_string),
        ..contract()
    }
}

fn resolve(
    tmp: &TempDir,
    working_dir: &str,
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    recorded: Option<&str>,
) -> Result<ContractRun> {
    let root = tmp.path();
    resolve_run(contract, adapter, root, &root.join(working_dir), recorded)
}

#[test]
fn a_vitest_contract_runs_from_its_package_root() {
    let tmp = worktree(&["web/src"], &["web/vite.config.ts", "web/src/a.test.ts"]);
    std::fs::write(
        tmp.path().join("web/package.json"),
        r#"{"devDependencies":{"vitest":"^3"}}"#,
    )
    .unwrap();
    let adapter = registry::by_name("vitest");
    assert!(adapter.is_some(), "the vitest adapter is registered");
    let contract = spec("web/src/a.test.ts", None);

    let run = resolve(&tmp, ".", &contract, adapter, None).unwrap();

    assert_eq!(run.cwd, "web", "{run:?}");
    assert!(
        run.command.starts_with("npx vitest run src/a.test.ts"),
        "{}",
        run.command
    );
    assert_eq!(run.dir, tmp.path().join("web").canonicalize().unwrap());
}
