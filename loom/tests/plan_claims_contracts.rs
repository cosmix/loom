//! Contracts of stage `plan-claims`: `loom plan verify`, run as a binary, checks the paths a
//! brief names, the symbols a unit creates or changes, and the files that hold a changed symbol,
//! against the commit at HEAD.
//!
//! Every fixture commits its plan, its briefs and a JSON file of the brief bundle, and each of
//! the three names the units' symbols, so a check that counts a hit in the plan's own inputs
//! fails here too.

mod test_support;

use std::path::Path;
use std::process::Output;

use serde_json::Value;
use tempfile::TempDir;

use test_support::git_repo::{isolate, TestRepo};
use test_support::loom_command;

const PLAN_PATH: &str = "doc/plans/PLAN-claims.md";
const BUNDLE: &str = "doc/plans/briefs/claims";
const TOO_COMMON: &str = "is too common to check; qualify it with its type, module or package";

/// What differs between ecosystems besides the source files.
struct Language {
    name: &'static str,
    manifest: (&'static str, &'static str),
    contract_file: &'static str,
    contract_test: &'static str,
    runner: &'static str,
    stage_check: &'static str,
    suite: &'static str,
}

const PYTHON: Language = Language {
    name: "python",
    manifest: ("pyproject.toml", "[project]\nname = \"orders\"\n"),
    contract_file: "tests/test_contract.py",
    contract_test: "test_contract",
    runner: "pytest",
    stage_check: "pytest tests/test_contract.py",
    suite: "pytest",
};

const GO: Language = Language {
    name: "go",
    manifest: ("go.mod", "module example.com/orders\n\ngo 1.22\n"),
    contract_file: "internal/contract/contract_test.go",
    contract_test: "TestContract",
    runner: "go-test",
    stage_check: "go test ./internal/contract/...",
    suite: "go test ./...",
};

