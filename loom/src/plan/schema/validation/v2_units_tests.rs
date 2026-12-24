//! Unit tests for version 2 unit validation (`v2_units`) and lane-fact warnings (`v2_units_warn`).

use super::super::v2_units_warn::lane_fact_warnings;
use super::super::validate;
use crate::plan::parser::parse_metadata;
use crate::plan::schema::types::{
    Implementer, Implementers, Lane, LoomMetadata, RiskClass, StageDefinition, UnitFacts, UnitSpec,
    ValidationError, WaivedPath,
};
use crate::plan::schema::types_v2::RegeneratedPath;

#[derive(Clone, Copy)]
enum Flavour {
    Python,
    TypeScript,
    Rust,
}

const ALL_FLAVOURS: [Flavour; 3] = [Flavour::Python, Flavour::TypeScript, Flavour::Rust];

impl Flavour {
    fn yaml(self) -> &'static str {
        match self {
            Self::Python => PYTHON_FIXTURE,
            Self::TypeScript => TYPESCRIPT_FIXTURE,
            Self::Rust => RUST_FIXTURE,
        }
    }

    fn owned_file(self) -> &'static str {
        match self {
            Self::Python => "src/store/a.py",
            Self::TypeScript => "web/src/store/a.ts",
            Self::Rust => "loom/src/store/a.rs",
        }
    }

    fn second_file(self) -> &'static str {
        match self {
            Self::Python => "src/store/b.py",
            Self::TypeScript => "web/src/store/b.ts",
            Self::Rust => "loom/src/store/b.rs",
        }
    }

    fn dir_glob(self) -> &'static str {
        match self {
            Self::Python => "src/store/**",
            Self::TypeScript => "web/src/store/**",
            Self::Rust => "loom/src/store/**",
        }
    }

    fn outside_file(self) -> &'static str {
        match self {
            Self::Python => "src/other/x.py",
            Self::TypeScript => "api/src/other.ts",
            Self::Rust => "loom/src/other/x.rs",
        }
    }

    fn near_miss_file(self) -> &'static str {
        match self {
            Self::Python => "src/store/schema.sql",
            Self::TypeScript => "web/src/store/style.css",
            Self::Rust => "loom/src/storefront/a.rs",
        }
    }
}

const PYTHON_FIXTURE: &str = r#"
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge"
      summary: "Bootstrap knowledge."
      stage_type: knowledge
      working_dir: "."
      acceptance: ["loom knowledge check --strict"]
    - id: store
      name: "Store"
      summary: "Implement the store."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      files: ["src/store/*.py", "tests/**/test_*.py"]
      contracts:
        - id: store-loads
          file: "tests/contracts/test_store.py"
          test: "test_loads"
          runner: pytest
          scenario: "store loads a saved record"
          rejects: "a loader that drops fields"
      acceptance: ["pytest tests/store/test_load.py"]
      units:
        - id: w1-store
          owns: ["src/store/a.py"]
          brief: "doc/plans/briefs/store/w1-store.md"
          lane: "haiku"
          check: ["pytest tests/store/test_load.py"]
    - id: integration-verify
      name: "Integration Verify"
      summary: "Verify the suite."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["store"]
      acceptance: ["pytest"]
"#;

const TYPESCRIPT_FIXTURE: &str = r#"
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge"
      summary: "Bootstrap knowledge."
      stage_type: knowledge
      working_dir: "."
      acceptance: ["loom knowledge check --strict"]
    - id: store
      name: "Store"
      summary: "Implement the store."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      files: ["web/src/**/*.ts"]
      contracts:
        - id: store-loads
          file: "web/contracts/store.test.ts"
          test: "loads a saved record"
          runner: bun-test
          scenario: "store loads a saved record"
          rejects: "a loader that drops fields"
      acceptance: ["bun test web/src"]
      units:
        - id: w1-store
          owns: ["web/src/store/a.ts"]
          brief: "doc/plans/briefs/store/w1-store.md"
          lane: "haiku"
          check: ["bun test web/src"]
    - id: integration-verify
      name: "Integration Verify"
      summary: "Verify the suite."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["store"]
      acceptance: ["bun test"]
"#;

