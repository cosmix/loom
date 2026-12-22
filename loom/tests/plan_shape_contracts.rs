//! Contract tests for stage plan-shape: the shape block of `loom plan verify`
//! (`VerifyReport.shape`), unit lane counts, the removal of
//! the grouping warning, and the reasons a deep dependency edge must state in
//! the stage key `dependency_why`.

use std::path::Path;

use loom::plan::schema::{ShapeEdge, TierCounts};
use loom::plan_check::report::{verify_text, VerifyReport};

/// One stage of a fixture plan.
#[derive(Clone, Default)]
struct St {
    id: &'static str,
    kind: &'static str,
    deps: Vec<&'static str>,
    files: Vec<&'static str>,
    why: Vec<(&'static str, &'static str)>,
    description: Option<String>,
}

fn stage(id: &'static str, kind: &'static str, deps: &[&'static str]) -> St {
    St {
        id,
        kind,
        deps: deps.to_vec(),
        ..St::default()
    }
}

/// A standard stage.
fn standard(id: &'static str, deps: &[&'static str]) -> St {
    stage(id, "standard", deps)
}

/// A knowledge stage (no acceptance).
fn knowledge(id: &'static str, deps: &[&'static str]) -> St {
    stage(id, "knowledge", deps)
}

impl St {
    fn files(mut self, files: &[&'static str]) -> Self {
        self.files = files.to_vec();
        self
    }

    fn why(mut self, why: &[(&'static str, &'static str)]) -> Self {
        self.why = why.to_vec();
        self
    }

    fn table(mut self, table: &str) -> Self {
        self.description = Some(table.to_string());
        self
    }

    fn yaml(&self) -> String {
        let mut out = format!(
            "    - id: {id}\n      name: \"Stage {id}\"\n      summary: \"The {id} stage.\"\n      \
             stage_type: {kind}\n      working_dir: \".\"\n",
            id = self.id,
            kind = self.kind
        );
        if !self.deps.is_empty() {
            out.push_str(&format!("      dependencies: {}\n", list(&self.deps)));
        }
        if !self.files.is_empty() {
            out.push_str(&format!("      files: {}\n", list(&self.files)));
        }
        if !self.why.is_empty() {
            out.push_str("      dependency_why:\n");
            for (dep, reason) in &self.why {
                out.push_str(&format!("        {dep}: \"{reason}\"\n"));
            }
        }
        if matches!(self.kind, "standard" | "integration-verify") {
            out.push_str("      acceptance:\n        - \"true\"\n");
        }
        if let Some(description) = &self.description {
            out.push_str("      description: |\n");
            for line in description.lines() {
                out.push_str(&format!("        {line}\n"));
            }
        }
        out
    }
}

fn list(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("\"{item}\"")).collect();
    format!("[{}]", quoted.join(", "))
}

/// A version 1 plan holding `stages` in order.
fn plan(stages: &[St]) -> String {
    let body: String = stages.iter().map(St::yaml).collect();
    format!(
        "# Shape Plan\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n\
         {body}```\n\n<!-- END loom METADATA -->\n"
    )
}

fn verify(stages: &[St]) -> VerifyReport {
    verify_text(None, Path::new("PLAN.md"), &plan(stages))
}

fn errors(report: &VerifyReport) -> Vec<String> {
    report.errors.iter().map(|e| e.message.clone()).collect()
}

fn all_warnings(report: &VerifyReport) -> Vec<String> {
    let sections = report.warnings.sections();
    sections
        .iter()
        .flat_map(|(_, items)| items.to_vec())
        .collect()
}

/// The structural warnings that mention `dependency_why`.
fn reason_warnings(report: &VerifyReport) -> Vec<String> {
    report
        .warnings
        .structural
        .iter()
        .filter(|w| w.contains("dependency_why"))
        .cloned()
        .collect()
}

fn missing_reason(dependent: &str, dependency: &str) -> String {
    format!(
        "Stage '{dependent}': depends on stage '{dependency}', which itself depends on an \
         implementation stage"
    )
}

fn stray_reason(stage_id: &str, key: &str) -> String {
    format!("Stage '{stage_id}': dependency_why names '{key}', which is not a dependency of '{stage_id}'")
}

