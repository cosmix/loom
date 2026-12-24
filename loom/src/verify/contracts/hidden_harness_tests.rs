//! Tests for `hidden`: which ignored harness files refuse a freeze.

use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::test_git::git;
use crate::verify::contracts::test_support::{contract_worktree, pinned, write_files};

const HELPER: &str = "tests/support/helper.py";

/// A worktree whose base commits `ignores`, with `HELPER` and a cache file
/// written after it.
fn worktree(ignores: &[(&str, &str)]) -> (TempDir, PathBuf, String) {
    let tmp = TempDir::new().unwrap();
    let root = contract_worktree(&tmp.path().join("repo"), "s1");
    write_files(&root, ignores);
    for (path, _) in ignores {
        git(&root, &["add", "-f", path]);
    }
    let commit = ["-c", "core.hooksPath=/dev/null", "commit", "-q"];
    git(
        &root,
        &[&commit[..], &["--allow-empty", "-m", "x"]].concat(),
    );
    let base = git(&root, &["rev-parse", "HEAD"]);
    write_files(&root, &[(HELPER, "x = 1\n")]);
    (tmp, root, base)
}

fn check(root: &Path, base: &str, glob: &str) -> Result<()> {
    let harness = [glob.to_string()];
    check_hidden_harness(&pinned(root), root, base, &harness, "s1")
}

fn refusal(root: &Path, base: &str, glob: &str) -> String {
    let error = check(root, base, glob).expect_err("a harness file the freeze cannot see");
    format!("{error:#}")
}

const TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# made by a tool\n";

#[test]
fn a_file_hidden_by_a_rule_of_the_base_stays_ignored() {
    let rules = "__pycache__/\n!docs/keep\n";
    let (_tmp, root, base) = worktree(&[(".gitignore", rules)]);
    write_files(&root, &[("tests/__pycache__/a:b\tc\nd.pyc", "")]);
    check(&root, &base, "tests/**").unwrap();

    // Rules that leave the cache file as it was: one added, one dropped.
    write_files(&root, &[(".gitignore", "dist/\n__pycache__/\n")]);

    check(&root, &base, "./tests/**").unwrap();
}

#[test]
fn a_rule_added_since_the_base_refuses_and_names_the_file_and_the_rule_source() {
    for source in [".gitignore", "tests/.gitignore"] {
        let (_tmp, root, base) = worktree(&[(".gitignore", "dist/\n")]);
        write_files(&root, &[(source, "dist/\nsupport/\n")]);

        for glob in ["tests/**", "**/*.py"] {
            let error = refusal(&root, &base, glob);
            let expected = format!("{HELPER} {HIDDEN_HARNESS_MARK} {source},");
            assert!(error.contains(&expected), "{error}");
            assert!(error.contains("Remove the ignore rule"), "{error}");
        }
    }
}

#[test]
fn a_committed_rule_added_since_the_base_refuses() {
    let (_tmp, root, base) = worktree(&[]);
    write_files(&root, &[("tests/.gitignore", "support/\n")]);
    git(&root, &["add", "tests/.gitignore"]);
    let commit = ["-c", "core.hooksPath=/dev/null", "commit", "-q", "-m", "y"];
    git(&root, &commit);

    let error = refusal(&root, &base, "tests/**");

    assert!(error.contains("tests/.gitignore"), "{error}");
}

#[test]
fn a_negation_of_the_base_that_no_longer_wins_refuses() {
    let kept = "tests/support/*\n!tests/support/helper.py\n";
    let (_tmp, root, base) = worktree(&[(".gitignore", kept)]);
    check(&root, &base, "tests/**").unwrap();

    for rules in [
        "tests/support/*\n".to_string(),
        format!("{kept}tests/support/*\n"),
        "!tests/support/helper.py\ntests/support/*\n".to_string(),
    ] {
        write_files(&root, &[(".gitignore", &rules)]);
        let error = refusal(&root, &base, "tests/**");
        assert!(error.contains(HELPER), "{rules:?}: {error}");
    }
}

#[test]
fn a_rule_the_index_does_not_admit_to_refuses() {
    let (_tmp, root, base) = worktree(&[(".gitignore", "dist/\n")]);
    git(&root, &["update-index", "--skip-worktree", ".gitignore"]);
    write_files(&root, &[(".gitignore", "support/\n")]);
    refusal(&root, &base, "tests/**");
}

