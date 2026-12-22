//! Contracts of stage `units-verify`: what `loom plan verify` says about the units of a plan,
//! the lanes and facts they carry, the paths they own, the plan's regenerated paths, and the
//! worker tables no code reads any more.
//!
//! No plan here has a repository root: every check under test reads the plan text alone.

use std::path::Path;

use loom::plan::schema::TierCounts;
use loom::plan_check::report::{verify_text, VerifyError, VerifyReport};

const NO_UNITS: &str = "at least one unit";
const OUTSIDE: &str = "outside the stage's files";
const SAME_STAGE: &str = "of the same stage";
const SIBLING_STAGES: &str = "neither stage depends on the other";
const REGENERATED_OWNED: &str = "regenerated path";
const OVERLAPS: &str = "overlaps";
/// The three parts of the sentence that sends an author to the conversion.
const CONVERSION: [&str; 3] = [
    "/loom-plan-writer",
    "references/converting-worker-tables.md",
    "loom install-assets",
];

/// What differs between ecosystems.
struct Flavour {
    name: &'static str,
    /// The `files:` entry of the implementation stage.
    glob: &'static str,
    /// Two paths under `glob`.
    paths: [&'static str; 2],
    /// Starts with the literal prefix of `glob`, and `glob` does not match it.
    near_miss: &'static str,
    /// A path that shares no directory of its own with `glob`.
    elsewhere: &'static str,
    /// `@ID@` stands for the stage id.
    contract_file: &'static str,
    runner: &'static str,
    check: &'static str,
    suite: &'static str,
}

const PYTHON: Flavour = Flavour {
    name: "python",
    glob: "src/store/*.py",
    paths: ["src/store/load.py", "src/store/merge.py"],
    near_miss: "src/store/schema.sql",
    elsewhere: "src/billing/invoice.py",
    contract_file: "tests/contracts/test_@ID@.py",
    runner: "pytest",
    check: "pytest tests/contracts/test_@ID@.py",
    suite: "pytest",
};

const TYPESCRIPT: Flavour = Flavour {
    name: "typescript",
    glob: "web/src/**/*.ts",
    paths: ["web/src/lib/store.ts", "web/src/lib/merge.ts"],
    near_miss: "web/src/lib/store.css",
    elsewhere: "api/src/invoice.ts",
    contract_file: "web/contracts/@ID@.test.ts",
    runner: "bun-test",
    check: "bun test web/contracts/@ID@.test.ts",
    suite: "bun test",
};

const RUST: Flavour = Flavour {
    name: "rust",
    glob: "loom/src/store/**",
    paths: ["loom/src/store/load.rs", "loom/src/store/merge.rs"],
    near_miss: "loom/src/storefront/load.rs",
    elsewhere: "loom/src/billing/invoice.rs",
    contract_file: "loom/tests/@ID@_contracts.rs",
    runner: "cargo-test",
    check: "cargo test --manifest-path loom/Cargo.toml --test @ID@_contracts",
    suite: "cargo test --manifest-path loom/Cargo.toml",
};

const FLAVOURS: [&Flavour; 3] = [&PYTHON, &TYPESCRIPT, &RUST];

/// One unit of a stage. The default facts are a settled unit without risk.
#[derive(Clone, Copy)]
struct Unit<'a> {
    id: &'a str,
    owns: &'a [&'a str],
    after: &'a [&'a str],
    lane: &'a str,
    settled: bool,
    mechanical: bool,
    risk: &'a str,
    why: &'a str,
}

/// A haiku unit owning `owns`.
fn unit<'a>(id: &'a str, owns: &'a [&'a str]) -> Unit<'a> {
    Unit {
        id,
        owns,
        after: &[],
        lane: "haiku",
        settled: true,
        mechanical: false,
        risk: "none",
        why: "",
    }
}

impl Unit<'_> {
    fn yaml(&self) -> String {
        format!(
            "        - id: {id}\n          owns: {owns:?}\n          \
             brief: doc/plans/briefs/store/{id}.md\n          after: {after:?}\n          \
             lane: \"{lane}\"\n          \
             facts: {{settled: {settled}, mechanical: {mechanical}, risk: {risk}}}\n          \
             why: \"{why}\"\n",
            id = self.id,
            owns = self.owns,
            after = self.after,
            lane = self.lane,
            settled = self.settled,
            mechanical = self.mechanical,
            risk = self.risk,
            why = self.why,
        )
    }
}