const RUST_FIXTURE: &str = r#"
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Knowledge"
      summary: "Bootstrap knowledge."
      stage_type: knowledge
      working_dir: "."
      acceptance: ["loom knowledge check --strict"]
    - id: store
      name: "Store"
      summary: "Implement the store."
      stage_type: standard
      working_dir: "."
      dependencies: ["knowledge-bootstrap"]
      files: ["loom/src/store/**", "loom/tests/store.rs"]
      contracts:
        - id: store-loads
          file: "loom/tests/store_contracts.rs"
          test: "store_loads"
          runner: cargo-test
          scenario: "store loads a saved record"
          rejects: "a loader that drops fields"
      acceptance: ["cargo test --test store"]
      units:
        - id: w1-store
          owns: ["loom/src/store/a.rs"]
          brief: "doc/plans/briefs/store/w1-store.md"
          lane: "haiku"
          check: ["cargo test --test store"]
    - id: integration-verify
      name: "Integration Verify"
      summary: "Verify the suite."
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["store"]
      acceptance: ["cargo test"]
"#;

fn plan_with(flavour: Flavour, edit: impl Fn(&mut LoomMetadata)) -> LoomMetadata {
    let mut metadata = parse_metadata(flavour.yaml()).expect("fixture YAML parses");
    edit(&mut metadata);
    metadata
}

fn errors_of(metadata: &LoomMetadata) -> Vec<ValidationError> {
    validate(metadata).err().unwrap_or_default()
}

fn make_unit(id: &str, owns: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: owns.iter().map(|s| s.to_string()).collect(),
        creates: Vec::new(),
        changes: Vec::new(),
        brief: format!("doc/plans/briefs/store/{id}.md"),
        after: Vec::new(),
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

fn clone_standard_stage(plan: &LoomMetadata, new_id: &str, unit_id: &str) -> StageDefinition {
    let mut stage = plan.loom.stages[1].clone();
    stage.id = new_id.to_string();
    stage.name = format!("Stage {new_id}");
    stage.units[0].id = unit_id.to_string();
    stage
}

fn push_extra_stage(plan: &mut LoomMetadata, stage: StageDefinition) {
    let new_id = stage.id.clone();
    let insert_at = plan.loom.stages.len() - 1;
    plan.loom.stages.insert(insert_at, stage);
    plan.loom
        .stages
        .last_mut()
        .unwrap()
        .dependencies
        .push(new_id);
}

#[test]
fn a_standard_stage_without_units_is_an_error() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            m.loom.stages[1].units.clear();
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].stage_id.as_deref(), Some("store"));
        assert!(
            errors[0].message.contains("at least one unit"),
            "{errors:?}"
        );

        let clean = plan_with(flavour, |_| {});
        assert!(errors_of(&clean).is_empty(), "{:?}", errors_of(&clean));
    }
}

