use super::*;
use crate::fs::{stage_files::find_stage_file, stage_store::save_stage};
use crate::models::stage::Lane;
use crate::plan::claims::{ClaimKind, ClaimWarning};
use crate::unit_claims::AmendedClaims;
use std::fs;
use std::os::unix::fs::symlink;
use std::time::Instant;
use tempfile::TempDir;

const RUST_BRIEF: &str = "doc/briefs/u-rust.md";
const PY_BRIEF: &str = "doc/briefs/u-py.md";
const APP: &str = "src/app/main.py";
const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
struct FakeTree(Vec<String>);

impl TreeView for FakeTree {
    fn tracked_files(&self) -> Result<Vec<String>> {
        Ok(self.0.clone())
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
        Ok(if word == "parse_args" {
            self.0.clone()
        } else {
            Vec::new()
        })
    }

    fn exists(&self, path: &str) -> Result<bool> {
        Ok(self.0.iter().any(|file| {
            file == path
                || file
                    .strip_prefix(path)
                    .is_some_and(|rest| rest.starts_with('/'))
        }))
    }
}

fn unit(id: &str, owns: &str, changes: &str, brief: &str) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec![owns.into()],
        creates: Vec::new(),
        changes: vec![changes.into()],
        brief: brief.into(),
        after: Vec::new(),
        lane: Lane::CodexSol,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

struct Fixture {
    work: TempDir,
    tree: TempDir,
    alpha: Stage,
    beta: Stage,
}

impl Fixture {
    fn new() -> Self {
        let work = TempDir::new().unwrap();
        let tree = TempDir::new().unwrap();
        let mut alpha = Stage::new("alpha".to_string(), None);
        alpha.unit_record.units = vec![
            unit("u-rust", "src/store/load.rs", "load_store", RUST_BRIEF),
            unit("u-py", "src/store/load.py", "parse_args", PY_BRIEF),
        ];
        let mut beta = Stage::new("beta".to_string(), None);
        // `Stage::new` appends a timestamp to the name; the tests address both by name.
        alpha.id = "alpha".into();
        beta.id = "beta".into();
        beta.unit_record.units = vec![unit("u-app", APP, "main", "doc/briefs/u-app.md")];
        save_stage(&alpha, work.path()).unwrap();
        save_stage(&beta, work.path()).unwrap();
        for unit in alpha
            .unit_record
            .units
            .iter()
            .chain(&beta.unit_record.units)
        {
            write(tree.path(), &unit.brief, unit.changes[0].as_bytes());
        }
        Self {
            work,
            tree,
            alpha,
            beta,
        }
    }

    fn plan(&self) -> PlanContext {
        PlanContext {
            stages: vec![self.alpha.clone(), self.beta.clone()],
            regenerated: Vec::new(),
        }
    }

    fn check(&self, check: CheckFns) -> UnitClaims {
        check_units(
            &FakeTree::default(),
            &self.plan(),
            &self.alpha,
            &self.alpha.unit_record.units,
            &[],
            check,
        )
    }

    fn run(&self, check: CheckFns, timeout: Duration) {
        run_with(
            self.work.path(),
            &self.alpha,
            self.tree.path(),
            Arc::new(FakeTree::default()),
            check,
            timeout,
        );
    }

    fn record(&self) -> UnitClaims {
        unit_claims::load(self.work.path(), &self.alpha.id)
            .unwrap()
            .unwrap()
    }

    fn check_consumer_on_disk(&self) -> UnitClaims {
        let plan = read_plan_context(self.work.path()).unwrap();
        let tree = FakeTree(vec![APP.into()]);
        check_units(
            &tree,
            &plan,
            &self.alpha,
            &self.alpha.unit_record.units,
            &[],
            CheckFns {
                consumers: uncovered_consumers,
                ..EMPTY
            },
        )
    }
}

fn write(root: &Path, path: &str, bytes: &[u8]) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

const EMPTY: CheckFns = CheckFns {
    resolve: |_, _, _, _| Ok(Vec::new()),
    consumers: |_, _, _, _| Ok(ConsumerReport::default()),
};