/// One standard stage; its contract file joins `files` when the text is written.
#[derive(Clone, Copy)]
struct Stage<'a> {
    id: &'a str,
    deps: &'a [&'a str],
    working_dir: &'a str,
    files: &'a [&'a str],
    description: &'a str,
    units: &'a [Unit<'a>],
}

fn stage<'a>(id: &'a str, files: &'a [&'a str], units: &'a [Unit<'a>]) -> Stage<'a> {
    Stage {
        id,
        deps: &["knowledge-bootstrap"],
        working_dir: ".",
        files,
        description: "Change the store.",
        units,
    }
}

impl Stage<'_> {
    fn yaml(&self, flavour: &Flavour) -> String {
        let contract_file = flavour.contract_file.replace("@ID@", self.id);
        let mut files = self.files.to_vec();
        files.push(&contract_file);
        let description: String = self
            .description
            .lines()
            .map(|line| format!("        {line}\n"))
            .collect();
        let mut out = format!(
            "    - id: {id}\n      name: \"Stage {id}\"\n      summary: \"Changes {id}.\"\n      \
             stage_type: standard\n      working_dir: \"{dir}\"\n      dependencies: {deps:?}\n      \
             implementers: [claude, codex]\n      description: |\n{description}      \
             files: {files:?}\n      contracts:\n        - id: {id}-keeps-every-order\n          \
             file: \"{contract_file}\"\n          test: \"keeps_every_order\"\n          \
             runner: {runner}\n          scenario: \"two orders are written and read back\"\n          \
             rejects: \"a reader that drops the second order\"\n      \
             acceptance:\n        - \"{check}\"\n",
            id = self.id,
            dir = self.working_dir,
            deps = self.deps,
            runner = flavour.runner,
            check = flavour.check.replace("@ID@", self.id),
        );
        if !self.units.is_empty() {
            out.push_str("      units:\n");
            out.extend(self.units.iter().map(Unit::yaml));
        }
        out
    }
}

/// A bookend stage, which carries no units.
fn bookend(kind: &str, id: &str, deps: &[&str], check: &str) -> String {
    format!(
        "    - id: {id}\n      name: \"Stage {id}\"\n      summary: \"Runs {id}.\"\n      \
         stage_type: {kind}\n      working_dir: \".\"\n      dependencies: {deps:?}\n      \
         description: \"Run {id}.\"\n      acceptance:\n        - \"{check}\"\n"
    )
}

/// A version 2 plan: the stages between a knowledge stage and the closing bookends.
fn plan(flavour: &Flavour, regenerated: &[&str], stages: &[Stage]) -> String {
    const KNOWLEDGE_CHECK: &str = "loom knowledge check --strict";
    let mut body = String::new();
    if !regenerated.is_empty() {
        body.push_str(&format!(
            "  regenerated:\n    - paths: {regenerated:?}\n      command: \"make assets\"\n      \
             working_dir: \".\"\n"
        ));
    }
    let ids: Vec<&str> = stages.iter().map(|stage| stage.id).collect();
    body.push_str("  stages:\n");
    body.push_str(&bookend(
        "knowledge",
        "knowledge-bootstrap",
        &[],
        KNOWLEDGE_CHECK,
    ));
    body.extend(stages.iter().map(|stage| stage.yaml(flavour)));
    body.push_str(&bookend(
        "integration-verify",
        "integration-verify",
        &ids,
        flavour.suite,
    ));
    body.push_str(&bookend(
        "knowledge-distill",
        "knowledge-distill",
        &["integration-verify"],
        KNOWLEDGE_CHECK,
    ));
    document(2, &body)
}

fn document(version: u32, body: &str) -> String {
    format!(
        "# PLAN: Store\n\nImplements: none\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  \
         version: {version}\n{body}```\n\n<!-- END loom METADATA -->\n"
    )
}

fn verify(text: &str) -> VerifyReport {
    let report = verify_text(None, Path::new("PLAN.md"), text);
    assert!(!report.stopped, "the plan must parse: {:?}", report.errors);
    report
}

/// The report of a plan whose one standard stage `build` holds `unit`.
fn verify_unit(flavour: &Flavour, unit: Unit) -> VerifyReport {
    let files = [flavour.glob];
    verify(&plan(flavour, &[], &[stage("build", &files, &[unit])]))
}