const TABLE_HEAD: &str = "| Worker | Role | Tier | Files owned | Shared context | Brief path |\n\
                          | ------ | ---- | ---- | ----------- | -------------- | ---------- |\n";

/// A six-column worker table with one row per `(worker, tier, files owned)`.
fn worker_table(rows: &[(&str, &str, &str)]) -> String {
    let mut table = TABLE_HEAD.to_string();
    for (worker, tier, files) in rows {
        table.push_str(&format!(
            "| {worker} | piece | {tier} | {files} | none | - |\n"
        ));
    }
    table
}

fn edge(stage: &str, depends_on: &str, shared: &[&str], why: Option<&str>) -> ShapeEdge {
    ShapeEdge {
        stage: stage.to_string(),
        depends_on: depends_on.to_string(),
        shared: shared.iter().map(|s| s.to_string()).collect(),
        why: why.map(str::to_string),
    }
}

#[test]
fn shape_counts_standard_stages_through_bookends() {
    let report = verify(&[
        knowledge("knowledge-bootstrap", &[]),
        standard("skeleton", &["knowledge-bootstrap"]),
        standard("api", &["skeleton"]),
        standard("ui", &["skeleton"]),
        standard("docs", &["api"]),
        knowledge("checkpoint", &["api"]),
        standard("late", &["checkpoint"]),
        stage(
            "integration-verify",
            "integration-verify",
            &["docs", "ui", "late"],
        ),
        stage(
            "knowledge-distill",
            "knowledge-distill",
            &["integration-verify"],
        ),
    ]);
    assert!(errors(&report).is_empty(), "errors: {:?}", errors(&report));
    let shape = report.shape.expect("a valid acyclic plan has a shape");
    assert_eq!(shape.implementation_stages, 5);
    assert_eq!(shape.depth, 3);
    assert_eq!(shape.level_widths, vec![1, 2, 2]);
    assert_eq!(shape.run_parallel, 2);
    assert_eq!(shape.default_parallel, 6);
}

#[test]
fn shape_edge_files_follow_the_overlap_rule() {
    let report = verify(&[
        knowledge("knowledge-bootstrap", &[]),
        standard("skeleton", &["knowledge-bootstrap"]).files(&["src/lib.rs", "src/api/mod.rs"]),
        standard("api", &["skeleton"]).files(&["src/api/**"]),
        standard("ui", &["skeleton"]).files(&["src/ui/**"]),
        standard("docs", &["api"]).files(&["**/*.md", "src/api/**"]),
        stage("integration-verify", "integration-verify", &["docs", "ui"]),
        stage(
            "knowledge-distill",
            "knowledge-distill",
            &["integration-verify"],
        ),
    ]);
    assert!(errors(&report).is_empty(), "errors: {:?}", errors(&report));
    let shape = report.shape.expect("a valid acyclic plan has a shape");
    let expected = vec![
        edge("api", "skeleton", &["src/api/** ~ src/api/mod.rs"], None),
        edge("ui", "skeleton", &[], None),
        edge("docs", "api", &["**/*.md ~ src/api/**", "src/api/**"], None),
    ];
    assert_eq!(shape.edges, expected);
    for e in &shape.edges {
        for id in [
            "integration-verify",
            "knowledge-bootstrap",
            "knowledge-distill",
        ] {
            assert_ne!(e.stage, id, "edge names a bookend: {e:?}");
            assert_ne!(e.depends_on, id, "edge names a bookend: {e:?}");
        }
    }
}

fn assert_no_shape_warning(report: &VerifyReport) {
    assert!(report.valid, "plan must be valid: {:?}", errors(report));
    for warning in all_warnings(report) {
        let lower = warning.to_lowercase();
        for word in ["depth", "width", "serial", "shape", "-p"] {
            assert!(
                !lower.contains(word),
                "warning mentions '{word}': {warning}"
            );
        }
    }
}

