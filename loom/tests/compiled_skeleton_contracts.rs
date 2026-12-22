//! Contracts of stage `compiled-skeleton`: the plan keys `units`, `waive` and
//! `regenerated`, the unit types behind them, the copy of units onto the stage
//! record, the claim-check stubs, and the registrations later stages rely on.

use std::path::Path;

use anyhow::Result;
use tempfile::TempDir;

use loom::fs::extract_stage_definition;
use loom::fs::stage_store::{parse_stage_from_markdown, serialize_stage_to_markdown};
use loom::models::stage::{PlanIdentity, Stage};
use loom::orchestrator::busy::BusyOp;
use loom::plan::claims::{resolve_claims, unowned_consumers, GitTree, StageUnits, TreeView};
use loom::plan::parse_plan_content;
use loom::plan::parser::ParsedPlan;
use loom::plan::regenerated::{is_regenerated, read_snapshot, write_snapshot};
use loom::plan::schema::{
    AcceptanceCriterion, Lane, RegeneratedPath, RiskClass, UnitFacts, UnitSpec, WaivedPath,
};

const LANE_WORDS: [&str; 10] = [
    "haiku",
    "sonnet",
    "opus",
    "codex luna",
    "codex terra",
    "codex sol",
    "codex astra",
    "agy helium",
    "agy neon",
    "agy carbon",
];

const STUB_TEXT: &str = "replaced by stage plan-claims";

/// The parts of the fixture plan that differ between ecosystems. The first
/// unit owns `owns` and runs `check`; the second owns `notes` alone.
struct Flavour {
    name: &'static str,
    owns: &'static [&'static str],
    notes: &'static str,
    contract_file: &'static str,
    check: &'static str,
    lane: &'static str,
    parsed_lane: Lane,
    risk: &'static str,
    parsed_risk: RiskClass,
    regenerated: (&'static str, &'static str, &'static str),
}

const PYTHON: Flavour = Flavour {
    name: "python",
    owns: &["src/store/load.py", "tests/store/test_load.py"],
    notes: "docs/store.md",
    contract_file: "tests/contracts/test_store.py",
    check: "pytest tests/store/test_load.py",
    lane: "codex terra",
    parsed_lane: Lane::CodexTerra,
    risk: "cross-module",
    parsed_risk: RiskClass::CrossModule,
    regenerated: ("uv.lock", "uv lock", "."),
};

const TYPESCRIPT: Flavour = Flavour {
    name: "typescript",
    owns: &["web/src/lib/store.ts"],
    notes: "web/src/lib/notes.ts",
    contract_file: "web/src/lib/store.contract.test.ts",
    check: "bunx vitest run web/src/lib/store.test.ts",
    lane: "agy neon",
    parsed_lane: Lane::AgyNeon,
    risk: "open-design",
    parsed_risk: RiskClass::OpenDesign,
    regenerated: ("web/dist/**", "bun run build", "web"),
};

const RUST: Flavour = Flavour {
    name: "rust",
    owns: &["src/store.rs"],
    notes: "src/notes.rs",
    contract_file: "tests/store_contracts.rs",
    check: "cargo test --lib store::",
    lane: "opus",
    parsed_lane: Lane::Opus,
    risk: "security",
    parsed_risk: RiskClass::Security,
    regenerated: ("Cargo.lock", "cargo generate-lockfile", "."),
};

const FLAVOURS: [&Flavour; 3] = [&PYTHON, &TYPESCRIPT, &RUST];

const TEMPLATE: &str = r#"# PLAN: Store

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  regenerated:
    - paths: ["@GLOB@"]
      command: "@COMMAND@"
      working_dir: "@DIR@"
  stages:
    - id: store
      name: "Store"
      stage_type: standard
      working_dir: "."
      dependencies: []
      description: "Load the store."
      implementers: [claude, codex, agy]
      files: [@OWNS@, "@NOTES@", "@CONTRACT@"]
      contracts:
        - id: loads-the-store
          file: "@CONTRACT@"
          test: "loads_the_store"
          scenario: "a store with one entry is loaded"
          rejects: "a loader that returns an empty store"
      acceptance:
        - "@CHECK@"
      units:
        - id: w1-store
          owns: [@OWNS@]
          creates: [StoreLoad]
          changes: [load_store]
          brief: doc/plans/briefs/store/w1-store.md
          lane: "@LANE@"
          facts:
            settled: false
            mechanical: true
            risk: @RISK@
          check:
            - "@CHECK@"
            - command: "@CHECK@"
              timeout_secs: 90
              exit_code: 3
          why: "the loader is shared"
        - id: w2-notes
          owns: ["@NOTES@"]
          brief: doc/plans/briefs/store/w2-notes.md
          after: [w1-store]
          lane: haiku
      waive:
        - path: docs/changelog.md
          reason: "history entry; the old name is correct there"