fn assert_valid(report: &VerifyReport, what: &str) {
    assert!(report.valid, "{what}: {:?}", report.errors);
    assert!(report.errors.is_empty(), "{what}: {:?}", report.errors);
}

/// A valid plan without a structural warning.
fn assert_silent(report: &VerifyReport, what: &str) {
    assert_valid(report, what);
    let structural = &report.warnings.structural;
    assert!(structural.is_empty(), "{what}: {structural:?}");
}

/// The one error of a report, which must hold `text`.
fn only_error<'a>(report: &'a VerifyReport, text: &str, what: &str) -> &'a VerifyError {
    assert!(!report.valid, "{what}: the plan must be refused");
    assert_eq!(report.errors.len(), 1, "{what}: {:?}", report.errors);
    let error = &report.errors[0];
    assert!(error.message.contains(text), "{what}: {error:?}");
    error
}

/// The one structural warning of a valid report, which must hold every text.
fn assert_only_warning(report: &VerifyReport, texts: &[&str], what: &str) {
    assert_valid(report, what);
    let structural = &report.warnings.structural;
    assert_eq!(structural.len(), 1, "{what}: {structural:?}");
    for text in texts {
        assert!(structural[0].contains(text), "{what}: {structural:?}");
    }
    assert!(report.warnings.total() > 0, "{what}: --strict must fail");
}

/// Whether an error is about the stage, in its field or in its text.
fn names_stage(error: &VerifyError, id: &str) -> bool {
    error.stage_id.as_deref() == Some(id) || error.message.contains(&format!("'{id}'"))
}

#[test]
fn standard_stage_needs_units() {
    for flavour in FLAVOURS {
        let files = [flavour.glob];
        let report = verify(&plan(flavour, &[], &[stage("build", &files, &[])]));
        let error = only_error(&report, NO_UNITS, flavour.name);
        assert!(names_stage(error, "build"), "{}: {error:?}", flavour.name);

        let owns = [flavour.paths[0]];
        let report = verify_unit(flavour, unit("w1-store", &owns));
        assert_valid(&report, flavour.name);
    }
}

#[test]
fn luna_needs_mechanical() {
    for flavour in FLAVOURS {
        let owns = [flavour.paths[0]];
        let luna = Unit {
            lane: "codex luna",
            ..unit("w1-store", &owns)
        };
        let report = verify_unit(flavour, luna);
        assert_only_warning(&report, &["'codex luna'", "mechanical: true"], flavour.name);

        let mechanical = Unit {
            mechanical: true,
            ..luna
        };
        assert_silent(&verify_unit(flavour, mechanical), flavour.name);
    }
}

#[test]
fn astra_needs_why() {
    for flavour in FLAVOURS {
        let owns = [flavour.paths[0]];
        let astra = Unit {
            lane: "codex astra",
            settled: false,
            risk: "open-design",
            ..unit("w1-store", &owns)
        };
        let report = verify_unit(flavour, astra);
        assert_only_warning(&report, &["codex astra", "why is blank"], flavour.name);

        let explained = Unit {
            why: "the merge order of two writers needs a proof",
            ..astra
        };
        assert_silent(&verify_unit(flavour, explained), flavour.name);
    }
}

#[test]
fn settled_above_floor_warns() {
    for flavour in FLAVOURS {
        let owns = [flavour.paths[0]];
        let settled = Unit {
            lane: "opus",
            why: "the loader is shared by three packages",
            ..unit("w1-store", &owns)
        };
        let report = verify_unit(flavour, settled);
        assert_only_warning(&report, &["settled"], flavour.name);

        let risky = Unit {
            risk: "cross-module",
            ..settled
        };
        assert_silent(&verify_unit(flavour, risky), flavour.name);

        let floor = Unit {
            risk: "security",
            ..unit("w1-store", &owns)
        };
        assert_silent(&verify_unit(flavour, floor), flavour.name);
    }
}

/// The built files of a TypeScript package.
const DIST: &str = "web/dist/**";

/// The structural warnings about overlapping `files:` entries.
fn overlap_warnings(report: &VerifyReport) -> Vec<&String> {
    let structural = report.warnings.structural.iter();
    structural.filter(|w| w.contains(OVERLAPS)).collect()
}

