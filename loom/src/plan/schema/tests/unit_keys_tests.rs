use crate::plan::schema::{
    Lane, LoomConfig, LoomMetadata, RegeneratedPath, StageDefinition, WaivedPath,
};
use crate::yaml;

#[test]
fn a_stage_definition_reads_units_and_waive() {
    let stage: StageDefinition = yaml::from_str(
        r"
id: store
name: Store
working_dir: .
units:
  - id: store-load
    owns: [src/store/**, tests/store/test_*.py]
    brief: doc/plans/briefs/store/load.md
    lane: haiku
  - id: store-check
    owns: [tests/store/fixtures/**]
    brief: doc/plans/briefs/store/check.md
    after: [store-load]
    lane: codex terra
waive:
  - path: docs/changelog.md
    reason: historical reference
",
    )
    .unwrap();
    assert_eq!(stage.units.len(), 2);
    assert_eq!(
        stage.units[0].owns,
        ["src/store/**", "tests/store/test_*.py"]
    );
    assert_eq!(stage.units[1].after, ["store-load"]);
    assert_eq!(stage.units[1].lane, Lane::CodexTerra);
    assert_eq!(
        stage.waive,
        [WaivedPath {
            path: "docs/changelog.md".into(),
            reason: "historical reference".into(),
        }]
    );
}

#[test]
fn a_loom_config_reads_regenerated() {
    let config: LoomConfig = yaml::from_str(
        r"
version: 2
regenerated:
  - paths: [web/dist/**]
    command: bun run build
    working_dir: web
  - paths: [uv.lock]
    command: uv lock
    working_dir: .
stages: []
",
    )
    .unwrap();
    assert_eq!(
        config.regenerated,
        [
            RegeneratedPath {
                paths: vec!["web/dist/**".into()],
                command: "bun run build".into(),
                working_dir: "web".into(),
            },
            RegeneratedPath {
                paths: vec!["uv.lock".into()],
                command: "uv lock".into(),
                working_dir: ".".into(),
            },
        ]
    );
}

#[test]
fn a_plan_without_the_keys_serialises_as_before() {
    let stage_yaml = yaml::to_string(&StageDefinition::default()).unwrap();
    let config = LoomConfig {
        version: 2,
        ..Default::default()
    };
    let config_yaml = yaml::to_string(&config).unwrap();
    for (document, keys) in [
        (&stage_yaml, &["units:", "waive:"][..]),
        (&config_yaml, &["regenerated:"][..]),
    ] {
        for &key in keys {
            assert!(
                !document.lines().any(|line| line.starts_with(key)),
                "{document}"
            );
        }
    }
    let stage: StageDefinition = yaml::from_str(&stage_yaml).unwrap();
    assert!(stage.units.is_empty());
    assert!(stage.waive.is_empty());
    assert!(yaml::from_str::<LoomConfig>(&config_yaml)
        .unwrap()
        .regenerated
        .is_empty());
}

#[test]
fn the_keys_parse_for_a_python_and_a_typescript_stage() {
    let plan: LoomMetadata = yaml::from_str(
        r"
loom:
  version: 2
  stages:
    - id: store-python
      name: Python store
      working_dir: .
      units:
        - id: python-load
          owns: [src/store/load.py, tests/store/test_load.py]
          brief: doc/plans/briefs/store/python.md
          lane: haiku
          check: [pytest tests/store/test_load.py]
    - id: store-typescript
      name: TypeScript store
      working_dir: .
      units:
        - id: typescript-load
          owns: [web/src/lib/store.ts]
          brief: doc/plans/briefs/store/typescript.md
          lane: agy helium
          check: [bunx vitest run web/src/lib/store.test.ts]
",
    )
    .unwrap();
    let [python, typescript] = plan.loom.stages.as_slice() else {
        panic!("expected exactly two stages");
    };
    assert_eq!(
        python.units[0].owns,
        ["src/store/load.py", "tests/store/test_load.py"]
    );
    assert_eq!(
        python.units[0].check[0].command(),
        "pytest tests/store/test_load.py"
    );
    assert_eq!(typescript.units[0].owns, ["web/src/lib/store.ts"]);
    assert_eq!(
        typescript.units[0].check[0].command(),
        "bunx vitest run web/src/lib/store.test.ts"
    );
}