#[test]
fn the_first_stage_without_units_names_the_conversion() {
    for flavour in ALL_FLAVOURS {
        let unedited = plan_with(flavour, |_| {});
        assert!(errors_of(&unedited)
            .iter()
            .all(|e| !e.message.contains("/loom-plan-writer")));

        let plan = plan_with(flavour, |m| {
            let mut second = clone_standard_stage(m, "export", "w2-export");
            second.files = vec!["docs/export.md".to_string()];
            second.units.clear();
            m.loom.stages[1].units.clear();
            push_extra_stage(m, second);
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors
            .iter()
            .all(|e| e.message.contains("at least one unit")));

        let hinted: Vec<&ValidationError> = errors
            .iter()
            .filter(|e| e.message.contains("/loom-plan-writer"))
            .collect();
        assert_eq!(hinted.len(), 1, "{errors:?}");
        assert_eq!(hinted[0].stage_id.as_deref(), Some("store"));
        assert!(hinted[0]
            .message
            .contains("references/converting-worker-tables.md"));
        assert!(hinted[0].message.contains("loom install-assets"));
    }
}

#[test]
fn owns_outside_files_is_an_error() {
    for flavour in ALL_FLAVOURS {
        for bad in [flavour.outside_file(), flavour.near_miss_file()] {
            let plan = plan_with(flavour, |m| {
                m.loom.stages[1].units[0].owns = vec![bad.to_string()];
            });
            let errors = errors_of(&plan);
            assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
            assert!(
                errors[0].message.contains("outside the stage's files"),
                "{errors:?}"
            );
        }

        let ok = plan_with(flavour, |m| {
            m.loom.stages[1].units[0].owns = vec![flavour.owned_file().to_string()];
        });
        assert!(errors_of(&ok).is_empty(), "{:?}", errors_of(&ok));

        // A `..` component must not slip past a glob that would match the raw text.
        let dir = flavour.dir_glob().trim_end_matches("/**");
        let ext = flavour.owned_file().rsplit('.').next().unwrap();
        for (files, bad) in [
            ("**".to_string(), format!("../escape.{ext}")),
            (
                flavour.dir_glob().to_string(),
                format!("{dir}/../build.{ext}"),
            ),
        ] {
            let plan = plan_with(flavour, |m| {
                m.loom.stages[1].files = vec![files.clone()];
                m.loom.stages[1].units[0].owns = vec![bad.clone()];
            });
            let errors = errors_of(&plan);
            assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
            assert!(
                errors[0].message.contains("outside the stage's files"),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn a_backticked_owns_entry_is_not_read_as_the_bare_path() {
    for flavour in ALL_FLAVOURS {
        let quoted = format!("`{}`", flavour.owned_file());
        let shared = plan_with(flavour, |m| {
            m.loom.stages[1]
                .units
                .push(make_unit("w2-quoted", &[&quoted]));
        });
        let errors = errors_of(&shared);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0]
                .message
                .contains(&format!("'{quoted}', which is outside")),
            "{errors:?}"
        );

        let generated = plan_with(flavour, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].files.push("web/dist/app.js".to_string());
            m.loom.stages[1].units[0]
                .owns
                .push("`web/dist/app.js`".to_string());
        });
        let errors = errors_of(&generated);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("outside the stage's files"),
            "{errors:?}"
        );
    }
}

#[test]
fn padding_around_an_owns_entry_does_not_hide_an_overlap_or_a_regenerated_path() {
    for flavour in ALL_FLAVOURS {
        let padded = format!("  {}  ", flavour.owned_file());
        let shared = plan_with(flavour, |m| {
            m.loom.stages[1]
                .units
                .push(make_unit("w2-padded", &[&padded]));
        });
        let errors = errors_of(&shared);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("overlaps"), "{errors:?}");

        let generated = plan_with(flavour, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].files.push("web/dist/app.js".to_string());
            m.loom.stages[1].units[0]
                .owns
                .push("  web/dist/app.js  ".to_string());
        });
        let errors = errors_of(&generated);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("regenerated"), "{errors:?}");
    }
}

#[test]
fn a_brief_must_be_a_relative_path_inside_the_repository() {
    for flavour in ALL_FLAVOURS {
        for bad in ["", "   ", "/etc/passwd", "../outside.md"] {
            let plan = plan_with(flavour, |m| {
                m.loom.stages[1].units[0].brief = bad.to_string();
            });
            let errors = errors_of(&plan);
            assert_eq!(errors.len(), 1, "{bad:?}: {errors:?}");
            assert!(
                errors[0]
                    .message
                    .contains("must be a relative path inside the repository"),
                "{errors:?}"
            );
        }

        let ok = plan_with(flavour, |m| {
            m.loom.stages[1].units[0].brief = "nonexistent/dir/brief.md".to_string();
        });
        assert!(errors_of(&ok).is_empty(), "{:?}", errors_of(&ok));
    }
}

#[test]
fn two_units_of_one_stage_owning_one_path_is_an_error() {
    for flavour in ALL_FLAVOURS {
        let same_path = plan_with(flavour, |m| {
            let u2 = make_unit("w2-dup", &[flavour.owned_file()]);
            m.loom.stages[1].units.push(u2);
        });
        let errors = errors_of(&same_path);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("of the same stage"),
            "{errors:?}"
        );

        let glob_and_file = plan_with(flavour, |m| {
            m.loom.stages[1].files = vec![flavour.dir_glob().to_string()];
            m.loom.stages[1].units[0].owns = vec![flavour.dir_glob().to_string()];
            m.loom.stages[1]
                .units
                .push(make_unit("w2-child", &[flavour.owned_file()]));
        });
        let errors = errors_of(&glob_and_file);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].message.contains("of the same stage"),
            "{errors:?}"
        );
    }
}