/// Two independent stages, each owning its own path, that both list `output` in `files:`.
fn assert_output_forces_no_edge(
    flavour: &Flavour,
    output: &str,
    globs: [&str; 2],
    owned: [&str; 2],
) {
    let files = globs.map(|glob| [glob, output]);
    let owns = owned.map(|path| [path]);
    let units = [[unit("w1-a", &owns[0])], [unit("w2-b", &owns[1])]];
    let stages = [
        stage("part-a", &files[0], &units[0]),
        stage("part-b", &files[1], &units[1]),
    ];

    let report = verify(&plan(flavour, &[output], &stages));
    assert_valid(&report, output);
    assert_eq!(overlap_warnings(&report), Vec::<&String>::new());
    let shape = report.shape.expect("a valid plan has a shape");
    assert!(shape.edges.is_empty(), "{output}: {:?}", shape.edges);

    let report = verify(&plan(flavour, &[], &stages));
    assert_valid(&report, output);
    let overlaps = overlap_warnings(&report);
    assert_eq!(overlaps.len(), 1, "{output}: {overlaps:?}");
    assert!(overlaps[0].contains(output), "{overlaps:?}");
}

#[test]
fn regenerated_path_forces_no_edge() {
    assert_output_forces_no_edge(
        &RUST,
        DIST,
        ["src/a/**", "src/b/**"],
        ["src/a/load.rs", "src/b/merge.rs"],
    );
    assert_output_forces_no_edge(
        &PYTHON,
        "app/static/build/**",
        ["app/store/**", "app/search/**"],
        ["app/store/load.py", "app/search/index.py"],
    );
    assert_output_forces_no_edge(
        &TYPESCRIPT,
        DIST,
        ["web/src/cart/**", "web/src/search/**"],
        ["web/src/cart/total.ts", "web/src/search/index.ts"],
    );

    // The entry is skipped, and the stage's other entries still count.
    let units = [
        [unit("w1-lib", &["web/src/lib/store.ts"])],
        [unit("w2-app", &["web/src/app.ts"])],
    ];
    let stages = [
        stage("library", &["web/src/**", DIST], &units[0]),
        stage("app", &["web/src/app.ts", DIST], &units[1]),
    ];
    let report = verify(&plan(&TYPESCRIPT, &[DIST], &stages));
    assert_valid(&report, "a real overlap is a warning");
    let overlaps = overlap_warnings(&report);
    assert_eq!(overlaps.len(), 1, "{overlaps:?}");
    assert!(overlaps[0].contains("web/src/app.ts"), "{overlaps:?}");
    assert!(!overlaps[0].contains(DIST), "{overlaps:?}");
}

#[test]
fn unit_owning_outside_files_fails() {
    for flavour in FLAVOURS {
        let files = [flavour.glob];
        let other_owns = [flavour.elsewhere];
        for outside in [flavour.near_miss, flavour.elsewhere] {
            // Stage `other` lists the path, and its own unit owns a different one.
            let other_files = [outside, "docs/other.md"];
            let other_units = [unit("w2-other", &["docs/other.md"])];
            let owns = [outside];
            let units = [unit("w1-store", &owns)];
            let stages = [
                stage("build", &files, &units),
                stage("other", &other_files, &other_units),
            ];
            let report = verify(&plan(flavour, &[], &stages));
            let error = only_error(&report, OUTSIDE, flavour.name);
            assert!(names_stage(error, "build"), "{}: {error:?}", flavour.name);
            assert!(error.message.contains(outside), "{error:?}");
        }

        let owns = [flavour.paths[0]];
        let units = [unit("w1-store", &owns)];
        let other_units = [unit("w2-other", &other_owns)];
        let stages = [
            stage("build", &files, &units),
            stage("other", &other_owns, &other_units),
        ];
        assert_valid(&verify(&plan(flavour, &[], &stages)), flavour.name);
    }
}

const LOAD: &str = "src/store/load.py";

/// A stage depending on `deps` whose one unit owns `src/store/load.py`.
fn load_stage<'a>(id: &'a str, deps: &'a [&'a str], units: &'a [Unit<'a>]) -> Stage<'a> {
    Stage {
        deps,
        ..stage(id, &[LOAD], units)
    }
}

/// The report of one stage with a unit owning a directory and a second owning a file in it.
fn verify_handover(after: &[&str]) -> VerifyReport {
    let second = Unit {
        after,
        ..unit("w2-load", &[LOAD])
    };
    let units = [unit("w1-store", &["src/store/**"]), second];
    verify(&plan(
        &PYTHON,
        &[],
        &[stage("build", &["src/store/**"], &units)],
    ))
}