#[test]
fn shape_adds_no_warning() {
    let ids = ["s1", "s2", "s3", "s4", "s5", "s6"];
    let reason = "its tests call the registry the previous stage fills";
    let chain: Vec<St> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| match i {
            0 => standard(id, &[]),
            1 => standard(id, &[ids[0]]),
            _ => standard(id, &[ids[i - 1]]).why(&[(ids[i - 1], reason)]),
        })
        .collect();
    let chained = verify(&chain);
    assert_no_shape_warning(&chained);
    let shape = chained.shape.clone().expect("a valid plan has a shape");
    assert_eq!(shape.depth, 6);
    assert_eq!(shape.level_widths, vec![1; 6]);

    let flat: Vec<St> = ids.iter().map(|id| standard(id, &[])).collect();
    let flat = verify(&flat);
    assert_no_shape_warning(&flat);
    let shape = flat.shape.clone().expect("a valid plan has a shape");
    assert_eq!(shape.level_widths, vec![6]);
}

#[derive(Clone, Copy)]
enum Flavour {
    Python,
    TypeScript,
    Rust,
}

struct FlavourSpec {
    name: &'static str,
    owns_a: [&'static str; 3],
    owns_c: [&'static str; 2],
    files: &'static [&'static str],
    contract_file: &'static str,
    contract_test: &'static str,
    runner: &'static str,
    check: &'static str,
    suite: &'static str,
}

const PYTHON_SPEC: FlavourSpec = FlavourSpec {
    name: "python",
    owns_a: [
        "src/store/load.py",
        "src/store/save.py",
        "src/store/index.py",
    ],
    owns_c: ["src/store/cache.py", "src/store/merge.py"],
    files: &["src/store/*.py", "tests/store/test_load.py"],
    contract_file: "tests/store/test_load.py",
    contract_test: "test_loads_store",
    runner: "pytest",
    check: "pytest tests/store",
    suite: "pytest",
};

const TYPESCRIPT_SPEC: FlavourSpec = FlavourSpec {
    name: "typescript",
    owns_a: [
        "web/src/store/load.ts",
        "web/src/store/save.ts",
        "web/src/store/index.ts",
    ],
    owns_c: ["web/src/store/cache.ts", "web/src/store/merge.ts"],
    files: &["web/src/store/*.ts"],
    contract_file: "web/src/store/load.test.ts",
    contract_test: "loads store",
    runner: "bun-test",
    check: "bun test web/src/store",
    suite: "bun test",
};

const RUST_SPEC: FlavourSpec = FlavourSpec {
    name: "rust",
    owns_a: [
        "loom/src/store/load.rs",
        "loom/src/store/save.rs",
        "loom/src/store/index.rs",
    ],
    owns_c: ["loom/src/store/cache.rs", "loom/src/store/merge.rs"],
    files: &["loom/src/store/*.rs", "loom/tests/store.rs"],
    contract_file: "loom/tests/store.rs",
    contract_test: "loads_store",
    runner: "cargo-test",
    check: "cargo test --test store",
    suite: "cargo test --manifest-path loom/Cargo.toml --all-targets",
};

fn flavour_spec(flavour: Flavour) -> &'static FlavourSpec {
    match flavour {
        Flavour::Python => &PYTHON_SPEC,
        Flavour::TypeScript => &TYPESCRIPT_SPEC,
        Flavour::Rust => &RUST_SPEC,
    }
}

fn units_build_stage(spec: &FlavourSpec) -> String {
    let table = worker_table(&[
        ("table-1", "sonnet", spec.owns_a[0]),
        ("table-2", "sonnet", spec.owns_c[0]),
    ]);
    let desc: String = table
        .lines()
        .map(|line| format!("        {line}\n"))
        .collect();
    let files = list(spec.files);
    let owns_a = list(&spec.owns_a);
    let owns_c = list(&spec.owns_c);
    let check = spec.check;
    format!(
        "    - id: build\n      name: \"Build\"\n      summary: \"Builds the store.\"\n      \
         stage_type: standard\n      working_dir: \".\"\n      \
         dependencies: [\"knowledge-bootstrap\"]\n      implementers: [\"claude\", \"codex\"]\n      \
         files: {files}\n      description: |\n{desc}      \
         contracts:\n        - id: loads-store\n          file: \"{file}\"\n          \
         test: \"{test}\"\n          runner: {runner}\n          \
         scenario: \"a store is loaded by name\"\n          \
         rejects: \"a loader that ignores the name\"\n      \
         acceptance:\n        - \"{check}\"\n      units:\n        \
         - id: w1-a\n          owns: {owns_a}\n          brief: doc/plans/briefs/fixture/w1-a.md\n          \
         lane: haiku\n          facts: {{settled: true, mechanical: false, risk: none}}\n          \
         check: [\"{check}\"]\n        \
         - id: w2-b\n          owns: []\n          brief: doc/plans/briefs/fixture/w2-b.md\n          \
         lane: codex terra\n          facts: {{settled: true, mechanical: false, risk: none}}\n          \
         check: [\"{check}\"]\n        \
         - id: w3-c\n          owns: {owns_c}\n          brief: doc/plans/briefs/fixture/w3-c.md\n          \
         lane: sonnet\n          why: \"the retry order is open\"\n          \
         facts: {{settled: false, mechanical: false, risk: open-design}}\n          \
         check: [\"{check}\"]\n",
        file = spec.contract_file,
        test = spec.contract_test,
        runner = spec.runner,
    )
}