#[test]
fn a_file_the_base_tracks_against_its_own_rule_refuses_once_the_index_drops_it() {
    let (_tmp, root, base) = worktree(&[(".gitignore", "support/\n"), (HELPER, "")]);
    check(&root, &base, "tests/**").unwrap();
    git(&root, &["rm", "-q", "--cached", HELPER]);
    let error = refusal(&root, &base, "tests/**");
    assert!(error.contains(HELPER), "{error}");
}

#[test]
fn an_untracked_ignore_file_that_hides_itself_refuses() {
    let (_tmp, root, base) = worktree(&[]);
    write_files(&root, &[("tests/support/.gitignore", "*\n")]);
    let error = refusal(&root, &base, "tests/support/*.py");
    assert!(error.contains("tests/support/.gitignore"), "{error}");
}

/// A listing never ignores a `.gitignore` for its own name, so neither may the
/// reading of the base.
#[test]
fn a_hidden_ignore_file_counts_although_the_base_ignores_its_name() {
    let (_tmp, root, base) = worktree(&[(".gitignore", ".gitignore\n*.py\n")]);
    let rules = ".gitignore\n*.py\nsupport/\n";
    write_files(
        &root,
        &[(".gitignore", rules), ("tests/support/.gitignore", "")],
    );
    let error = refusal(&root, &base, "tests/**");
    assert!(error.contains("tests/support/.gitignore is"), "{error}");
    assert!(!error.contains(HELPER), "{error}");
}

#[test]
fn a_rule_of_the_base_above_the_working_directory_counts() {
    let ignores = [("svc/a/.gitignore", "keep\n"), (".gitignore", "*.cache\n")];
    let (_tmp, root, base) = worktree(&ignores);
    let (cached, helper) = ("svc/a/tests/x.cache", "svc/a/tests/x.py");
    write_files(&root, &[(cached, ""), (helper, "")]);
    let harness = ["tests/**".to_string()];
    let dir = root.join("svc/a");
    let judge = || check_hidden_harness(&pinned(&root), &dir, &base, &harness, "s1");
    judge().unwrap();

    write_files(&root, &[(".gitignore", "*.cache\n*.py\n")]);
    let error = format!("{:#}", judge().unwrap_err());
    assert!(error.contains(helper) && !error.contains(cached), "{error}");
}

#[test]
fn a_file_outside_the_harness_globs_is_not_read() {
    let (_tmp, root, base) = worktree(&[]);
    write_files(&root, &[("tests/.gitignore", "support/\n")]);

    check(&root, &base, "fixtures/**").unwrap();
}

#[test]
fn a_long_refusal_names_some_files_and_counts_the_rest() {
    let (_tmp, root, base) = worktree(&[]);
    for index in 0..30 {
        write_files(&root, &[(&format!("tests/data/{index}.json"), "")]);
    }
    write_files(&root, &[("tests/.gitignore", "data/\n")]);
    let error = refusal(&root, &base, "tests/**");
    assert_eq!(error.matches(HIDDEN_HARNESS_MARK).count(), 20, "{error}");
    assert!(error.contains("10 more"), "{error}");
}

#[test]
fn the_contents_of_a_tools_own_directory_do_not_refuse() {
    let (_tmp, root, base) = worktree(&[]);
    write_files(
        &root,
        &[
            (".venv/.gitignore", "*\n"),
            (".venv/pyvenv.cfg", "home = /usr\n"),
            (".venv/lib/fixtures/a.json", ""),
            ("tests/.pytest_cache/.gitignore", "*\n"),
            ("tests/.pytest_cache/CACHEDIR.TAG", TAG),
            ("tests/.pytest_cache/v/a.json", ""),
        ],
    );
    for glob in ["**/fixtures/**", "**/*.json", "tests/**"] {
        check(&root, &base, glob).unwrap();
    }

    // A glob that names the directory, or a place in it, means its contents.
    for glob in [
        ".venv/**",
        ".venv/lib/fixtures/*.json",
        "tests/.pytest_cache/**",
    ] {
        refusal(&root, &base, glob);
    }
}