const RUST: Language = Language {
    name: "rust",
    manifest: (
        "loom/Cargo.toml",
        "[package]\nname = \"orders\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    contract_file: "loom/tests/contract.rs",
    contract_test: "contract",
    runner: "cargo-test",
    stage_check: "cargo test --manifest-path loom/Cargo.toml --test contract",
    suite: "cargo test --manifest-path loom/Cargo.toml",
};

const PLAN: &str = r#"# PLAN: Claims

Implements: none

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge bootstrap"
      summary: "Re-verifies the knowledge the later stages are briefed from."
      stage_type: knowledge
      working_dir: "."
      dependencies: []
      description: "Re-verify the knowledge topics."
      acceptance:
        - "loom knowledge check --strict"
    - id: orders
      name: "Orders"
      summary: "Changes the order code."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      description: "Change the order code."
      implementers: ["claude"]
      files: @FILES@
      contracts:
        - id: keeps-every-order
          file: "@CONTRACT@"
          test: "@TEST@"
          runner: @RUNNER@
          scenario: "two orders are written and read back"
          rejects: "a reader that drops the second order"
      acceptance:
        - "@CHECK@"
@UNITS@@WAIVE@    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the suite on the merged tree."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["orders"]
      description: "Verify the merged tree."
      acceptance:
        - "@SUITE@"
    - id: knowledge-distill
      name: "Knowledge distillation"
      summary: "Curates what the stages recorded."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: "Curate the stage memories into knowledge."
      acceptance:
        - "loom knowledge check --strict"
```

<!-- END loom METADATA -->
"#;

/// One unit of the plan's standard stage.
#[derive(Clone, Copy, Default)]
struct Unit<'a> {
    id: &'a str,
    owns: &'a [&'a str],
    creates: &'a [&'a str],
    changes: &'a [&'a str],
    /// Text of the unit's brief besides the line that names its symbols.
    brief: &'a str,
}

impl Unit<'_> {
    fn brief_path(&self) -> String {
        format!("{BUNDLE}/{}.md", self.id)
    }

    fn yaml(&self) -> String {
        format!(
            "        - id: {}\n          owns: {:?}\n          creates: {:?}\n          \
             changes: {:?}\n          brief: {}\n          lane: haiku\n          \
             facts: {{settled: true, mechanical: true, risk: none}}\n",
            self.id,
            self.owns,
            self.creates,
            self.changes,
            self.brief_path()
        )
    }

    fn symbols(&self) -> String {
        [self.creates, self.changes].concat().join(" and ")
    }
}

fn plan_text(language: &Language, units: &[Unit], waive: &[&str]) -> String {
    let mut files: Vec<&str> = units.iter().flat_map(|unit| unit.owns).copied().collect();
    files.push(language.contract_file);
    let units: String = units.iter().map(Unit::yaml).collect();
    let mut waived = String::new();
    if !waive.is_empty() {
        waived.push_str("      waive:\n");
    }
    for path in waive {
        waived.push_str(&format!(
            "        - path: {path}\n          reason: \"keeps the old meaning\"\n"
        ));
    }
    PLAN.replace("@FILES@", &format!("{files:?}"))
        .replace("@CONTRACT@", language.contract_file)
        .replace("@TEST@", language.contract_test)
        .replace("@RUNNER@", language.runner)
        .replace("@CHECK@", language.stage_check)
        .replace("@SUITE@", language.suite)
        .replace("@UNITS@", &format!("      units:\n{units}"))
        .replace("@WAIVE@", &waived)
}

/// A repository whose HEAD holds the sources, the plan and the brief bundle.
struct Project {
    language: &'static Language,
    repo: TestRepo,
    home: TempDir,
}

impl Project {
    fn new(
        language: &'static Language,
        sources: &[(&str, &str)],
        units: &[Unit],
        waive: &[&str],
    ) -> Project {
        let home = TempDir::new().expect("loom home");
        std::fs::write(home.path().join("config.toml"), "[update]\ncheck = false\n")
            .expect("user config");
        let repo = TestRepo::builder().no_seed().create();
        let project = Project {
            language,
            repo,
            home,
        };
        let (manifest, content) = language.manifest;
        project.write(manifest, content);
        for (path, content) in sources {
            project.write(path, content);
        }
        project.write(PLAN_PATH, &plan_text(language, units, waive));
        for unit in units {
            let text = format!("# Brief\n\nThe unit works on {}.\n", unit.symbols());
            project.write(&unit.brief_path(), &format!("{text}\n{}\n", unit.brief));
        }
        let symbols: Vec<String> = units.iter().map(Unit::symbols).collect();
        let bundled = serde_json::json!({ "symbols": symbols }).to_string();
        project.write(&format!("{BUNDLE}/fixture.json"), &bundled);
        project.commit_all();
        project
    }

    fn root(&self) -> &Path {
        self.repo.path()
    }

    /// Write a file of the checkout; HEAD and the index stay as they are.
    fn write(&self, path: &str, content: &str) {
        let file = self.root().join(path);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("create parent");
        std::fs::write(&file, content).unwrap_or_else(|e| panic!("write {path}: {e}"));
    }

    fn commit_all(&self) {
        self.repo.git(&["add", "-A"]);
        self.repo.git(&["commit", "-q", "-m", "fixture"]);
    }

    fn run(&self, flags: &[&str]) -> Output {
        let mut command = loom_command();
        isolate(&mut command);
        command
            .env("LOOM_HOME", self.home.path())
            .env("NO_COLOR", "1")
            .current_dir(self.root())
            .args(["plan", "verify", PLAN_PATH])
            .args(flags)
            .output()
            .expect("run loom plan verify")
    }

    fn verify(&self) -> Report {
        self.report(&["--json"])
    }

    fn verify_strict(&self) -> Report {
        self.report(&["--json", "--strict"])
    }

    fn report(&self, flags: &[&str]) -> Report {
        let output = self.run(flags);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let json = serde_json::from_str(&stdout).unwrap_or_else(|e| {
            let stderr = String::from_utf8_lossy(&output.stderr);
            panic!("{}: {e}\n{stdout}\n{stderr}", self.language.name)
        });
        Report {
            language: self.language.name,
            exit: output.status.code(),
            json,
        }
    }
}

/// One `--json` report with the exit code it came with.
struct Report {
    language: &'static str,
    exit: Option<i32>,
    json: Value,
}

impl Report {
    fn strings(&self, pointer: &str) -> Vec<String> {
        let items = self.json.pointer(pointer).and_then(Value::as_array);
        items
            .unwrap_or_else(|| panic!("{}: no {pointer} in {:#}", self.language, self.json))
            .iter()
            .map(|item| item.as_str().expect("string item").to_string())
            .collect()
    }

    fn errors(&self) -> Vec<String> {
        let errors = self.json["errors"].as_array().expect("errors");
        errors
            .iter()
            .map(|error| error["message"].as_str().expect("message").to_string())
            .collect()
    }

    fn consumers(&self) -> Vec<String> {
        self.strings("/warnings/consumers")
    }

    fn assert_exit(&self, code: i32, what: &str) {
        let language = self.language;
        assert_eq!(self.exit, Some(code), "{language}: {what}\n{:#}", self.json);
    }

    /// Exit 0 with no error and no consumer warning.
    fn assert_clean(&self, what: &str) {
        self.assert_exit(0, what);
        self.assert_consumers(&[], what);
    }

    /// Exit 1 with exactly one error, which holds every fragment.
    fn assert_only_error(&self, fragments: &[&str], what: &str) {
        self.assert_exit(1, what);
        let errors = self.errors();
        assert_eq!(errors.len(), 1, "{}: {what}: {errors:#?}", self.language);
        for fragment in fragments {
            assert!(
                errors[0].contains(fragment),
                "{}: {what}: {fragment:?} is not in {errors:#?}",
                self.language
            );
        }
    }

    /// One consumer warning per path, in any order, and none besides.
    fn assert_consumers(&self, paths: &[&str], what: &str) {
        let found = self.consumers();
        let language = self.language;
        assert_eq!(
            found.len(),
            paths.len(),
            "{language}: {what}: expected {paths:?}, found {found:#?}"
        );
        for path in paths {
            let hits = found.iter().filter(|line| line.contains(path)).count();
            assert_eq!(hits, 1, "{language}: {what}: {path} in {found:#?}");
        }
    }
}

type Source = (&'static str, &'static str);

const PYTHON_LOADER: Source = (
    "src/store/load.py",
    "def load_store(path):\n    return path\n",
);
const PYTHON_CALLER: Source = ("src/app/main.py", "from store.load import load_store\n");
const GO_LOADER: Source = (
    "internal/store/load.go",
    "package store\n\nfunc LoadStoreV8() {}\n",
);
const GO_CALLER: Source = (
    "cmd/app/main.go",
    "package main\n\nfunc main() { store.LoadStoreV8() }\n",
);

#[test]
fn brief_naming_a_missing_path_fails() {
    let cases = [
        (&PYTHON, PYTHON_LOADER, "src/store/missing.py"),
        (&GO, GO_LOADER, "internal/store/missing.go"),
    ];
    for (language, source, missing) in cases {
        let existing = source.0;
        let brief = format!("Read `{existing}`, then edit `{missing}`.");
        let unit = Unit {
            id: "w1-orders",
            owns: &[existing],
            brief: &brief,
            ..Unit::default()
        };
        Project::new(language, &[source], &[unit], &[])
            .verify()
            .assert_only_error(
                &[missing, "does not exist at the base and no unit owns it"],
                "a brief names a missing path no unit owns",
            );

        let owner = Unit {
            owns: &[existing, missing],
            ..unit
        };
        Project::new(language, &[source], &[owner], &[])
            .verify()
            .assert_clean("the missing path is owned by the unit");
    }
}

#[test]
fn changes_symbol_without_a_hit_fails() {
    let cases = [
        (&GO, GO_LOADER, "LoadStoreV9", "LoadStoreV8"),
        (&PYTHON, PYTHON_LOADER, "load_stor", "load_store"),
    ];
    for (language, source, absent, present) in cases {
        let project = |symbol: &str| {
            let unit = Unit {
                id: "w1-orders",
                owns: &[source.0],
                changes: &[symbol],
                ..Unit::default()
            };
            Project::new(language, &[source], &[unit], &[])
        };
        let reason = format!("no tracked file holds {absent} as a whole word");
        project(absent)
            .verify()
            .assert_only_error(&[&reason], "a changed symbol no source file holds");
        project(present)
            .verify()
            .assert_clean("the changed symbol exists in the unit's own file");
    }
}

#[test]
fn creates_symbol_existing_outside_owns_fails() {
    let cases = [
        (&PYTHON, PYTHON_LOADER, "load_store", "src/store/save.py"),
        (
            &RUST,
            ("loom/src/store.rs", "pub fn load_all_rows() {}\n"),
            "load_all_rows",
            "loom/src/rows.rs",
        ),
    ];
    for (language, source, symbol, other) in cases {
        let defining = source.0;
        let project = |owned: &str| {
            let unit = Unit {
                id: "w1-orders",
                owns: &[owned],
                creates: &[symbol],
                ..Unit::default()
            };
            Project::new(language, &[source], &[unit], &[])
        };
        let exists = format!("{symbol} already exists in {defining}");
        project(other).verify().assert_only_error(
            &[&exists, "outside the unit's owns"],
            "a created symbol is defined in a file the unit does not own",
        );
        project(defining)
            .verify()
            .assert_clean("the unit owns the file that defines the symbol");
    }
}

#[test]
fn unowned_consumer_warns_and_strict_fails() {
    let python = [PYTHON_LOADER, PYTHON_CALLER];
    let go = [GO_LOADER, GO_CALLER];
    for (language, sources, symbol) in [(&PYTHON, python, "load_store"), (&GO, go, "LoadStoreV8")] {
        let consumer = sources[1].0;
        let changer = Unit {
            id: "w1-orders",
            owns: &[sources[0].0],
            changes: &[symbol],
            ..Unit::default()
        };
        let unowned = Project::new(language, &sources, &[changer], &[]);
        let report = unowned.verify();
        report.assert_exit(0, "an unowned consumer is no error");
        report.assert_consumers(&[consumer], "the file that calls the changed symbol");
        let strict = unowned.verify_strict();
        strict.assert_exit(1, "--strict fails on an unowned consumer");
        assert!(strict.errors().is_empty(), "{:#?}", strict.errors());
        let printed = String::from_utf8(unowned.run(&[]).stdout).expect("UTF-8 output");
        let section = printed.split("Consumers\n").nth(1);
        assert!(
            section.is_some_and(|lines| lines.contains(consumer)),
            "{}: the Consumers section names {consumer}:\n{printed}",
            language.name
        );

        let owner = Unit {
            id: "w2-callers",
            owns: &[consumer],
            ..Unit::default()
        };
        let owned = Project::new(language, &sources, &[changer, owner], &[]);
        let waived = Project::new(language, &sources, &[changer], &[consumer]);
        for (project, what) in [(owned, "owned by a second unit"), (waived, "waived")] {
            project.verify().assert_clean(what);
            project.verify_strict().assert_clean(what);
        }
    }
}

const RUST_QUALIFIED: [Source; 3] = [
    (
        "loom/src/store.rs",
        "impl Store {\n    pub fn load_all(&self) {}\n}\n",
    ),
    (
        "loom/src/app.rs",
        "fn start() { Store::load_all(&store()) }\n",
    ),
    ("loom/src/report.rs", "fn load_all() {}\n"),
];

const PYTHON_QUALIFIED: [Source; 3] = [
    (
        "src/store.py",
        "# The store module.\ndef load_store(path):\n    return path\n",
    ),
    (
        "src/main.py",
        "import store\n\nstore.load_store('orders')\n",
    ),
    ("src/summary.py", "def load_store():\n    return None\n"),
];

#[test]
fn qualified_symbol_matches_files_holding_both() {
    let cases = [
        (&RUST, RUST_QUALIFIED, "Store::load_all", "Report::load_all"),
        (
            &PYTHON,
            PYTHON_QUALIFIED,
            "store.load_store",
            "report.load_store",
        ),
    ];
    for (language, sources, held, not_held) in cases {
        let (defining, caller) = (sources[0].0, sources[1].0);
        let project = |owns: &[&str], symbol: &str| {
            let unit = Unit {
                id: "w1-orders",
                owns,
                changes: &[symbol],
                ..Unit::default()
            };
            Project::new(language, &sources, &[unit], &[])
        };
        project(&[defining, caller], held)
            .verify()
            .assert_clean("the file holding the last segment alone is no consumer");
        let report = project(&[defining], held).verify();
        report.assert_exit(0, "an unowned consumer is no error");
        report.assert_consumers(&[caller], "only the caller holds both segments");

        let reason = format!("no tracked file holds {not_held} as a whole word");
        project(&[defining, caller], not_held)
            .verify()
            .assert_only_error(&[&reason], "no file holds both segments");
    }
}

#[test]
fn too_common_name_notes_without_warning() {
    let python = [
        ("src/store/load.py", "def load(path):\n    return path\n"),
        ("src/app/main.py", "def run():\n    return load('orders')\n"),
    ];
    let go = [
        (
            "internal/store/load.go",
            "package store\n\nfunc load() {}\n",
        ),
        ("cmd/app/main.go", "package main\n\nfunc run() { load() }\n"),
    ];
    let cases = [
        (&PYTHON, python, "src/store/save.py"),
        (&GO, go, "internal/store/save.go"),
    ];
    for (language, sources, new_file) in cases {
        let changer = Unit {
            id: "w1-orders",
            owns: &[sources[0].0],
            changes: &["load"],
            ..Unit::default()
        };
        let creator = Unit {
            id: "w2-writer",
            owns: &[new_file],
            creates: &["run"],
            ..Unit::default()
        };
        let project = Project::new(language, &sources, &[changer, creator], &[]);
        for report in [project.verify(), project.verify_strict()] {
            report.assert_clean("a too common name makes no claim");
            let notes = report.strings("/notes");
            for (unit, symbol) in [("w1-orders", "'load'"), ("w2-writer", "'run'")] {
                let asked = notes.iter().filter(|note| {
                    note.contains(unit) && note.contains(&format!("{symbol} {TOO_COMMON}"))
                });
                assert_eq!(asked.count(), 1, "{}: {symbol}: {notes:#?}", language.name);
            }
            let total = notes.iter().filter(|note| note.contains(TOO_COMMON));
            assert_eq!(total.count(), 2, "{}: {notes:#?}", language.name);
        }
    }
}

/// The loader and its caller are committed; `extra` is staged, so a search of the index fails
/// these checks like a search of the checkout.
fn with_staged_file(
    language: &'static Language,
    [loader, caller, extra]: [Source; 3],
    changed: &str,
) -> Project {
    let unit = Unit {
        id: "w1-orders",
        owns: &[loader.0],
        changes: &[changed],
        ..Unit::default()
    };
    let project = Project::new(language, &[loader, caller], &[unit], &[]);
    project.write(extra.0, extra.1);
    project.repo.git(&["add", "--", extra.0]);
    project
}

#[test]
fn checks_read_head_not_the_working_tree() {
    let python_extra = ("src/app/extra.py", "load_store('a')\nmigrate_rows('a')\n");
    let go_extra = (
        "cmd/app/extra.go",
        "package main\n\nvar _ = LoadStoreV8\nvar _ = MigrateRows\n",
    );
    let python = [PYTHON_LOADER, PYTHON_CALLER, python_extra];
    let go = [GO_LOADER, GO_CALLER, go_extra];
    let cases = [
        (&PYTHON, python, "load_store", "migrate_rows"),
        (&GO, go, "LoadStoreV8", "MigrateRows"),
    ];
    for (language, sources, held, staged) in cases {
        let (caller, extra) = (sources[1].0, sources[2].0);
        let claims = with_staged_file(language, sources, staged);
        let reason = format!("no tracked file holds {staged} as a whole word");
        claims
            .verify()
            .assert_only_error(&[&reason], "only an uncommitted file holds the symbol");
        claims.commit_all();
        let report = claims.verify();
        report.assert_exit(0, "the file is committed now");
        report.assert_consumers(&[extra], "the committed file holds the symbol");

        let consumers = with_staged_file(language, sources, held);
        std::fs::remove_file(consumers.root().join(caller)).expect("delete the caller");
        let report = consumers.verify();
        report.assert_exit(0, "an unowned consumer is no error");
        report.assert_consumers(&[caller], "deleted in the checkout, held at HEAD");
        consumers.commit_all();
        let report = consumers.verify();
        report.assert_exit(0, "an unowned consumer is no error");
        report.assert_consumers(&[extra], "HEAD dropped the caller and gained the new file");
    }
}
