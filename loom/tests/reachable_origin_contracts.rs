//! Contracts of stage `reachable-origins`: `loom plan verify --strict`, run as a binary, reports
//! a `reachable` entry whose origin leads nowhere near the files the stage may write, and stays
//! silent when a stage the entry depends on may still edit that origin.
//!
//! The entry's symbol exists in neither case, as for any plan that adds code.

mod test_support;

use std::path::Path;

use serde_json::Value;
use tempfile::TempDir;

use test_support::git_repo::{isolate, TestRepo};
use test_support::loom_command;

const PLAN_PATH: &str = "doc/plans/PLAN-origins.md";
const STAGE: &str = "add-invoices";
const SYMBOL: &str = "render_invoice_total";
const ORIGIN: &str = "idle_entry_point";
const ORIGIN_FILE: &str = "src/idle.rs";

/// The committed sources. `idle_entry_point` calls nothing.
const SOURCES: [(&str, &str); 4] = [
    (
        "Cargo.toml",
        "[package]\nname = \"billing\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    ("src/lib.rs", "pub mod idle;\npub mod orders;\n"),
    (
        "src/orders.rs",
        "pub fn count_orders() -> u32 {\n    3\n}\n",
    ),
    (ORIGIN_FILE, "pub fn idle_entry_point() {}\n"),
];

const BRIEFS: [&str; 2] = ["w1-orders", "w1-invoices"];

/// `@EARLIER@` holds the files of the stage `add-invoices` depends on.
const PLAN: &str = r#"# PLAN: Origins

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
      files: ["doc/loom/knowledge/**"]
      acceptance:
        - "loom knowledge check --strict"
    - id: prepare-orders
      name: "Prepare orders"
      summary: "Prepares the order code."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      description: "Prepare the order code."
      implementers: ["claude"]
      files: @EARLIER@
      units:
        - id: w1-orders
          owns: @EARLIER_OWNS@
          brief: doc/plans/briefs/origins/w1-orders.md
          lane: haiku
          facts: {settled: true, mechanical: true, risk: none}
      contracts:
        - id: counts-every-order
          file: "tests/orders_contract.rs"
          test: "counts_every_order"
          runner: cargo-test
          scenario: "two orders are counted"
          rejects: "a counter that always answers three"
      acceptance:
        - "cargo test --test orders_contract"
    - id: add-invoices
      name: "Add invoices"
      summary: "Adds the invoice code."
      stage_type: standard
      working_dir: "."
      dependencies: ["prepare-orders"]
      description: "Add the invoice code."
      implementers: ["claude"]
      files: ["src/invoices/**", "tests/invoices_contract.rs"]
      units:
        - id: w1-invoices
          owns: ["src/invoices/**"]
          brief: doc/plans/briefs/origins/w1-invoices.md
          lane: haiku
          facts: {settled: true, mechanical: true, risk: none}
      reachable:
        - symbol: render_invoice_total
          from: idle_entry_point
          description: "The invoice total is rendered from the entry point."
      contracts:
        - id: totals-every-line
          file: "tests/invoices_contract.rs"
          test: "totals_every_line"
          runner: cargo-test
          scenario: "an invoice of two lines is rendered"
          rejects: "a total that drops the second line"
      acceptance:
        - "cargo test --test invoices_contract"
    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the suite on the merged tree."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["add-invoices"]
      description: "Verify the merged tree."
      acceptance:
        - "cargo test"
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

fn write(root: &Path, path: &str, content: &str) {
    let file = root.join(path);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("create parent");
    std::fs::write(&file, content).unwrap_or_else(|e| panic!("write {path}: {e}"));
}

/// A repository whose HEAD holds the sources, the briefs and a plan in which the stage before
/// `add-invoices` owns `earlier_sources`.
fn committed_repo(earlier_sources: &[&str]) -> TestRepo {
    let repo = TestRepo::builder().no_seed().create();
    for (path, content) in SOURCES {
        write(repo.path(), path, content);
    }
    for brief in BRIEFS {
        let path = format!("doc/plans/briefs/origins/{brief}.md");
        write(repo.path(), &path, "# Brief\n\nDo the unit's work.\n");
    }
    let files = [earlier_sources, &["tests/orders_contract.rs"]].concat();
    let plan = PLAN
        .replace("@EARLIER@", &format!("{files:?}"))
        .replace("@EARLIER_OWNS@", &format!("{earlier_sources:?}"));
    write(repo.path(), PLAN_PATH, &plan);
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "fixture"]);
    repo
}

/// What `loom plan verify --strict` answered for one plan.
struct Verdict {
    exit: Option<i32>,
    report: Value,
}

impl Verdict {
    /// Every warning of every bucket.
    fn warnings(&self) -> Vec<&str> {
        let buckets = self.report["warnings"].as_object().expect("warnings");
        buckets
            .values()
            .flat_map(|bucket| bucket.as_array().expect("warning bucket"))
            .map(|warning| warning.as_str().expect("warning text"))
            .collect()
    }

    fn assert_no_errors(&self) {
        let errors = self.report["errors"].as_array().expect("errors");
        assert!(errors.is_empty(), "the plan is valid: {errors:#?}");
    }

    /// Exit 1 on one warning, which names the stage, the symbol and the origin.
    fn assert_dead_end_reported(&self) {
        self.assert_no_errors();
        let warnings = self.warnings();
        assert_eq!(
            warnings.len(),
            1,
            "one warning about the dead-end origin, found {warnings:#?}\n{:#}",
            self.report
        );
        for name in [STAGE, SYMBOL, ORIGIN] {
            assert!(warnings[0].contains(name), "{name} not in {warnings:#?}");
        }
        assert_eq!(self.exit, Some(1), "--strict fails on the warning");
    }

    fn assert_silent(&self) {
        self.assert_no_errors();
        let warnings = self.warnings();
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:#?}");
        assert_eq!(self.exit, Some(0), "{:#}", self.report);
    }
}

/// Runs `loom plan verify --strict` on a fresh repository from [`committed_repo`].
fn verify_strict(earlier_sources: &[&str]) -> Verdict {
    let repo = committed_repo(earlier_sources);
    let home = TempDir::new().expect("loom home");
    write(home.path(), "config.toml", "[update]\ncheck = false\n");
    let mut command = loom_command();
    isolate(&mut command);
    let output = command
        .env("LOOM_HOME", home.path())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .current_dir(repo.path())
        .args(["plan", "verify", "--strict", "--json", PLAN_PATH])
        .output()
        .expect("run loom plan verify");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let report = serde_json::from_str(&stdout).unwrap_or_else(|e| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("no JSON report: {e}\n{stdout}\n{stderr}")
    });
    Verdict {
        exit: output.status.code(),
        report,
    }
}

#[test]
fn dead_end_origin_is_reported() {
    verify_strict(&["src/orders.rs"]).assert_dead_end_reported();
}

/// The two plans differ only in whether the earlier stage lists the origin's file, so silence
/// here comes from that file and a verify that never checks origins fails too.
#[test]
fn origin_the_stage_may_edit_is_silent() {
    verify_strict(&["src/orders.rs", ORIGIN_FILE]).assert_silent();
    verify_strict(&["src/orders.rs"]).assert_dead_end_reported();
}
