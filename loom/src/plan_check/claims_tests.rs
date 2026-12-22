//! Tests for unit claim checks inside `loom plan verify` (P6).

use std::fs;
use std::path::Path;

use super::report::{verify_text, VerifyReport};
use crate::test_git::TestRepo;

const PLAN_PATH: &str = "doc/plans/PLAN-claims.md";
const BRIEF_PATH: &str = "doc/plans/briefs/claims/u1.md";

struct Ecosystem {
    name: &'static str,
    manifest: (&'static str, &'static str),
    working_dir: &'static str,
    contract_file: &'static str,
    contract_test: &'static str,
    runner: &'static str,
    check: &'static str,
    suite: &'static str,
    suite_dir: &'static str,
}

const PYTHON: Ecosystem = Ecosystem {
    name: "python",
    manifest: ("pyproject.toml", "[project]\nname = \"store\"\n"),
    working_dir: ".",
    contract_file: "tests/test_store.py",
    contract_test: "test_store",
    runner: "pytest",
    check: "pytest tests/test_store.py",
    suite: "pytest",
    suite_dir: ".",
};

const GO: Ecosystem = Ecosystem {
    name: "go",
    manifest: ("go.mod", "module example.com/store\n\ngo 1.22\n"),
    working_dir: ".",
    contract_file: "internal/store/store_test.go",
    contract_test: "TestStore",
    runner: "go-test",
    check: "go test ./internal/store/...",
    suite: "go test ./...",
    suite_dir: ".",
};

const RUST: Ecosystem = Ecosystem {
    name: "rust",
    manifest: (
        "loom/Cargo.toml",
        "[package]\nname = \"store\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    working_dir: ".",
    contract_file: "loom/tests/store.rs",
    contract_test: "loads_store",
    runner: "cargo-test",
    check: "cargo test --manifest-path loom/Cargo.toml --test store",
    suite: "cargo test --manifest-path loom/Cargo.toml",
    suite_dir: ".",
};

const RUST_SUBDIR: Ecosystem = Ecosystem {
    working_dir: "loom",
    contract_file: "tests/store.rs",
    check: "cargo test --test store",
    suite: "cargo test",
    suite_dir: "loom",
    ..RUST
};

const TYPESCRIPT_WEB: Ecosystem = Ecosystem {
    name: "typescript",
    manifest: ("web/package.json", "{\"name\": \"web\"}\n"),
    working_dir: "web",
    contract_file: "src/lib/store.test.ts",
    contract_test: "loadsStore",
    runner: "bun-test",
    check: "bun test src/lib/store.test.ts",
    suite: "bun test",
    suite_dir: "web",
};

#[derive(Clone, Copy)]
struct UnitFixture<'a> {
    id: &'a str,
    owns: &'a [&'a str],
    creates: &'a [&'a str],
    changes: &'a [&'a str],
}