const PANIC: CheckFns = CheckFns {
    resolve: |_, _, _, _| panic!("unexpected resolve"),
    consumers: |_, _, _, _| panic!("unexpected consumers"),
};

const RESOLVE_ERROR: CheckFns = CheckFns {
    resolve: |_, _, _, _| Err(anyhow!("index unavailable")),
    ..EMPTY
};

fn failure(unit_id: &str, claim: &str, reason: &str) -> ClaimFailure {
    ClaimFailure {
        kind: ClaimKind::ChangesSymbol,
        stage_id: "alpha".into(),
        unit_id: unit_id.into(),
        claim: claim.into(),
        reason: reason.into(),
    }
}

fn warning(unit_id: &str, reason: &str) -> ClaimWarning {
    ClaimWarning {
        kind: ClaimKind::Consumer,
        stage_id: "alpha".into(),
        unit_id: unit_id.into(),
        claim: APP.into(),
        reason: reason.into(),
    }
}

fn removed_python_symbol(
    _: &dyn TreeView,
    _: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    Ok(vec![failure(
        "u-py",
        "parse_args",
        "symbol parse_args not found",
    )])
}

fn assert_unit(record: &UnitClaims, id: &str, state: ClaimState, failures: &[&str]) {
    let claim = &record.units[id];
    assert_eq!(claim.state, state);
    assert_eq!(claim.failures, failures);
}

#[test]
fn a_removed_symbol_holds_only_its_unit() {
    let fixture = Fixture::new();
    let python = fixture.check(CheckFns {
        resolve: removed_python_symbol,
        ..EMPTY
    });
    assert_unit(
        &python,
        "u-py",
        ClaimState::Held,
        &["symbol parse_args not found"],
    );
    assert_unit(&python, "u-rust", ClaimState::Resolved, &[]);
    let rust = fixture.check(CheckFns {
        resolve: |_, _, _, _| {
            Ok(vec![failure(
                "u-rust",
                "load_store",
                "symbol load_store not found",
            )])
        },
        ..EMPTY
    });
    assert_unit(
        &rust,
        "u-rust",
        ClaimState::Held,
        &["symbol load_store not found"],
    );
    assert_unit(&rust, "u-py", ClaimState::Resolved, &[]);
}

#[test]
fn a_consumer_warning_holds_the_unit_it_names() {
    let report = Fixture::new().check(CheckFns {
        consumers: |_, _, _, _| {
            Ok(ConsumerReport {
                warnings: vec![warning("u-rust", "unowned caller")],
                notes: Vec::new(),
            })
        },
        ..EMPTY
    });
    let failure = format!("{APP}: unowned caller");
    assert_unit(&report, "u-rust", ClaimState::Held, &[&failure]);
    assert_unit(&report, "u-py", ClaimState::Resolved, &[]);
}

#[test]
fn an_error_records_every_unit_unchecked() {
    let consumer_error = CheckFns {
        consumers: |_, _, _, _| Err(anyhow!("index unavailable")),
        ..EMPTY
    };
    for check in [RESOLVE_ERROR, consumer_error] {
        let fixture = Fixture::new();
        fixture.run(check, TIMEOUT);
        let claims = fixture.record();
        assert_eq!(claims, fixture.check(check));
        for id in ["u-rust", "u-py"] {
            assert_unit(&claims, id, ClaimState::Unchecked, &["index unavailable"]);
        }
    }
}

#[test]
fn every_record_entry_carries_its_unit_brief() {
    let held = CheckFns {
        resolve: removed_python_symbol,
        ..EMPTY
    };
    for check in [held, RESOLVE_ERROR] {
        let fixture = Fixture::new();
        fixture.run(check, TIMEOUT);
        for record in [fixture.check(check), fixture.record()] {
            for unit in &fixture.alpha.unit_record.units {
                assert_eq!(record.units[&unit.id].brief, unit.brief);
            }
        }
    }
}