#[test]
fn path_ownership_follows_the_dependency_path() {
    let units = ["w1-skeleton", "w2-api", "w3-late"].map(|id| [unit(id, &[LOAD])]);
    let skeleton = load_stage("skeleton", &["knowledge-bootstrap"], &units[0]);
    let api = load_stage("api", &["skeleton"], &units[1]);

    let late = load_stage("late", &["api"], &units[2]);
    let chain = verify(&plan(&PYTHON, &[], &[skeleton, api, late]));
    assert_valid(&chain, "stages on one dependency path share a file");

    let prefixes = [
        [unit("w1-store", &["src/store"])],
        [unit("w2-front", &["src/storefront"])],
    ];
    let siblings = [
        stage("store", &["src/store"], &prefixes[0]),
        stage("storefront", &["src/storefront"], &prefixes[1]),
    ];
    assert_valid(
        &verify(&plan(&PYTHON, &[], &siblings)),
        "src/store does not hold src/storefront",
    );

    let search = load_stage("search", &["skeleton"], &units[2]);
    let fork = verify(&plan(&PYTHON, &[], &[skeleton, api, search]));
    only_error(&fork, SIBLING_STAGES, "two stages that run side by side");

    let unordered = verify_handover(&[]);
    only_error(&unordered, SAME_STAGE, "two units that run side by side");
    assert_valid(&verify_handover(&["w1-store"]), "a handover inside a stage");
}

/// A built file as the plan writes it from the root and from its package directory.
struct Built {
    flavour: &'static Flavour,
    glob: &'static str,
    file: &'static str,
    package: &'static str,
    in_package: &'static str,
    source: &'static str,
}

#[test]
fn regenerated_in_owns_fails() {
    let cases = [
        Built {
            flavour: &TYPESCRIPT,
            glob: "web/dist/**",
            file: "web/dist/app.js",
            package: "web",
            in_package: "dist/app.js",
            source: "web/src/app.ts",
        },
        Built {
            flavour: &PYTHON,
            glob: "app/static/build/**",
            file: "app/static/build/app.js",
            package: "app",
            in_package: "static/build/app.js",
            source: "app/views.py",
        },
    ];
    for case in &cases {
        let files = [case.source, case.file];
        let owned = [case.file];
        let owner = [unit("w1-bundle", &owned)];
        let from_root = stage("build", &files, &owner);
        let in_package = [case.in_package];
        let package_owner = [unit("w1-bundle", &in_package)];
        let from_package = Stage {
            working_dir: case.package,
            ..stage("build", &in_package, &package_owner)
        };
        for owning in [from_root, from_package] {
            let report = verify(&plan(case.flavour, &[case.glob], &[owning]));
            let error = only_error(&report, REGENERATED_OWNED, case.file);
            assert!(error.message.contains("'w1-bundle'"), "{error:?}");
            let report = verify(&plan(case.flavour, &[], &[owning]));
            assert_valid(&report, "a plan without regenerated paths");
        }

        let sources = [case.source];
        let source_owner = [unit("w1-source", &sources)];
        let listed = stage("build", &files, &source_owner);
        let report = verify(&plan(case.flavour, &[case.glob], &[listed]));
        assert_valid(&report, "a stage may list a regenerated path in files:");
    }
}

#[test]
fn no_worker_table_reader() {
    for flavour in FLAVOURS {
        let files = [flavour.glob];
        let table = format!(
            "Change the store.\n\n\
             | Worker | Role | Tier | Files owned | Shared context | Brief path |\n\
             | ------ | ---- | ---- | ----------- | -------------- | ---------- |\n\
             | w1-load | loader | sonnet | {} | none | - |\n\
             | w2-merge | merge | haiku | {} | none | - |\n\
             | w3-docs | docs | haiku | docs/unlisted.md | none | - |",
            flavour.paths[0], flavour.paths[0]
        );
        let owns = flavour.paths.map(|path| [path]);
        let units = [unit("u1-load", &owns[0]), unit("u2-merge", &owns[1])];
        let build = Stage {
            description: &table,
            ..stage("build", &files, &units)
        };
        let report = verify(&plan(flavour, &[], &[build]));
        assert_valid(&report, flavour.name);
        for (bucket, warnings) in report.warnings.sections() {
            for warning in warnings {
                for word in ["above the floor lanes", "worker"] {
                    let found = warning.to_lowercase().contains(word);
                    assert!(!found, "{} {bucket}: {warning}", flavour.name);
                }
            }
        }
        let shape = report.shape.expect("a valid plan has a shape");
        let counted = TierCounts { floor: 2, above: 0 };
        assert_eq!(shape.workers, counted, "{}", flavour.name);
    }
}