```

<!-- END loom METADATA -->
"#;

fn plan_text(flavour: &Flavour) -> String {
    let owns: Vec<String> = flavour.owns.iter().map(|p| format!("\"{p}\"")).collect();
    let (glob, command, dir) = flavour.regenerated;
    TEMPLATE
        .replace("@OWNS@", &owns.join(", "))
        .replace("@NOTES@", flavour.notes)
        .replace("@CONTRACT@", flavour.contract_file)
        .replace("@CHECK@", flavour.check)
        .replace("@LANE@", flavour.lane)
        .replace("@RISK@", flavour.risk)
        .replace("@GLOB@", glob)
        .replace("@COMMAND@", command)
        .replace("@DIR@", dir)
}

/// The flavour's plan with the first `from` replaced by `to`.
fn edited_plan(flavour: &Flavour, from: &str, to: &str) -> String {
    let text = plan_text(flavour);
    assert!(text.contains(from), "the fixture must hold {from:?}");
    text.replacen(from, to, 1)
}

fn parse(text: &str) -> Result<ParsedPlan> {
    parse_plan_content(text, Path::new("PLAN-store.md"))
}

fn parsed(flavour: &Flavour) -> ParsedPlan {
    parse(&plan_text(flavour)).unwrap_or_else(|e| panic!("{} plan: {e:#}", flavour.name))
}

/// The whole error chain of a plan that must not parse.
fn parse_failure(text: &str, what: &str) -> String {
    match parse(text) {
        Ok(_) => panic!("a plan with {what} must not parse"),
        Err(error) => format!("{error:#}"),
    }
}

fn regenerated(paths: &str, command: &str, working_dir: &str) -> RegeneratedPath {
    RegeneratedPath {
        paths: vec![paths.to_string()],
        command: command.to_string(),
        working_dir: working_dir.to_string(),
    }
}

fn waived_changelog() -> WaivedPath {
    WaivedPath {
        path: "docs/changelog.md".to_string(),
        reason: "history entry; the old name is correct there".to_string(),
    }
}

fn assert_first_unit(unit: &UnitSpec, flavour: &Flavour) {
    let name = flavour.name;
    assert_eq!(unit.id, "w1-store", "{name}");
    assert_eq!(unit.owns, flavour.owns, "{name}");
    assert_eq!(unit.creates, ["StoreLoad"], "{name}");
    assert_eq!(unit.changes, ["load_store"], "{name}");
    assert_eq!(unit.brief, "doc/plans/briefs/store/w1-store.md", "{name}");
    assert!(unit.after.is_empty(), "{name}: {:?}", unit.after);
    assert_eq!(unit.lane, flavour.parsed_lane, "{name}");
    assert_eq!(unit.lane.as_str(), flavour.lane, "{name}");
    let facts = UnitFacts {
        settled: false,
        mechanical: true,
        risk: flavour.parsed_risk,
    };
    assert_eq!(unit.facts, facts, "{name}");
    assert_eq!(unit.why, "the loader is shared", "{name}");
    let [AcceptanceCriterion::Simple(simple), AcceptanceCriterion::Extended(map)] =
        unit.check.as_slice()
    else {
        panic!(
            "{name}: a string check and a map check, got {:?}",
            unit.check
        );
    };
    assert_eq!(simple, flavour.check, "{name}");
    assert_eq!(map.command, flavour.check, "{name}");
    assert_eq!(map.timeout_secs, Some(90), "{name}");
    assert_eq!(map.exit_code, Some(3), "{name}");
}

fn assert_second_unit(unit: &UnitSpec, flavour: &Flavour) {
    let name = flavour.name;
    assert_eq!(unit.id, "w2-notes", "{name}");
    assert_eq!(unit.owns, [flavour.notes], "{name}");
    assert!(unit.creates.is_empty(), "{name}: {:?}", unit.creates);
    assert!(unit.changes.is_empty(), "{name}: {:?}", unit.changes);
    assert_eq!(unit.brief, "doc/plans/briefs/store/w2-notes.md", "{name}");
    assert_eq!(unit.after, ["w1-store"], "{name}");
    assert_eq!(unit.lane, Lane::Haiku, "{name}");
    assert!(unit.facts.settled, "{name}: facts default to settled");
    assert!(
        !unit.facts.mechanical,
        "{name}: facts default to unmechanical"
    );
    assert_eq!(unit.facts.risk, RiskClass::None, "{name}");
    assert!(unit.check.is_empty(), "{name}: {:?}", unit.check);
    assert_eq!(unit.why, "", "{name}");
}

#[test]
fn plan_with_units_waive_and_regenerated_parses() {
    for flavour in FLAVOURS {
        let plan = parsed(flavour);
        let name = flavour.name;

        assert_eq!(plan.stages.len(), 1, "{name}");
        let stage = &plan.stages[0];
        assert_eq!(stage.units.len(), 2, "{name}: {:?}", stage.units);
        assert_first_unit(&stage.units[0], flavour);
        assert_second_unit(&stage.units[1], flavour);
        assert_eq!(stage.waive, [waived_changelog()], "{name}");

        let (glob, command, dir) = flavour.regenerated;
        assert_eq!(
            plan.metadata.loom.regenerated,
            [regenerated(glob, command, dir)],
            "{name}"
        );
    }
}

#[test]
fn an_unknown_lane_fails_naming_it() {
    let unknown = [
        "opus-4",
        "Haiku",
        "codex-terra",
        "claude-haiku",
        "codex",
        "gpt-6.1-terra",
        "",
    ];
    for flavour in FLAVOURS {
        let written = format!("lane: \"{}\"", flavour.lane);
        for bad in unknown {
            let text = edited_plan(flavour, &written, &format!("lane: \"{bad}\""));
            let what = format!("lane {bad:?} ({})", flavour.name);
            let message = parse_failure(&text, &what);
            assert!(
                message.contains(&format!("unknown variant `{bad}`")),
                "{what}: the error must name the value: {message}"
            );
            // The bad value may itself hold a lane word, so read the accepted words after it.
            let listed = message.split("expected one of").nth(1).unwrap_or_default();
            for word in LANE_WORDS {
                assert!(
                    listed.contains(word),
                    "{what}: the error must list `{word}`: {message}"
                );
            }
        }
        for word in LANE_WORDS {
            let text = edited_plan(flavour, &written, &format!("lane: \"{word}\""));
            let plan =
                parse(&text).unwrap_or_else(|e| panic!("lane {word} ({}): {e:#}", flavour.name));
            assert_eq!(plan.stages[0].units[0].lane.as_str(), word);
        }
    }
}

/// One wrong key or value at a time in the Python plan: the fixture text, its
/// replacement, and what the error must say.
const WRONG_EDITS: [(&str, &str, &str); 7] = [
    (
        "creates: [StoreLoad]",
        "model: opus",
        "unknown field `model`",
    ),
    ("mechanical: true", "speed: fast", "unknown field `speed`"),
    (
        "risk: cross-module",
        "risk: Security",
        "unknown variant `Security`",
    ),
    (
        "risk: cross-module",
        "risk: crossmodule",
        "unknown variant `crossmodule`",
    ),
    (
        "- path: docs/changelog.md",
        "- path: docs/changelog.md\n          why: \"history\"",
        "unknown field `why`",
    ),
    (
        "command: \"uv lock\"",
        "command: \"uv lock\"\n      cmd: \"uv lock\"",
        "unknown field `cmd`",
    ),
    (
        "      command: \"uv lock\"\n",
        "",
        "missing field `command`",
    ),
];

#[test]
fn an_unknown_fact_or_key_fails_naming_it() {
    for (from, to, said) in WRONG_EDITS {
        let message = parse_failure(&edited_plan(&PYTHON, from, to), said);
        assert!(message.contains(said), "expected {said:?} in: {message}");
    }

    for (word, class) in [
        ("cross-module", RiskClass::CrossModule),
        ("open-design", RiskClass::OpenDesign),
    ] {
        let text = edited_plan(&PYTHON, "risk: cross-module", &format!("risk: {word}"));
        let plan = parse(&text).unwrap_or_else(|e| panic!("risk {word}: {e:#}"));
        assert_eq!(plan.stages[0].units[0].facts.risk, class, "{word}");
    }
}

/// The new keys that appear at the start of a line of a serialised stage.
fn unit_keys_in(document: &str) -> Vec<&'static str> {
    ["units:", "waive:", "contract_session:"]
        .into_iter()
        .filter(|key| document.lines().any(|l| l.trim_start().starts_with(key)))
        .collect()
}

#[test]
fn a_stage_record_round_trips_its_units() {
    let plan = parsed(&PYTHON);
    let mut definition = plan.stages[0].clone();
    assert_first_unit(&definition.units[0], &PYTHON);

    let mut stage = Stage::from_definition(&definition, &PlanIdentity::from(&plan));
    assert_eq!(stage.unit_record.units, definition.units);
    assert_eq!(stage.unit_record.waive, definition.waive);
    assert_eq!(stage.unit_record.contract_session, None);

    stage.unit_record.contract_session = Some("s1".to_string());
    let document = serialize_stage_to_markdown(&stage).expect("serialise the stage");
    assert_eq!(
        unit_keys_in(&document),
        ["units:", "waive:", "contract_session:"]
    );
    let read = parse_stage_from_markdown(&document).expect("parse the stage file");
    assert_eq!(read.unit_record.units, definition.units);
    assert_eq!(read.unit_record.waive, [waived_changelog()]);
    assert_eq!(read.unit_record.contract_session.as_deref(), Some("s1"));

    let projected = extract_stage_definition(&document).expect("project the definition");
    assert_eq!(projected.units, definition.units);
    assert_eq!(projected.waive, definition.waive);

    definition.units.clear();
    definition.waive.clear();
    let plain = Stage::from_definition(&definition, &PlanIdentity::from(&plan));
    let document = serialize_stage_to_markdown(&plain).expect("serialise the plain stage");
    assert!(unit_keys_in(&document).is_empty(), "{document}");
    let read = parse_stage_from_markdown(&document).expect("parse the plain stage file");
    assert!(read.unit_record.units.is_empty());
    assert!(read.unit_record.waive.is_empty());
    assert_eq!(read.unit_record.contract_session, None);
}

/// A tree of one Python module and its caller, answering every question.
struct FakeTree;

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok(vec!["src/app.py".into(), "src/store/load.py".into()])
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
        match word {
            "load_store" => self.tracked_files(),
            _ => Ok(Vec::new()),
        }
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.tracked_files()?.iter().any(|file| file == path))
    }
}

fn assert_stub<T: std::fmt::Debug>(what: &str, result: Result<T>) {
    let error = result.expect_err(what);
    let message = format!("{error:#}");
    assert!(message.contains(STUB_TEXT), "{what}: {message}");
}

#[test]
fn claim_stubs_fail_loudly() {
    let unit = UnitSpec {
        id: "w1-store".to_string(),
        owns: vec!["src/store/load.py".to_string()],
        creates: Vec::new(),
        changes: vec!["load_store".to_string()],
        brief: "doc/plans/briefs/store/w1-store.md".to_string(),
        after: Vec::new(),
        lane: Lane::Haiku,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    };
    let plan = [StageUnits {
        stage_id: "store",
        units: std::slice::from_ref(&unit),
        waive: &[],
        exempt_paths: &[],
    }];
    assert_stub(
        "resolve_claims",
        resolve_claims(&FakeTree, &plan, None, &[]),
    );
    assert_stub(
        "unowned_consumers",
        unowned_consumers(&FakeTree, &plan, None, &[]),
    );

    let root = TempDir::new().expect("create a scratch root");
    let tree = GitTree::at_head(root.path()).expect("at_head runs nothing");
    assert_stub("tracked_files", tree.tracked_files());
    assert_stub("files_holding_word", tree.files_holding_word("load_store"));
    assert_stub("exists", tree.exists("src/store/load.py"));
}

#[test]
fn registrations_are_readable() {
    let work = TempDir::new().expect("create a scratch work directory");
    let entries = [
        regenerated("web/dist/**", "bun run build", "web"),
        regenerated("uv.lock", "uv lock", "."),
        regenerated("Cargo.lock", "cargo generate-lockfile", "."),
    ];
    write_snapshot(work.path(), &entries).expect("write the snapshot");

    let config = std::fs::read_to_string(work.path().join("config.toml"))
        .expect("the snapshot goes to config.toml");
    assert!(config.contains("plan_regenerated"), "{config}");
    let read = read_snapshot(work.path()).expect("read the snapshot");
    assert_eq!(read, entries);

    for path in ["web/dist/app.js", "uv.lock", "Cargo.lock"] {
        assert!(is_regenerated(path, &read), "{path} is regenerated");
    }
    for path in ["sub/uv.lock", "docs/web/dist/app.js", "uv.lock.bak"] {
        assert!(!is_regenerated(path, &read), "{path} is not regenerated");
    }

    for (word, op) in [
        ("regeneration", BusyOp::Regeneration),
        ("unit-claims", BusyOp::UnitClaims),
    ] {
        assert_eq!(BusyOp::parse(word), Some(op), "{word}");
        assert_eq!(op.as_str(), word);
    }
    assert_eq!(BusyOp::parse("unit_claims"), None);
}