#[test]
fn a_directory_without_a_tools_marker_refuses() {
    for (marker, content) in [
        ("note.txt", TAG),
        (
            "CACHEDIR.TAG",
            "Signature: 8a477f597d28d172789f06886806bc5\n",
        ),
    ] {
        let (_tmp, root, base) = worktree(&[]);
        write_files(
            &root,
            &[
                ("tests/support/.gitignore", "*\n"),
                (&format!("tests/support/{marker}"), content),
            ],
        );
        refusal(&root, &base, "tests/**");
    }

    // Neither a link to a marker nor one in a directory with tracked files.
    let (_tmp, root, base) = worktree(&[("tests/support/base.txt", "")]);
    let rules = ("tests/support/.gitignore", "*\n");
    write_files(&root, &[rules, ("tests/support/pyvenv.cfg", "")]);
    refusal(&root, &base, "tests/**");
    let (_tmp, root, base) = worktree(&[]);
    write_files(&root, &[rules, ("venv.cfg", "")]);
    std::os::unix::fs::symlink("../../venv.cfg", root.join("tests/support/pyvenv.cfg")).unwrap();
    refusal(&root, &base, "tests/**");
}

#[test]
fn a_nested_repository_that_may_hold_a_match_refuses() {
    let (_tmp, root, base) = worktree(&[]);
    git(&root, &["init", "-q", "tests/support"]);
    for glob in ["tests/**", "**/*.py", "tests/support/data/*.json"] {
        let error = refusal(&root, &base, glob);
        assert!(error.contains("tests/support/ "), "{error}");
        assert!(error.contains(HIDDEN_HARNESS_MARK), "{error}");
    }
    check(&root, &base, "fixtures/**").unwrap();

    // Hidden by a new rule as well.
    write_files(&root, &[("tests/.gitignore", "support/\n")]);
    for glob in ["tests/**", "tests/support/data/*.json"] {
        let error = refusal(&root, &base, glob);
        assert!(error.contains("tests/support/ "), "{error}");
    }
}

#[test]
fn a_nested_repository_the_base_ignores_stays_ignored() {
    let (_tmp, root, base) = worktree(&[(".gitignore", "vendor/\n")]);
    git(&root, &["init", "-q", "vendor/dep"]);
    write_files(&root, &[("vendor/dep/a.json", "")]);
    check(&root, &base, "**/*.json").unwrap();
}

#[test]
fn a_nested_repository_recorded_in_the_index_refuses() {
    let (_tmp, root, base) = worktree(&[]);
    let link = format!("160000,{base},tests/support");
    git(&root, &["update-index", "--add", "--cacheinfo", &link]);
    let error = refusal(&root, &base, "tests/**");
    assert!(error.contains("tests/support/ "), "{error}");
}

/// Fill `node_modules/` with files whose names add up to more than one git
/// listing may hold.
fn fill_node_modules(root: &Path) {
    const LISTED: usize = 17 * 1024 * 1024;
    let mut dir = root.join("node_modules");
    // Long names, so that few files are enough; a path stays below `PATH_MAX`.
    while dir.as_os_str().len() < libc::PATH_MAX as usize - 600 {
        dir.push("d".repeat(200));
    }
    std::fs::create_dir_all(&dir).unwrap();
    let length = dir.as_os_str().len() - root.as_os_str().len() + 200;
    for index in 0..LISTED / length {
        std::fs::write(dir.join(format!("{index:0>200}")), "").unwrap();
    }
}

#[test]
fn a_large_directory_the_base_ignores_is_not_listed() {
    let (_tmp, root, base) = worktree(&[(".gitignore", "node_modules/\n")]);
    fill_node_modules(&root);
    for glob in ["**/testdata/**", "*_test.go", "node_modules/**"] {
        check(&root, &base, glob).unwrap();
    }
}

#[test]
fn a_large_directory_ignored_since_the_base_refuses_by_its_name() {
    let (_tmp, root, base) = worktree(&[]);
    fill_node_modules(&root);
    write_files(
        &root,
        &[
            (".gitignore", "node_modules/\nsupport/\n"),
            ("tests/.gitignore", "data/\n"),
            ("tests/data/a.py", ""),
        ],
    );

    let error = refusal(&root, &base, "**/*.py");

    let expected = format!("node_modules/ {HIDDEN_HARNESS_MARK} .gitignore,");
    assert!(error.contains(&expected), "{error}");
    assert!(error.contains(HELPER), "{error}");
    assert!(error.contains("tests/data/a.py"), "{error}");
    // No match can lie beneath it.
    check(&root, &base, "*_test.go").unwrap();
}