#[test]
fn a_plan_file_path_failure_holds_nothing() {
    let claims = Fixture::new().check(CheckFns {
        resolve: |_, _, _, _| {
            Ok(vec![ClaimFailure {
                kind: ClaimKind::Path,
                ..failure("", "plan.yaml", "path is missing")
            }])
        },
        ..EMPTY
    });
    assert_unit(&claims, "u-rust", ClaimState::Resolved, &[]);
    assert_unit(&claims, "u-py", ClaimState::Resolved, &[]);
    assert_eq!(claims.notes, ["plan.yaml: path is missing"]);
}

#[test]
fn an_existing_record_is_not_recomputed() {
    let fixture = Fixture::new();
    let mut existing = fixture.check(CheckFns {
        resolve: removed_python_symbol,
        ..EMPTY
    });
    existing.units.get_mut("u-py").unwrap().amended = Some(AmendedClaims {
        owns: vec!["src/store/load.py".into()],
        creates: Vec::new(),
        changes: Vec::new(),
    });
    unit_claims::save(fixture.work.path(), &existing).unwrap();
    fixture.run(PANIC, TIMEOUT);
    assert_eq!(fixture.record(), existing);
}

#[test]
fn a_stage_without_units_runs_no_check() {
    let mut fixture = Fixture::new();
    fixture.alpha.unit_record.units.clear();
    fixture.run(PANIC, TIMEOUT);
    assert!(unit_claims::load(fixture.work.path(), "alpha")
        .unwrap()
        .is_none());
}

#[test]
fn a_slow_check_records_unchecked() {
    let fixture = Fixture::new();
    let slow = CheckFns {
        resolve: |_, _, _, _| {
            std::thread::sleep(Duration::from_secs(2));
            Ok(Vec::new())
        },
        ..EMPTY
    };
    let start = Instant::now();
    fixture.run(slow, Duration::from_millis(50));
    assert!(start.elapsed() < Duration::from_secs(1));
    let record = fixture.record();
    assert_eq!(record.units.len(), 2);
    for claim in record.units.values() {
        assert_eq!(claim.state, ClaimState::Unchecked);
        assert!(claim.failures[0].contains("timed out"));
    }
}

#[test]
fn a_panicked_check_records_unchecked() {
    let fixture = Fixture::new();
    fixture.run(PANIC, TIMEOUT);
    let claims = fixture.record();
    for id in ["u-rust", "u-py"] {
        assert_unit(
            &claims,
            id,
            ClaimState::Unchecked,
            &["unit claim check stopped without an answer"],
        );
    }
}

#[test]
fn plan_text_is_cleaned_before_it_is_recorded() {
    let claims = Fixture::new().check(CheckFns {
        resolve: |_, _, _, _| {
            let reason = format!("bad\x1b\n{}", "界".repeat(2000));
            Ok(vec![
                failure("u-py", "parse_args", &reason);
                MAX_FAILURES + 1
            ])
        },
        consumers: |_, _, _, _| {
            Ok(ConsumerReport {
                warnings: Vec::new(),
                notes: vec!["note\n\x1b".into(); MAX_NOTES + 1],
            })
        },
    });
    let failures = &claims.units["u-py"].failures;
    assert_eq!(failures.len(), MAX_FAILURES);
    assert!(failures[0].starts_with("parse_args: bad 界"));
    assert!(failures[0].len() <= 512);
    assert!(!failures[0].chars().any(char::is_control));
    assert_eq!(claims.notes, vec!["note"; MAX_NOTES]);
}

#[test]
fn brief_texts_skip_unsafe_and_oversized_files() {
    let fixture = Fixture::new();
    let root = fixture.tree.path();
    write(
        root,
        "large.md",
        &vec![b'x'; MAX_CLAIM_TEXT_BYTES as usize + 1],
    );
    write(root, "invalid.md", b"\xff");
    write(fixture.work.path(), "outside.md", b"outside");
    symlink(fixture.work.path().join("outside.md"), root.join("link.md")).unwrap();
    symlink(fixture.work.path(), root.join("linked-dir")).unwrap();

    let mut units = fixture.alpha.unit_record.units.clone();
    for path in [
        "missing.md",
        "large.md",
        "invalid.md",
        "link.md",
        "linked-dir/outside.md",
        "../outside.md",
        "./doc/briefs/u-py.md",
    ] {
        units.push(unit("extra", "", "", path));
    }
    let texts = read_claim_texts(fixture.work.path(), root, &units).unwrap();
    let actual: BTreeMap<_, _> = texts
        .iter()
        .map(|text| (text.source.as_str(), text.text.as_str()))
        .collect();
    assert_eq!(texts.len(), 4);
    assert_eq!(
        actual,
        BTreeMap::from([
            (RUST_BRIEF, "load_store"),
            (PY_BRIEF, "parse_args"),
            ("large.md", ""),
            ("invalid.md", ""),
        ])
    );
}