fn yaml_list(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("\"{item}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

fn format_units_yaml(units: &[UnitFixture<'_>]) -> String {
    let mut out = String::new();
    for unit in units {
        out.push_str(&format!(
            "        - id: {}\n          owns: {}\n          creates: {}\n          \
             changes: {}\n          brief: {BRIEF_PATH}\n          lane: haiku\n          \
             facts: {{settled: true, mechanical: true, risk: none}}\n",
            unit.id,
            yaml_list(unit.owns),
            yaml_list(unit.creates),
            yaml_list(unit.changes),
        ));
    }
    out
}

fn plan_with_units(
    eco: &Ecosystem,
    files: &[&str],
    units: &[UnitFixture<'_>],
    prose: &str,
) -> String {
    let unit_yaml = format_units_yaml(units);
    let mut stage_files: Vec<&str> = files.to_vec();
    if !stage_files.contains(&eco.contract_file) {
        stage_files.push(eco.contract_file);
    }
    format!(
        "# PLAN: Claims\n\n{prose}\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  \
         version: 2\n  stages:\n    - id: knowledge-bootstrap\n      name: \"Bootstrap\"\n      \
         summary: \"Re-verifies knowledge.\"\n      stage_type: knowledge\n      \
         working_dir: \".\"\n      dependencies: []\n      \
         acceptance: [\"loom knowledge check --strict\"]\n    - id: s1\n      \
         name: \"Store\"\n      summary: \"Updates the store.\"\n      stage_type: standard\n      \
         working_dir: \"{}\"\n      dependencies: [\"knowledge-bootstrap\"]\n      \
         implementers: [\"claude\"]\n      files: {}\n      contracts:\n        \
         - id: loads-store\n          file: \"{}\"\n          test: \"{}\"\n          \
         runner: {}\n          scenario: \"loads one entry\"\n          \
         rejects: \"returns empty\"\n      acceptance: [\"{}\"]\n      units:\n{}    \
         - id: integration-verify\n      name: \"Integration\"\n      \
         summary: \"Runs the suite.\"\n      stage_type: integration-verify\n      \
         working_dir: \"{}\"\n      dependencies: [\"s1\"]\n      acceptance: [\"{}\"]\n    \
         - id: knowledge-distill\n      name: \"Distill\"\n      \
         summary: \"Curates knowledge.\"\n      stage_type: knowledge-distill\n      \
         working_dir: \".\"\n      dependencies: [\"integration-verify\"]\n      \
         acceptance: [\"loom knowledge check --strict\"]\n```\n\n<!-- END loom METADATA -->\n",
        eco.working_dir,
        yaml_list(&stage_files),
        eco.contract_file,
        eco.contract_test,
        eco.runner,
        eco.check,
        unit_yaml,
        eco.suite_dir,
        eco.suite,
    )
}

fn plan_without_units(eco: &Ecosystem) -> String {
    format!(
        "# PLAN: Legacy\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  \
         stages:\n    - id: knowledge-bootstrap\n      name: \"Bootstrap\"\n      \
         stage_type: knowledge\n      working_dir: \".\"\n      dependencies: []\n      \
         acceptance: [\"loom knowledge check --strict\"]\n    - id: s1\n      \
         name: \"Store\"\n      stage_type: standard\n      working_dir: \"{}\"\n      \
         dependencies: [\"knowledge-bootstrap\"]\n      acceptance: [\"{}\"]\n    \
         - id: knowledge-distill\n      name: \"Distill\"\n      \
         stage_type: knowledge-distill\n      working_dir: \".\"\n      \
         dependencies: [\"s1\"]\n      acceptance: [\"loom knowledge check --strict\"]\n```\n\n\
         <!-- END loom METADATA -->\n",
        eco.working_dir, eco.check,
    )
}

fn write_file(root: &Path, path: &str, content: &str) {
    let full = root.join(path);
    fs::create_dir_all(full.parent().expect("parent")).expect("create parent");
    fs::write(&full, content).unwrap_or_else(|e| panic!("write {path}: {e}"));
}

fn commit_repo(eco: &Ecosystem, files: &[(&str, &str)], plan: &str, brief: &str) -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    write_file(repo.path(), eco.manifest.0, eco.manifest.1);
    for (path, content) in files {
        write_file(repo.path(), path, content);
    }
    write_file(repo.path(), PLAN_PATH, plan);
    write_file(repo.path(), BRIEF_PATH, brief);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "fixture"]);
    repo
}

fn verify_repo(repo: &TestRepo, plan: &str) -> VerifyReport {
    verify_text(Some(repo.path()), &repo.path().join(PLAN_PATH), plan)
}

#[test]
fn claims_skip_with_a_note_without_a_root() {
    let unit = UnitFixture {
        id: "u1",
        owns: &["src/store/load.py"],
        creates: &[],
        changes: &["load_store"],
    };
    let plan = plan_with_units(&PYTHON, &["src/store/load.py"], &[unit], "");
    let report = verify_text(None, Path::new(PLAN_PATH), &plan);
    assert!(report.valid, "{:?}", report.errors);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(
        report
            .notes
            .iter()
            .any(|note| note == "claim checks skipped: no repository root"),
        "{:?}",
        report.notes
    );
}

#[test]
fn a_plan_without_units_draws_no_claim_note() {
    for (eco, src) in [
        (&PYTHON, ("src/store/load.py", "def load_store(): pass\n")),
        (&GO, ("internal/store/load.go", "package store\n")),
    ] {
        let plan = plan_without_units(eco);
        let repo = TestRepo::builder().no_seed().create();
        write_file(repo.path(), eco.manifest.0, eco.manifest.1);
        write_file(repo.path(), src.0, src.1);
        write_file(repo.path(), PLAN_PATH, &plan);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "fixture"]);

        let report = verify_repo(&repo, &plan);
        assert!(
            report.errors.is_empty(),
            "{}: {:?}",
            eco.name,
            report.errors
        );
        assert!(
            !report
                .notes
                .iter()
                .any(|note| note.starts_with("claim checks skipped")),
            "{}: {:?}",
            eco.name,
            report.notes
        );
        assert!(report.warnings.consumers.is_empty());
    }
}