#[test]
fn a_file_the_base_tracks_in_a_large_ignored_directory_refuses_alone() {
    let tracked = "node_modules/pinned.json";
    let (_tmp, root, base) = worktree(&[(".gitignore", "node_modules/\n"), (tracked, "")]);
    git(&root, &["rm", "-q", "--cached", tracked]);
    fill_node_modules(&root);
    write_files(&root, &[("node_modules/other.json", "")]);

    let error = refusal(&root, &base, "**/*.json");

    assert!(error.contains(tracked), "{error}");
    assert_eq!(error.matches(HIDDEN_HARNESS_MARK).count(), 1, "{error}");
}

/// git lists a directory that holds ignored files alone as one entry, whether
/// or not a rule ignores the directory.
#[test]
fn the_files_of_a_directory_with_old_and_new_ignored_ones_are_judged_one_by_one() {
    let (_tmp, root, base) = worktree(&[(".gitignore", "*.cache\n")]);
    let (cached, data) = ("fixtures/deep/a.cache", "fixtures/deep/b.json");
    write_files(&root, &[(cached, ""), (data, "")]);
    for rules in ["*.cache\n*.json\n", "*.cache\nfixtures/\n"] {
        write_files(&root, &[(".gitignore", rules)]);
        let error = refusal(&root, &base, "fixtures/**");
        assert!(error.contains(data) && !error.contains(cached), "{error}");
    }
}

/// A rule for the contents of a directory leaves the directory itself open.
#[test]
fn a_file_the_base_keeps_out_of_an_ignored_directory_refuses() {
    let kept = "data/*\n!data/keep.json\n";
    let (_tmp, root, base) = worktree(&[(".gitignore", kept)]);
    write_files(&root, &[("data/keep.json", ""), ("data/drop.json", "")]);
    check(&root, &base, "**/*.json").unwrap();
    write_files(&root, &[(".gitignore", "data/\n")]);
    let error = refusal(&root, &base, "**/*.json");
    assert!(error.contains("data/keep.json"), "{error}");
    assert!(!error.contains("data/drop.json"), "{error}");
}

#[test]
fn a_name_that_starts_with_a_colon_is_judged_as_a_name() {
    let rules = "/:x.py\n/:!z.py\n";
    let (_tmp, root, base) = worktree(&[(".gitignore", rules)]);
    write_files(&root, &[(":x.py", ""), (":!z.py", ""), (":y.json", "")]);
    check(&root, &base, "*").unwrap();

    write_files(&root, &[(".gitignore", &format!("{rules}/:y.json\n"))]);
    let error = refusal(&root, &base, "*");
    let expected = format!(":y.json {HIDDEN_HARNESS_MARK} .gitignore,");
    assert!(error.contains(&expected), "{error}");
    assert!(!error.contains(".py"), "{error}");
}

#[test]
fn a_glob_that_starts_inside_a_hidden_directory_reads_that_place_alone() {
    let (_tmp, root, base) = worktree(&[]);
    let (named, beside) = ("tests/support/data/set/a.json", "tests/support/b.json");
    write_files(&root, &[(named, ""), (beside, "")]);
    write_files(&root, &[("tests/.gitignore", "support/\n")]);
    let glob = "tests/support/data/set/*.json";
    let error = refusal(&root, &base, glob);
    assert!(error.contains(named) && !error.contains(beside), "{error}");

    git(&root, &["init", "-q", "tests/support"]);
    let error = refusal(&root, &base, glob);
    assert!(error.contains("tests/support/ "), "{error}");
}

#[test]
fn a_working_directory_inside_a_hidden_directory_is_read() {
    let (_tmp, root, base) = worktree(&[]);
    write_files(&root, &[("svc/a/x.py", ""), (".gitignore", "svc/\n")]);
    let dir = root.join("svc/a");
    for glob in ["**/*.py", "*.py"] {
        let harness = [glob.to_string()];
        let judged = check_hidden_harness(&pinned(&root), &dir, &base, &harness, "s1");
        let error = format!("{:#}", judged.unwrap_err());
        assert!(error.contains("svc/a/x.py"), "{error}");
    }
}

// Linux only: APFS refuses a file name that is not UTF-8.
#[cfg(target_os = "linux")]
#[test]
fn a_hidden_directory_whose_name_is_no_text_is_read() {
    let (_tmp, root, base) = worktree(&[]);
    let dir = root.join(OsStr::from_bytes(b"data*\xff"));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("a.json"), "").unwrap();
    write_files(&root, &[(".gitignore", "data*/\n")]);
    let error = refusal(&root, &base, "**/*.json");
    assert!(error.contains("a.json"), "{error}");
}