/// A version 1 plan with the three version 2 keys. Its units break the rules of a version 2
/// plan (a malformed id, a path outside `files:`, a regenerated path, an unlisted provider), and
/// its second stage has none.
const V1_BODY: &str = r#"  regenerated:
    - paths: ["web/dist/**"]
      command: "bun run build"
      working_dir: web
  stages:
    - id: build
      name: "Build"
      summary: "Builds the store."
      stage_type: standard
      working_dir: "."
      files: ["src/store/*.py"]
      acceptance:
        - "pytest tests/store"
      units:
        - id: Bad_Id
          owns: ["src/billing/invoice.py", "web/dist/app.js"]
          brief: doc/plans/briefs/store/bad.md
          lane: codex terra
      waive:
        - path: docs/changelog.md
          reason: "history entry; the old name is correct there"
    - id: export
      name: "Export"
      summary: "Exports the store."
      stage_type: standard
      working_dir: "."
      dependencies: ["build"]
      acceptance:
        - "pytest tests/export"
    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the suite."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["export"]
      acceptance:
        - "pytest"
"#;

#[test]
fn v1_plan_units_error() {
    let report = verify(&document(1, V1_BODY));
    assert!(!report.valid, "a version 1 plan may not use the three keys");
    for key in ["units", "waive", "regenerated"] {
        let named = report.errors.iter().filter(|error| {
            [key, "requires", "version: 2"]
                .iter()
                .all(|text| error.message.contains(text))
        });
        assert_eq!(named.count(), 1, "{key}: {:?}", report.errors);
    }
    // Nothing besides the three: no unit rule ran.
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
}

/// A fixture's text, read when the test runs so that this file compiles without it.
fn fixture(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn lines_starting_with(text: &str, start: &str) -> usize {
    let lines = text.lines().map(str::trim_start);
    lines.filter(|line| line.starts_with(start)).count()
}

#[test]
fn later_plan_unit_blocks_verify() {
    let text = fixture("plans/later-plan-units.md");
    for id in [
        "p1-pressure",
        "b-guard-shell",
        "d1-admission-delete",
        "template",
        "orchestration-skill",
        "ceilings",
    ] {
        let line = format!("- id: {id}");
        let held = text.lines().any(|l| l.trim() == line);
        assert!(held, "the fixture must hold unit {id}");
    }
    assert_eq!(lines_starting_with(&text, "lane:"), 6);
    assert!(!text.contains("after-plan-3"), "the marker must be removed");
    assert_silent(&verify(&text), "the later plans' unit blocks");
}

/// Whether an error holds any part of the conversion sentence.
fn mentions_conversion(error: &VerifyError) -> bool {
    CONVERSION.iter().any(|part| error.message.contains(part))
}

#[test]
fn old_form_plan_names_the_conversion() {
    let text = fixture("old-form-plan/plans/PLAN-orders.md");
    assert_eq!(text.matches("Files owned").count(), 2);
    assert_eq!(lines_starting_with(&text, "units:"), 0);

    let report = verify(&text);
    assert!(!report.valid, "a plan in old form must be refused");
    assert_eq!(report.errors.len(), 3, "{:?}", report.errors);
    for id in ["store", "web", "export"] {
        let named = report.errors.iter().filter(|e| names_stage(e, id));
        let named: Vec<&VerifyError> = named.collect();
        assert_eq!(named.len(), 1, "{id}: {:?}", report.errors);
        assert!(named[0].message.contains(NO_UNITS), "{:?}", named[0]);
        if id == "store" {
            for part in CONVERSION {
                assert!(named[0].message.contains(part), "{part}: {:?}", named[0]);
            }
        } else {
            assert!(!mentions_conversion(named[0]), "{:?}", named[0]);
        }
    }

    let report = verify_unit(&PYTHON, unit("w1-store", &["src/store/load.py"]));
    assert_valid(&report, "a plan with units");
    assert!(!report.errors.iter().any(mentions_conversion));
}