#[test]
fn units_ordered_through_after_may_share_a_path() {
    for flavour in ALL_FLAVOURS {
        let direct = plan_with(flavour, |m| {
            let mut u2 = make_unit("w2-next", &[flavour.owned_file()]);
            u2.after = vec!["w1-store".to_string()];
            m.loom.stages[1].units.push(u2);
        });
        assert!(errors_of(&direct).is_empty(), "{:?}", errors_of(&direct));

        let transitive = plan_with(flavour, |m| {
            let mut mid = make_unit("w2-mid", &[flavour.second_file()]);
            mid.after = vec!["w1-store".to_string()];
            let mut last = make_unit("w3-last", &[flavour.owned_file()]);
            last.after = vec!["w2-mid".to_string()];
            m.loom.stages[1].units.extend([mid, last]);
        });
        assert!(
            errors_of(&transitive).is_empty(),
            "{:?}",
            errors_of(&transitive)
        );

        let unordered = plan_with(flavour, |m| {
            let u2 = make_unit("w2-free", &[flavour.owned_file()]);
            m.loom.stages[1].units.push(u2);
        });
        let errors = errors_of(&unordered);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0]
                .message
                .contains("neither unit waits for the other"),
            "{errors:?}"
        );
    }
}

#[test]
fn sibling_stages_owning_one_path_is_an_error() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            let sibling = clone_standard_stage(m, "sibling", "w2-sibling");
            push_extra_stage(m, sibling);
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].stage_id.as_deref(), Some("sibling"));
        assert!(
            errors[0]
                .message
                .contains("neither stage depends on the other"),
            "{errors:?}"
        );
    }
}

#[test]
fn a_skeleton_unit_and_a_later_stage_unit_may_own_one_path() {
    for flavour in ALL_FLAVOURS {
        let direct = plan_with(flavour, |m| {
            let mut later = clone_standard_stage(m, "later", "w2-later");
            later.dependencies = vec!["store".to_string()];
            push_extra_stage(m, later);
        });
        assert!(errors_of(&direct).is_empty(), "{:?}", errors_of(&direct));

        let transitive = plan_with(flavour, |m| {
            let mut mid = clone_standard_stage(m, "middle", "w2-middle");
            mid.dependencies = vec!["store".to_string()];
            mid.units[0].owns = vec![flavour.second_file().to_string()];
            let mut later = clone_standard_stage(m, "later", "w3-later");
            later.dependencies = vec!["middle".to_string()];
            push_extra_stage(m, mid);
            push_extra_stage(m, later);
        });
        assert!(
            errors_of(&transitive).is_empty(),
            "{:?}",
            errors_of(&transitive)
        );
    }
}

#[test]
fn after_cycle_and_unknown_after_are_errors() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            let mut downstream = make_unit("w0-downstream", &[]);
            downstream.after = vec!["w1-store".to_string()];
            let mut u1 = make_unit("w1-store", &[flavour.owned_file()]);
            u1.after = vec![
                "w2-cycle".to_string(),
                "w1-store".to_string(),
                "w9-missing".to_string(),
            ];
            let mut u2 = make_unit("w2-cycle", &[flavour.second_file()]);
            u2.after = vec!["w1-store".to_string()];
            m.loom.stages[1].units = vec![downstream, u1, u2];
        });
        let msgs: Vec<String> = errors_of(&plan).into_iter().map(|e| e.message).collect();
        assert_eq!(msgs.len(), 3, "{msgs:?}");
        assert!(msgs
            .iter()
            .any(|m| m == "unit 'w1-store' lists itself in after"));
        assert!(msgs
            .iter()
            .any(|m| m == "unit 'w1-store' after entry 'w9-missing' names no unit of this stage"));
        assert!(msgs
            .iter()
            .any(|m| m == "units 'w1-store' and 'w2-cycle' form an after cycle"));
    }
}