#[test]
fn the_texts_cover_the_plan_and_every_brief() {
    let fixture = Fixture::new();
    let root = fixture.tree.path();
    let plan = "doc/plans/IN_PROGRESS-PLAN-x.md";
    let python = "doc/plans/briefs/x/u-py.md";
    let rust = "doc/plans/briefs/x/u-rust.md";
    let other = "doc/plans/briefs/x/u-app.md";
    let json = "doc/plans/briefs/x/fixtures/orders.json";
    let config = format!("[plan]\nsource_path = {plan:?}\n");
    write(fixture.work.path(), "config.toml", config.as_bytes());
    write(root, plan, b"# Plan x");
    write(root, python, b"parse_args");
    write(root, rust, b"load_store");
    write(root, other, b"main");
    write(root, json, b"\xff");

    let texts =
        read_claim_texts(fixture.work.path(), root, &fixture.alpha.unit_record.units).unwrap();
    let actual: BTreeMap<_, _> = texts
        .iter()
        .map(|text| (text.source.as_str(), text.text.as_str()))
        .collect();
    assert_eq!(
        actual,
        BTreeMap::from([
            (plan, "# Plan x"),
            (python, "parse_args"),
            (rust, "load_store"),
            (other, "main"),
            (json, ""),
        ])
    );
}

fn uncovered_consumers(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    _: &[String],
) -> Result<ConsumerReport> {
    assert_eq!(only_stage, Some("alpha"));
    let warnings = tree
        .tracked_files()?
        .into_iter()
        .filter(|file| {
            !plan
                .iter()
                .flat_map(|stage| stage.units)
                .any(|unit| unit.owns.contains(file))
        })
        .map(|file| warning("u-py", &format!("unowned consumer {file}")))
        .collect();
    Ok(ConsumerReport {
        warnings,
        notes: Vec::new(),
    })
}

#[test]
fn a_consumer_another_stage_owns_holds_nothing() {
    let fixture = Fixture::new();
    let record = fixture.check_consumer_on_disk();
    assert_unit(&record, "u-rust", ClaimState::Resolved, &[]);
    assert_unit(&record, "u-py", ClaimState::Resolved, &[]);
    let beta_path = find_stage_file(&fixture.work.path().join("stages"), "beta")
        .unwrap()
        .unwrap();
    fs::remove_file(beta_path).unwrap();
    assert!(fixture.check_consumer_on_disk().is_held("u-py"));
}

#[test]
fn an_amended_owner_of_another_stage_is_read() {
    let mut fixture = Fixture::new();
    let beta_path = find_stage_file(&fixture.work.path().join("stages"), "beta")
        .unwrap()
        .unwrap();
    fs::remove_file(beta_path).unwrap();
    fixture.beta.unit_record.units[0].owns.clear();
    save_stage(&fixture.beta, fixture.work.path()).unwrap();
    assert!(fixture.check_consumer_on_disk().is_held("u-py"));

    let mut record = all_unchecked(
        &fixture.beta,
        &fixture.beta.unit_record.units,
        &anyhow!("index unavailable"),
    );
    let entry = record.units.get_mut("u-app").unwrap();
    entry.state = ClaimState::Resolved;
    entry.failures.clear();
    entry.amended = Some(AmendedClaims {
        owns: vec![APP.into()],
        creates: Vec::new(),
        changes: vec!["main".into()],
    });
    unit_claims::save(fixture.work.path(), &record).unwrap();
    let plan = read_plan_context(fixture.work.path()).unwrap();
    let beta = plan.stages.iter().find(|stage| stage.id == "beta").unwrap();
    assert_eq!(beta.unit_record.units[0].owns, [APP]);
    assert_unit(
        &fixture.check_consumer_on_disk(),
        "u-py",
        ClaimState::Resolved,
        &[],
    );
}