fn units_plan(flavour: Flavour) -> String {
    let spec = flavour_spec(flavour);
    let build = units_build_stage(spec);
    let suite = spec.suite;
    format!(
        "# Units Plan\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 2\n  stages:\n    \
         - id: knowledge-bootstrap\n      name: \"Knowledge bootstrap\"\n      \
         stage_type: knowledge\n      working_dir: \".\"\n      dependencies: []\n      \
         description: \"Re-verify the knowledge topics.\"\n      \
         acceptance:\n        - \"loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt\"\n\
         {build}    \
         - id: integration-verify\n      name: \"Integration verification\"\n      \
         stage_type: integration-verify\n      working_dir: \".\"\n      \
         dependencies: [\"build\"]\n      description: \"Verify the merged tree.\"\n      \
         acceptance:\n        - \"{suite}\"\n      units:\n        \
         - id: w4-verify\n          owns: []\n          brief: doc/plans/briefs/fixture/w4-verify.md\n          \
         lane: haiku\n          facts: {{settled: true, mechanical: false, risk: none}}\n    \
         - id: knowledge-distill\n      name: \"Knowledge distillation\"\n      \
         stage_type: knowledge-distill\n      working_dir: \".\"\n      \
         dependencies: [\"integration-verify\"]\n      description: \"Curate stage memories.\"\n      \
         acceptance:\n        - \"loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt\"\n\
         ```\n\n<!-- END loom METADATA -->\n"
    )
}

#[test]
fn unit_counts_count_units_once() {
    for flavour in [Flavour::Python, Flavour::TypeScript, Flavour::Rust] {
        let name = flavour_spec(flavour).name;
        let text = units_plan(flavour);
        let report = verify_text(None, Path::new("PLAN.md"), &text);
        assert!(report.valid, "{name} errors: {:?}", errors(&report));
        assert!(errors(&report).is_empty(), "{name}: {:?}", errors(&report));
        let shape = report.shape.expect("a valid plan has a shape");
        assert_eq!(shape.workers, TierCounts { floor: 3, above: 1 }, "{name}");
    }
}

#[test]
fn grouping_warning_is_gone() {
    let table = worker_table(&[
        ("w-1", "haiku", "src/g/one.rs"),
        ("w-2", "haiku", "src/g/two.rs"),
        ("w-3", "haiku", "src/g/three.rs"),
        ("w-4", "haiku", "src/g/four.rs"),
    ]);
    let report = verify(&[standard("grouped", &[]).files(&["src/g/**"]).table(&table)]);
    assert!(report.valid, "plan must be valid: {:?}", errors(&report));
    for warning in all_warnings(&report) {
        assert!(!warning.contains("group small tasks"), "{warning}");
        assert!(!warning.contains("exactly one path"), "{warning}");
    }
}

const DOCS_REASON: &str = "the docs build reads the registry the api fills";

fn depth_two_plan(docs_why: &[(&'static str, &'static str)]) -> Vec<St> {
    vec![
        knowledge("knowledge-bootstrap", &[]),
        standard("skeleton", &["knowledge-bootstrap"]),
        standard("api", &["skeleton"]),
        standard("docs", &["api"]).why(docs_why),
        stage("integration-verify", "integration-verify", &["docs"]),
        stage(
            "knowledge-distill",
            "knowledge-distill",
            &["integration-verify"],
        ),
    ]
}