#[test]
fn unit_ids_must_be_well_formed_and_unique_in_the_plan() {
    for flavour in ALL_FLAVOURS {
        for bad in ["Upper", "a_b"] {
            let plan = plan_with(flavour, |m| {
                m.loom.stages[1].units[0].id = bad.to_string();
            });
            let errors = errors_of(&plan);
            assert_eq!(errors.len(), 1, "{bad}: {errors:?}");
            assert!(errors[0]
                .message
                .contains("must match ^[a-z0-9][a-z0-9-]*$"));
        }

        let exact_64 = "a".repeat(64);
        let ok = plan_with(flavour, |m| m.loom.stages[1].units[0].id = exact_64.clone());
        assert!(errors_of(&ok).is_empty(), "{:?}", errors_of(&ok));

        let too_long = "a".repeat(65);
        let long_plan = plan_with(flavour, |m| m.loom.stages[1].units[0].id = too_long.clone());
        let errors = errors_of(&long_plan);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("is longer than 64 bytes"));
        assert!(!errors[0].message.contains(&too_long));

        let dup = plan_with(flavour, |m| {
            let mut second = clone_standard_stage(m, "second", "w1-store");
            second.dependencies = vec!["store".to_string()];
            push_extra_stage(m, second);
        });
        let errors = errors_of(&dup);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].stage_id.as_deref(), Some("second"));
        assert!(errors[0].message.contains("is also used by stage 'store'"));
    }
}

#[test]
fn a_unit_effort_must_be_one_its_lane_accepts() {
    for (lane, good, bad) in [
        (Lane::Opus, "max", "none"),
        (Lane::CodexAstra, "xhigh", "max"),
        (Lane::AgyCarbon, "high", "xhigh"),
    ] {
        let with = |effort: &str| {
            plan_with(Flavour::Python, |m| {
                m.loom.stages[1].implementers = Implementers::new(vec![lane.provider()]);
                m.loom.stages[1].units[0].lane = lane;
                m.loom.stages[1].units[0].effort = Some(effort.to_string());
            })
        };
        assert!(errors_of(&with(good)).is_empty(), "{lane:?} {good}");
        let errors = errors_of(&with(bad));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("accepts"), "{errors:?}");
    }
}

#[test]
fn lane_provider_must_be_in_implementers() {
    for flavour in ALL_FLAVOURS {
        let codex_blocked = plan_with(flavour, |m| {
            m.loom.stages[1].implementers = Implementers::new(vec![Implementer::Claude]);
            m.loom.stages[1].units[0].lane = Lane::CodexAstra;
        });
        let errors = errors_of(&codex_blocked);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("runs on provider codex"));

        let codex_ok = plan_with(flavour, |m| {
            m.loom.stages[1].implementers =
                Implementers::new(vec![Implementer::Claude, Implementer::Codex]);
            m.loom.stages[1].units[0].lane = Lane::CodexAstra;
        });
        assert!(
            errors_of(&codex_ok).is_empty(),
            "{:?}",
            errors_of(&codex_ok)
        );

        let agy_blocked = plan_with(flavour, |m| {
            m.loom.stages[1].implementers = Implementers::new(vec![Implementer::Claude]);
            m.loom.stages[1].units[0].lane = Lane::AgyHelium;
        });
        let errors = errors_of(&agy_blocked);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("runs on provider agy"));
    }
}

fn web_regenerated() -> RegeneratedPath {
    RegeneratedPath {
        paths: vec!["web/dist/**".to_string()],
        command: "bun run build".to_string(),
        working_dir: "web".to_string(),
    }
}

#[test]
fn regenerated_path_in_owns_is_an_error() {
    for flavour in ALL_FLAVOURS {
        let owned = plan_with(flavour, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].files.push("web/dist/app.js".to_string());
            m.loom.stages[1].units[0]
                .owns
                .push("web/dist/app.js".to_string());
        });
        let errors = errors_of(&owned);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains("'w1-store'"), "{errors:?}");

        let files_only = plan_with(flavour, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].files.push("web/dist/app.js".to_string());
        });
        assert!(errors_of(&files_only).is_empty());

        let from_pkg = plan_with(flavour, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].working_dir = "web".to_string();
            m.loom.stages[1].files = vec!["dist/app.js".to_string()];
            m.loom.stages[1].units[0].owns = vec!["dist/app.js".to_string()];
        });
        assert_eq!(errors_of(&from_pkg).len(), 1, "{:?}", errors_of(&from_pkg));

        let no_regen = plan_with(flavour, |m| {
            m.loom.stages[1].files.push("web/dist/app.js".to_string());
            m.loom.stages[1].units[0]
                .owns
                .push("web/dist/app.js".to_string());
        });
        assert!(errors_of(&no_regen).is_empty());
    }
}