#[test]
fn a_repository_without_a_commit_is_a_note() {
    for (eco, owned) in [
        (&PYTHON, "src/store/load.py"),
        (&GO, "internal/store/load.go"),
    ] {
        let unit = UnitFixture {
            id: "u1",
            owns: &[owned],
            creates: &[],
            changes: &["load_store"],
        };
        let plan = plan_with_units(eco, &[owned], &[unit], "");
        let repo = TestRepo::builder().no_seed().create();
        write_file(repo.path(), PLAN_PATH, &plan);
        write_file(repo.path(), BRIEF_PATH, "# Brief\n");

        let report = verify_repo(&repo, &plan);
        assert!(report.valid, "{}: {:?}", eco.name, report.errors);
        assert!(
            report.errors.is_empty(),
            "{}: {:?}",
            eco.name,
            report.errors
        );
        let skipped: Vec<&String> = report
            .notes
            .iter()
            .filter(|note| note.starts_with("claim checks skipped:"))
            .collect();
        assert_eq!(skipped.len(), 1, "{}: {:?}", eco.name, report.notes);
    }
}

#[test]
fn a_failed_claim_is_an_error_under_its_stage() {
    let cases = [
        (
            &PYTHON,
            ("src/store/load.py", "def load_store():\n    return 1\n"),
            "load_stor",
        ),
        (
            &GO,
            (
                "internal/store/load.go",
                "package store\nfunc LoadStoreV8() {}\n",
            ),
            "LoadStoreV9",
        ),
    ];
    for (eco, src, missing_sym) in cases {
        let unit = UnitFixture {
            id: "u1",
            owns: &[src.0],
            creates: &[],
            changes: &[missing_sym],
        };
        let plan = plan_with_units(eco, &[src.0], &[unit], "");
        let repo = commit_repo(eco, &[src], &plan, "# Brief\n");
        let report = verify_repo(&repo, &plan);

        assert!(!report.valid, "{}: expected invalid report", eco.name);
        let expected = format!(
            "unit 'u1': changes claim '{missing_sym}' does not resolve: \
             no tracked file holds {missing_sym} as a whole word"
        );
        assert!(
            report
                .errors
                .iter()
                .any(|err| err.stage_id.as_deref() == Some("s1") && err.message.contains(&expected)),
            "{}: expected {expected:?} in {:?}",
            eco.name,
            report.errors
        );
    }
}

fn assert_one_consumer(eco: &Ecosystem, files: [(&str, &str); 2], sym: &str) {
    let unit = UnitFixture {
        id: "u1",
        owns: &[files[0].0],
        creates: &[],
        changes: &[sym],
    };
    let plan = plan_with_units(eco, &[files[0].0], &[unit], "");
    let repo = commit_repo(eco, &files, &plan, "# Brief\n");
    let report = verify_repo(&repo, &plan);
    assert!(
        report.valid && report.errors.is_empty(),
        "{:?}",
        report.errors
    );
    let prefix = format!("Stage 's1' unit 'u1': {} holds {sym}", files[1].0);
    assert_eq!(report.warnings.consumers.len(), 1, "{:?}", report.warnings);
    assert!(
        report.warnings.consumers[0].starts_with(&prefix),
        "{:?}",
        report.warnings
    );
    assert_eq!(report.warnings.total(), 1, "{:?}", report.warnings);
}

#[test]
fn an_unowned_consumer_is_a_warning_in_its_own_bucket() {
    assert_one_consumer(
        &PYTHON,
        [
            ("src/store/load.py", "def load_store():\n    return 1\n"),
            ("src/app/main.py", "from store.load import load_store\n"),
        ],
        "load_store",
    );
    assert_one_consumer(
        &GO,
        [
            (
                "internal/store/load.go",
                "package store\nfunc LoadStoreV8() {}\n",
            ),
            (
                "cmd/app/main.go",
                "package main\nfunc main() { LoadStoreV8() }\n",
            ),
        ],
        "LoadStoreV8",
    );
}