#[test]
fn dependency_reason_is_required_past_depth_two() {
    let report = verify(&depth_two_plan(&[]));
    assert!(errors(&report).is_empty(), "errors: {:?}", errors(&report));
    let warnings = reason_warnings(&report);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let warning = &warnings[0];
    assert!(
        warning.starts_with(&missing_reason("docs", "api")),
        "{warning}"
    );
    assert!(
        warning.contains(
            "State what 'docs' needs from the finished work of 'api' (behaviour its tests \
             call, or output its text quotes)"
        ),
        "{warning}"
    );
    assert!(
        warning
            .contains("move the shared file or type into the first stage and drop the dependency"),
        "{warning}"
    );
    assert!(
        report
            .warnings
            .structural
            .iter()
            .all(|w| !w.starts_with("Stage 'api': depends on")),
        "{:?}",
        report.warnings.structural
    );

    let report = verify(&depth_two_plan(&[("api", DOCS_REASON)]));
    assert!(errors(&report).is_empty(), "errors: {:?}", errors(&report));
    assert!(
        reason_warnings(&report).is_empty(),
        "{:?}",
        reason_warnings(&report)
    );
    let shape = report.shape.expect("a valid plan has a shape");
    assert!(shape
        .edges
        .contains(&edge("docs", "api", &[], Some(DOCS_REASON))));
    assert!(shape.edges.contains(&edge("api", "skeleton", &[], None)));
}

#[test]
fn dependency_reason_follows_the_dependencys_own_chain() {
    let through_knowledge = verify(&[
        standard("skeleton", &[]),
        knowledge("checkpoint", &["skeleton"]),
        standard("api", &["checkpoint"]),
        standard("docs", &["api"]),
    ]);
    only_reason_warning(&through_knowledge, &missing_reason("docs", "api"));

    let join = verify(&[
        standard("alpha", &[]),
        standard("beta", &[]),
        standard("join", &["alpha", "beta"]),
    ]);
    assert!(errors(&join).is_empty(), "{:?}", errors(&join));
    assert!(
        reason_warnings(&join).is_empty(),
        "{:?}",
        reason_warnings(&join)
    );

    let top = verify(&[
        standard("alpha", &[]),
        standard("beta", &[]),
        standard("mid", &["alpha"]),
        standard("top", &["mid", "beta"]).why(&[("mid", "its tests call the mid registry")]),
    ]);
    assert!(errors(&top).is_empty(), "{:?}", errors(&top));
    assert!(
        reason_warnings(&top).is_empty(),
        "{:?}",
        reason_warnings(&top)
    );
}

/// Asserts `report` has no error and exactly one `dependency_why` warning,
/// which starts with `prefix`.
fn only_reason_warning(report: &VerifyReport, prefix: &str) {
    assert!(errors(report).is_empty(), "errors: {:?}", errors(report));
    let warnings = reason_warnings(report);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].starts_with(prefix), "{}", warnings[0]);
}

fn keyed_plan(docs: St, ui: St, checkpoint: St) -> Vec<St> {
    vec![
        standard("skeleton", &[]),
        standard("api", &["skeleton"]),
        docs,
        ui,
        checkpoint,
    ]
}

#[test]
fn dependency_reason_keys_are_checked() {
    let blank = verify(&keyed_plan(
        standard("docs", &["api"]).why(&[("api", "  ")]),
        standard("ui", &["skeleton"]),
        knowledge("checkpoint", &["skeleton"]),
    ));
    only_reason_warning(&blank, &missing_reason("docs", "api"));

    let stray = verify(&keyed_plan(
        standard("docs", &["api"]).why(&[("api", DOCS_REASON)]),
        standard("ui", &["skeleton"]).why(&[
            ("skeleton", "the ui reads the skeleton registry"),
            ("checkpoint", "x"),
        ]),
        knowledge("checkpoint", &["skeleton"]),
    ));
    only_reason_warning(&stray, &stray_reason("ui", "checkpoint"));

    let knowledge_stray = verify(&keyed_plan(
        standard("docs", &["api"]).why(&[("api", DOCS_REASON)]),
        standard("ui", &["skeleton"]),
        knowledge("checkpoint", &["skeleton"]).why(&[("api", "x")]),
    ));
    only_reason_warning(&knowledge_stray, &stray_reason("checkpoint", "api"));
}