#[test]
fn stages_of_two_packages_may_own_the_same_relative_path() {
    for flavour in ALL_FLAVOURS {
        let separate_pkgs = plan_with(flavour, |m| {
            m.loom.stages[1].working_dir = "web".to_string();
            m.loom.stages[1].files = vec!["src/app.ts".to_string()];
            m.loom.stages[1].units[0].owns = vec!["src/app.ts".to_string()];
            let mut api = clone_standard_stage(m, "api", "w2-api");
            api.working_dir = "api".to_string();
            push_extra_stage(m, api);
        });
        assert!(
            errors_of(&separate_pkgs).is_empty(),
            "{:?}",
            errors_of(&separate_pkgs)
        );

        let same_pkg = plan_with(flavour, |m| {
            m.loom.stages[1].working_dir = "web".to_string();
            m.loom.stages[1].files = vec!["src/app.ts".to_string()];
            m.loom.stages[1].units[0].owns = vec!["src/app.ts".to_string()];
            let second = clone_standard_stage(m, "web-two", "w2-web");
            push_extra_stage(m, second);
        });
        let errors = errors_of(&same_pkg);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0]
            .message
            .contains("neither stage depends on the other"));
    }
}

#[test]
fn regenerated_entries_are_checked() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            m.loom.regenerated = vec![
                RegeneratedPath {
                    paths: Vec::new(),
                    command: "   ".to_string(),
                    working_dir: ".".to_string(),
                },
                RegeneratedPath {
                    paths: vec![" ".to_string(), "/abs/out.js".to_string()],
                    command: "make".to_string(),
                    working_dir: ".".to_string(),
                },
            ];
        });
        let errors = errors_of(&plan);
        assert!(errors.iter().all(|e| e.stage_id.is_none()), "{errors:?}");
        let msgs: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(
            msgs,
            [
                "regenerated entry #1 has no paths",
                "regenerated entry #1 has a blank command",
                "regenerated entry #2 path ' ' is blank",
                "regenerated entry #2 path '/abs/out.js' must be a relative path",
            ]
        );
    }
}

#[test]
fn waive_entries_need_a_path_and_a_reason() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            m.loom.stages[1].waive = vec![
                WaivedPath {
                    path: "  ".to_string(),
                    reason: "ok".to_string(),
                },
                WaivedPath {
                    path: "docs/old.md".to_string(),
                    reason: " ".to_string(),
                },
            ];
        });
        let errors = errors_of(&plan);
        let msgs: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
        assert_eq!(
            msgs,
            [
                "waive entry #1 has a blank path",
                "waive entry 'docs/old.md' has a blank reason",
            ]
        );
    }
}

#[test]
fn v1_plan_with_units_waive_regenerated_is_an_error() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            m.loom.version = 1;
            m.loom.regenerated = vec![web_regenerated()];
            let stage = &mut m.loom.stages[1];
            stage.contracts.clear();
            stage.units[0].id = "Bad_Id".to_string();
            stage.units[0].owns = vec![flavour.outside_file().to_string()];
            stage.waive = vec![WaivedPath {
                path: String::new(),
                reason: String::new(),
            }];
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 3, "{errors:?}");
        assert_eq!(errors[0].stage_id, None);
        assert_eq!(errors[0].message, "`regenerated` requires `version: 2`");
        assert_eq!(errors[1].stage_id.as_deref(), Some("store"));
        assert_eq!(errors[1].message, "`units` requires `version: 2`");
        assert_eq!(errors[2].stage_id.as_deref(), Some("store"));
        assert_eq!(errors[2].message, "`waive` requires `version: 2`");
    }
}

#[test]
fn control_characters_are_stripped_from_messages() {
    for flavour in ALL_FLAVOURS {
        let plan = plan_with(flavour, |m| {
            let unit = &mut m.loom.stages[1].units[0];
            unit.id = "bad\x1b[31mid".to_string();
            unit.owns = vec!["\x1b[31moutside/file".to_string()];
            unit.brief = "/abs/\x1b[31mbrief.md".to_string();
        });
        let errors = errors_of(&plan);
        assert!(!errors.is_empty());
        for error in &errors {
            assert!(!error.message.contains('\x1b'), "{error:?}");
        }
    }
}