#[test]
fn owns_are_mapped_to_the_repository_root() {
    let fixture = Fixture::new();
    let mut stage = Stage::new("web".to_string(), None);
    stage.working_dir = Some("web".into());
    stage.unit_record.units = vec![unit(
        "u-web",
        "src/lib/store.ts",
        "storeItem",
        "doc/briefs/u-web.md",
    )];
    let claims = check_units(
        &FakeTree::default(),
        &fixture.plan(),
        &stage,
        &stage.unit_record.units,
        &[],
        CheckFns {
            resolve: |_, plan, only_stage, _| {
                let stage = plan
                    .iter()
                    .find(|stage| Some(stage.stage_id) == only_stage)
                    .unwrap();
                assert_eq!(stage.units[0].owns, ["web/src/lib/store.ts"]);
                Ok(Vec::new())
            },
            ..EMPTY
        },
    );
    assert_unit(&claims, "u-web", ClaimState::Resolved, &[]);
}

#[test]
fn a_failure_that_does_not_name_its_claim_is_prefixed_with_it() {
    let fx = Fixture::new();
    let check = CheckFns {
        resolve: |_, _, _, _| {
            Ok(vec![failure(
                "u-py",
                "src/store/gone.py",
                "does not exist at the base and no unit owns it",
            )])
        },
        ..EMPTY
    };
    assert_unit(
        &fx.check(check),
        "u-py",
        ClaimState::Held,
        &["src/store/gone.py: does not exist at the base and no unit owns it"],
    );
}

/// Echo every path of the inputs that still starts with `./`.
fn dotted_paths(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let mut found = Vec::new();
    for stage in plan {
        let briefs = stage.units.iter().map(|unit| &unit.brief);
        let waived = stage.waive.iter().map(|waived| &waived.path);
        for path in briefs.chain(waived).chain(stage.exempt_paths) {
            if path.starts_with("./") {
                found.push(failure("u-py", path, "kept its dot"));
            }
        }
    }
    Ok(found)
}

#[test]
fn briefs_waived_paths_and_regenerated_globs_are_normalized() {
    let mut fx = Fixture::new();
    fx.alpha.unit_record.units[1].brief = format!("./{PY_BRIEF}");
    fx.alpha.unit_record.waive = vec![crate::models::stage::WaivedPath {
        path: "./docs/changelog.md".into(),
        reason: "history".into(),
    }];
    let mut plan = fx.plan();
    plan.regenerated = vec!["./gen/**".into()];
    let record = check_units(
        &FakeTree::default(),
        &plan,
        &fx.alpha,
        &fx.alpha.unit_record.units,
        &[],
        CheckFns {
            resolve: dotted_paths,
            ..EMPTY
        },
    );
    assert_unit(&record, "u-py", ClaimState::Resolved, &[]);
    assert_eq!(record.units["u-py"].brief, PY_BRIEF);
}

fn many_long_failures(
    _: &dyn TreeView,
    plan: &[StageUnits<'_>],
    _: Option<&str>,
    _: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let units = plan.iter().flat_map(|stage| stage.units);
    Ok(units
        .flat_map(|unit| (0..20).map(|_| failure(&unit.id, "x", &"x".repeat(512))))
        .collect())
}

#[test]
fn a_record_over_the_size_cap_still_holds_its_units() {
    let mut fx = Fixture::new();
    fx.alpha.unit_record.units = (0..200)
        .map(|i| unit(&format!("u-{i}"), "src/a.rs", "a", RUST_BRIEF))
        .collect();

    let check = CheckFns {
        resolve: many_long_failures,
        ..EMPTY
    };
    fx.run(check, TIMEOUT);

    let record = fx.record();
    assert_eq!(record.units.len(), 200);
    assert!(record.units.values().all(|u| u.state == ClaimState::Held));
    assert!(record.units.values().all(|u| u.failures.len() == 1));
}