#[test]
fn owns_are_read_from_the_working_dir() {
    let cases = [
        (
            &TYPESCRIPT_WEB,
            &["src/**"][..],
            &["src/lib/store.ts", "src/lib/new.ts"][..],
            "loadStore",
            ("web/src/lib/store.ts", "export function loadStore() {}\n"),
            "Create `web/src/lib/new.ts` beside `web/src/lib/store.ts`.\n",
        ),
        (
            &RUST_SUBDIR,
            &["src/**"][..],
            &["src/lib.rs", "src/new_mod.rs"][..],
            "load_store",
            ("loom/src/lib.rs", "pub fn load_store() {}\n"),
            "Create `loom/src/new_mod.rs` beside `loom/src/lib.rs`.\n",
        ),
    ];
    for (eco, files, owns, sym, src, brief) in cases {
        let unit = UnitFixture {
            id: "u1",
            owns,
            creates: &[],
            changes: &[sym],
        };
        let plan = plan_with_units(eco, files, &[unit], "");
        let repo = commit_repo(eco, &[src], &plan, brief);
        let report = verify_repo(&repo, &plan);

        assert!(report.valid, "{}: {:?}", eco.name, report.errors);
        assert!(
            report.errors.is_empty(),
            "{}: {:?}",
            eco.name,
            report.errors
        );
        assert!(
            report.warnings.consumers.is_empty(),
            "{}: {:?}",
            eco.name,
            report.warnings.consumers
        );
    }
}

#[test]
fn a_committed_plan_does_not_answer_its_own_claims() {
    let cases = [
        (
            &PYTHON,
            ("src/store/load.py", "def load_store():\n    return 1\n"),
        ),
        (&RUST, ("loom/src/lib.rs", "pub fn load_store() {}\n")),
    ];
    let prose = "Uses migrate_store, load_store, and load_stor.";
    let brief = "# Brief\n\nMentions migrate_store, load_store, and load_stor.\n";
    for (eco, src) in cases {
        let ok_unit = UnitFixture {
            id: "u1",
            owns: &[src.0],
            creates: &["migrate_store"],
            changes: &["load_store"],
        };
        let ok_plan = plan_with_units(eco, &[src.0], &[ok_unit], prose);
        let ok_repo = commit_repo(eco, &[src], &ok_plan, brief);
        let ok_report = verify_repo(&ok_repo, &ok_plan);
        assert!(ok_report.valid, "{}: {:?}", eco.name, ok_report.errors);
        assert!(ok_report.warnings.consumers.is_empty());

        let bad_unit = UnitFixture {
            changes: &["load_stor"],
            ..ok_unit
        };
        let bad_plan = plan_with_units(eco, &[src.0], &[bad_unit], prose);
        let bad_repo = commit_repo(eco, &[src], &bad_plan, brief);
        let bad_report = verify_repo(&bad_repo, &bad_plan);
        assert!(!bad_report.valid, "{}: expected error", eco.name);
        assert_eq!(
            bad_report.errors.len(),
            1,
            "{}: {:?}",
            eco.name,
            bad_report.errors
        );
    }
}

fn assert_bundle_data_ignored(
    eco: &Ecosystem,
    src: (&str, &str),
    (creates, missing, present): (&str, &str, &str),
) {
    let unit = UnitFixture {
        id: "u1",
        owns: &[src.0],
        creates: &[creates],
        changes: &[missing, present],
    };
    let plan = plan_with_units(eco, &[src.0], &[unit], "");
    let json = format!("{{\"symbols\": [\"{creates}\", \"{missing}\", \"{present}\"]}}\n");
    let fixture = (
        "doc/plans/briefs/claims/fixtures/orders.json",
        json.as_str(),
    );
    let repo = commit_repo(eco, &[src, fixture], &plan, "# Brief\n");
    let report = verify_repo(&repo, &plan);
    assert!(
        !report.valid && report.errors.len() == 1,
        "{:?}",
        report.errors
    );
    assert!(
        report.errors[0].message.contains(missing),
        "{:?}",
        report.errors
    );
    assert!(
        report.warnings.consumers.is_empty(),
        "{:?}",
        report.warnings
    );
}

#[test]
fn a_data_file_of_the_bundle_answers_no_claim() {
    assert_bundle_data_ignored(
        &PYTHON,
        ("src/store/load.py", "def load_store():\n    return 1\n"),
        ("migrate_store", "load_stor", "load_store"),
    );
    assert_bundle_data_ignored(
        &GO,
        (
            "internal/store/load.go",
            "package store\nfunc LoadStoreV8() {}\n",
        ),
        ("MigrateStore", "LoadStoreV9", "LoadStoreV8"),
    );
}