#[test]
fn control_characters_of_contract_and_harness_entries_are_stripped() {
    let plan = plan_with(Flavour::Python, |m| {
        let stage = &mut m.loom.stages[1];
        stage.harness = vec!["/\x1b[31ma".to_string(), "tests/\x1b**x".to_string()];
        let mut absolute = stage.contracts[0].clone();
        absolute.id = "bad\x1b[31mid".to_string();
        absolute.file = "/\x1b[31mtests/x.py".to_string();
        absolute.cwd = Some("../\x1b[31m".to_string());
        let mut elsewhere = stage.contracts[0].clone();
        elsewhere.file = "tests/\x1b[31mx.py".to_string();
        elsewhere.cwd = Some("other\x1b[31m".to_string());
        stage.contracts.extend([absolute, elsewhere]);
    });
    let errors = errors_of(&plan);
    assert!(errors.len() >= 6, "{errors:?}");
    for error in &errors {
        assert!(!error.message.contains('\x1b'), "{error:?}");
    }
}

fn lane_warnings_for(flavour: Flavour, lane: Lane, facts: UnitFacts, why: &str) -> Vec<String> {
    let plan = plan_with(flavour, |m| {
        let unit = &mut m.loom.stages[1].units[0];
        unit.lane = lane;
        unit.facts = facts;
        unit.why = why.to_string();
    });
    lane_fact_warnings(&plan.loom.stages)
}

#[test]
fn lane_fact_warnings_per_lane() {
    let default = UnitFacts::default();
    let mechanical = UnitFacts {
        mechanical: true,
        ..default
    };
    let cross = UnitFacts {
        risk: RiskClass::CrossModule,
        ..default
    };
    let unsettled_sec = UnitFacts {
        settled: false,
        risk: RiskClass::Security,
        ..default
    };

    for flavour in ALL_FLAVOURS {
        assert_eq!(
            lane_warnings_for(flavour, Lane::CodexLuna, default, "").len(),
            1
        );
        assert!(lane_warnings_for(flavour, Lane::CodexLuna, mechanical, "").is_empty());

        let astra = lane_warnings_for(flavour, Lane::CodexAstra, default, "");
        assert_eq!(astra.len(), 1, "{astra:?}");
        assert!(lane_warnings_for(flavour, Lane::CodexAstra, default, "hard algo").is_empty());

        let sonnet_one = lane_warnings_for(flavour, Lane::Sonnet, cross, "");
        assert_eq!(sonnet_one.len(), 1, "{sonnet_one:?}");
        assert!(sonnet_one[0].contains("above the floor lanes"));

        let sonnet_two = lane_warnings_for(flavour, Lane::Sonnet, default, "");
        assert_eq!(sonnet_two.len(), 2, "{sonnet_two:?}");
        assert!(sonnet_two[0].contains("above the floor lanes"));
        assert!(sonnet_two[1].contains("settled with risk none"));

        let opus_one = lane_warnings_for(flavour, Lane::Opus, default, "shared invariant");
        assert_eq!(opus_one.len(), 1, "{opus_one:?}");
        assert!(opus_one[0].contains("settled with risk none"));
        assert!(lane_warnings_for(flavour, Lane::Opus, cross, "shared invariant").is_empty());

        assert!(lane_warnings_for(flavour, Lane::Haiku, unsettled_sec, "").is_empty());
        assert!(lane_warnings_for(flavour, Lane::CodexTerra, default, "").is_empty());
        assert!(lane_warnings_for(flavour, Lane::AgyHelium, default, "").is_empty());
    }
}

#[test]
fn an_owns_entry_above_the_working_dir_is_inside_the_files_that_name_it() {
    for (working_dir, entry) in [("loom", "../web/x.json"), ("web", "../api/schema.py")] {
        for flavour in ALL_FLAVOURS {
            let plan = plan_with(flavour, |m| {
                m.loom.stages[1].working_dir = working_dir.to_string();
                m.loom.stages[1].files = vec![entry.to_string()];
                m.loom.stages[1].units[0].owns = vec![entry.to_string()];
            });
            assert!(errors_of(&plan).is_empty(), "{:?}", errors_of(&plan));
        }
    }
}

#[test]
fn an_owns_entry_leaving_the_repository_stays_outside() {
    for entry in ["../../x.json", "/abs/x.json"] {
        let plan = plan_with(Flavour::TypeScript, |m| {
            m.loom.stages[1].working_dir = "web".to_string();
            m.loom.stages[1].files = vec!["**".to_string(), entry.to_string()];
            m.loom.stages[1].units[0].owns = vec![entry.to_string()];
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 1, "{entry}: {errors:?}");
        assert!(errors[0].message.contains("outside the stage's files"));
    }
}

#[test]
fn units_may_own_different_files_of_a_dynamic_route_directory() {
    let plan = plan_with(Flavour::TypeScript, |m| {
        m.loom.stages[1].files = vec!["app/[id]/**".to_string(), "app/about/**".to_string()];
        m.loom.stages[1].units = vec![
            make_unit("w1-page", &["app/[id]/page.tsx"]),
            make_unit("w2-layout", &["app/[id]/layout.tsx"]),
            make_unit("w3-about", &["app/about/page.tsx"]),
        ];
    });
    assert!(errors_of(&plan).is_empty(), "{:?}", errors_of(&plan));
}

#[test]
fn a_regenerated_working_dir_and_glob_are_checked() {
    for (working_dir, path, problem) in [
        (
            "/abs",
            "web/dist/**",
            "working_dir '/abs' must be a relative path",
        ),
        (
            "web/../..",
            "web/dist/**",
            "working_dir 'web/../..' cannot contain a `..` component",
        ),
        (
            "web",
            "web/dist/**x",
            "path 'web/dist/**x' is not a valid glob",
        ),
        ("web", "web/[x", "path 'web/[x' is not a valid glob"),
    ] {
        let plan = plan_with(Flavour::Python, |m| {
            m.loom.regenerated = vec![RegeneratedPath {
                paths: vec![path.to_string()],
                command: "make gen".to_string(),
                working_dir: working_dir.to_string(),
            }];
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].message.contains(problem), "{errors:?}");
    }
}

#[test]
fn a_harness_entry_that_is_no_glob_is_an_error() {
    let plan = plan_with(Flavour::Python, |m| {
        m.loom.stages[1].harness = vec!["tests/**x".to_string(), "app/[id]/**".to_string()];
    });
    let errors = errors_of(&plan);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0]
            .message
            .contains("harness entry 'tests/**x' is not a valid glob"),
        "{errors:?}"
    );
}

#[test]
fn a_regenerated_directory_entry_in_owns_names_the_remedy() {
    for owned in ["web/dist", "web/dist/app.js"] {
        let plan = plan_with(Flavour::TypeScript, |m| {
            m.loom.regenerated = vec![web_regenerated()];
            m.loom.stages[1].files.push(owned.to_string());
            m.loom.stages[1].units[0].owns.push(owned.to_string());
        });
        let errors = errors_of(&plan);
        assert_eq!(errors.len(), 1, "{owned}: {errors:?}");
        let message = &errors[0].message;
        assert!(message.contains("regenerated path"), "{message}");
        assert!(
            message.contains("list it in the stage's `files:` and drop it from `owns`"),
            "{message}"
        );
    }
}

#[test]
fn a_unit_effort_that_queue_fill_would_drop_is_warned() {
    let open_design = UnitFacts {
        settled: false,
        risk: RiskClass::OpenDesign,
        ..UnitFacts::default()
    };
    let warnings = |lane: Lane, facts: UnitFacts| {
        let plan = plan_with(ALL_FLAVOURS[0], |m| {
            let unit = &mut m.loom.stages[1].units[0];
            (unit.lane, unit.facts) = (lane, facts);
            unit.why = "open design".to_string();
            unit.effort = Some("low".to_string());
        });
        let all = lane_fact_warnings(&plan.loom.stages);
        all.iter().filter(|w| w.contains("effort 'low'")).count()
    };
    assert_eq!(warnings(Lane::Sonnet, open_design), 1);
    assert_eq!(warnings(Lane::CodexLuna, UnitFacts::default()), 1);
    assert_eq!(warnings(Lane::Opus, open_design), 0);
    assert_eq!(warnings(Lane::Sonnet, UnitFacts::default()), 0);
}