#[test]
fn claim_text_is_stripped_of_control_characters() {
    let cases = [
        (&PYTHON, ("src/store/load.py", "def load_store(): pass\n")),
        (
            &GO,
            (
                "internal/store/load.go",
                "package store\nfunc LoadStoreV8() {}\n",
            ),
        ),
    ];
    for (eco, src) in cases {
        let unit = UnitFixture {
            id: "u1",
            owns: &[src.0],
            creates: &[],
            changes: &[r"bad\x07name"],
        };
        let plan = plan_with_units(eco, &[src.0], &[unit], "");
        let repo = commit_repo(eco, &[src], &plan, "# Brief\n");
        let report = verify_repo(&repo, &plan);

        assert!(!report.valid, "{}: expected error", eco.name);
        assert!(!report.errors.is_empty(), "{}: expected error", eco.name);
        for err in &report.errors {
            assert!(
                !err.message.chars().any(char::is_control),
                "{}: control char in {:?}",
                eco.name,
                err.message
            );
        }
    }
}

/// A plan whose regenerated globs, waive path and unit brief are all spelled with `./`.
fn dot_prefixed_plan(owned: &str, sym: &str) -> String {
    let unit = UnitFixture {
        id: "u1",
        owns: &[owned],
        creates: &[],
        changes: &[sym],
    };
    let prose = "Writes `web/dist/app.js`.";
    plan_with_units(&PYTHON, &[owned], &[unit], prose)
        .replace(
            "  version: 2\n",
            "  version: 2\n  regenerated:\n    - paths: [\"./web/dist/**\"]\n      \
             command: \"make web\"\n      working_dir: \".\"\n",
        )
        .replace(
            "      units:\n",
            "      waive: [{path: \"./docs/design.md\", reason: \"prose\"}]\n      units:\n",
        )
        .replace(
            &format!("brief: {BRIEF_PATH}"),
            &format!("brief: ./{BRIEF_PATH}"),
        )
}

#[test]
fn a_leading_dot_slash_changes_no_claim() {
    let files = [
        ("src/store/load.py", "def load_store():\n    return 1\n"),
        ("web/dist/index.html", "<p>load_store</p>\n"),
        ("docs/design.md", "load_store\n"),
    ];
    let plan = dot_prefixed_plan(files[0].0, "load_store");
    let repo = commit_repo(&PYTHON, &files, &plan, "# Brief\n");
    let report = verify_repo(&repo, &plan);
    assert!(
        report.valid && report.errors.is_empty(),
        "{:?}",
        report.errors
    );
    assert!(
        report.warnings.consumers.is_empty(),
        "{:?}",
        report.warnings
    );
}

#[test]
fn an_unresolved_path_claim_names_the_brief_and_the_remedy() {
    let unit = UnitFixture {
        id: "u1",
        owns: &["src/store/load.py"],
        creates: &[],
        changes: &[],
    };
    let plan = plan_with_units(&PYTHON, &["src/store/load.py"], &[unit], "");
    let source = ("src/store/load.py", "def load_store(): pass\n");
    let repo = commit_repo(
        &PYTHON,
        &[source],
        &plan,
        "# Brief\n\nRead `src/store/missing\u{202E}.py`.\n",
    );
    let report = verify_repo(&repo, &plan);
    let message = &report
        .errors
        .iter()
        .find(|error| error.message.contains("path claim"))
        .expect("the path claim error")
        .message;
    assert!(message.contains("src/store/missing.py"), "{message}");
    assert!(message.contains(BRIEF_PATH), "{message}");
    assert!(message.contains("`<root>/path`"), "{message}");
}

#[test]
fn a_symbol_error_names_the_remedy() {
    for (eco, source, absent, taken) in [
        (
            &PYTHON,
            ("src/store/load.py", "def load_store(): pass\n"),
            "load_stor",
            "load_store",
        ),
        (
            &GO,
            (
                "internal/store/load.go",
                "package store\nfunc LoadStore() {}\n",
            ),
            "LoadStor",
            "LoadStore",
        ),
    ] {
        let unit = UnitFixture {
            id: "u1",
            owns: &["src/new.py"],
            creates: &[taken],
            changes: &[absent],
        };
        let plan = plan_with_units(eco, &["src/new.py"], &[unit], "");
        let repo = commit_repo(eco, &[source], &plan, "# Brief\n");
        let report = verify_repo(&repo, &plan);
        let has = |remedy: &str| report.errors.iter().any(|e| e.message.contains(remedy));
        assert!(
            has("list a symbol this unit adds under `creates`"),
            "{:?}",
            report.errors
        );
        assert!(
            has("qualify it with its type, module or package"),
            "{:?}",
            report.errors
        );
    }
}
