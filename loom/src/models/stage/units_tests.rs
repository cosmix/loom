use std::collections::HashSet;

use super::{AcceptanceCriterion, Implementer, Lane, RiskClass, UnitFacts, UnitSpec, WaivedPath};
use crate::yaml;

const MINIMAL_UNIT: &str = "id: store\nowns: []\nbrief: doc/plans/briefs/store.md\nlane: haiku\n";

#[test]
fn lane_strings_are_exactly_the_ten() {
    let distinct: HashSet<_> = Lane::ALL.into_iter().collect();
    assert_eq!(distinct.len(), 10);
    for lane in Lane::ALL {
        let serialized = yaml::to_string(&lane).unwrap();
        assert_eq!(serialized.trim(), lane.as_str());
        assert_eq!(yaml::from_str::<Lane>(lane.as_str()).unwrap(), lane);
    }
}

#[test]
fn an_unknown_lane_lists_the_ten() {
    for bad in [
        "opus-4",
        "Haiku",
        "codex-terra",
        "claude-haiku",
        "codex",
        "gpt-6.1-terra",
        "",
    ] {
        let input = MINIMAL_UNIT.replace("lane: haiku", &format!("lane: '{bad}'"));
        let message = yaml::from_str::<UnitSpec>(&input).unwrap_err().to_string();
        assert!(
            message.contains(&format!("unknown variant `{bad}`")),
            "{message}"
        );
        for lane in Lane::ALL {
            assert!(
                message.contains(&format!("`{}`", lane.as_str())),
                "{message}"
            );
        }
    }
}

#[test]
fn provider_and_floor_tables_are_whole() {
    let expected = [
        (Lane::Haiku, "haiku", Implementer::Claude, true),
        (Lane::Sonnet, "sonnet", Implementer::Claude, false),
        (Lane::Opus, "opus", Implementer::Claude, false),
        (Lane::CodexLuna, "codex luna", Implementer::Codex, true),
        (Lane::CodexTerra, "codex terra", Implementer::Codex, true),
        (Lane::CodexSol, "codex sol", Implementer::Codex, false),
        (Lane::CodexAstra, "codex astra", Implementer::Codex, false),
        (Lane::AgyHelium, "agy helium", Implementer::Agy, true),
        (Lane::AgyNeon, "agy neon", Implementer::Agy, false),
        (Lane::AgyCarbon, "agy carbon", Implementer::Agy, false),
    ];
    assert_eq!(Lane::ALL, expected.map(|(lane, _, _, _)| lane));
    for (lane, spelling, provider, floor) in expected {
        assert_eq!(lane.as_str(), spelling);
        assert_eq!(lane.provider(), provider, "{lane:?}");
        assert_eq!(lane.is_floor(), floor, "{lane:?}");
    }
}

#[test]
fn facts_default_to_settled_unmechanical_no_risk() {
    let expected = UnitFacts {
        settled: true,
        mechanical: false,
        risk: RiskClass::None,
    };
    assert_eq!(UnitFacts::default(), expected);
    assert_eq!(
        yaml::from_str::<UnitSpec>(MINIMAL_UNIT).unwrap().facts,
        expected
    );
}

#[test]
fn a_partial_facts_map_keeps_the_other_defaults() {
    let input = format!("{MINIMAL_UNIT}facts: {{mechanical: true}}\n");
    let unit: UnitSpec = yaml::from_str(&input).unwrap();
    assert_eq!(
        unit.facts,
        UnitFacts {
            settled: true,
            mechanical: true,
            risk: RiskClass::None,
        }
    );
    for (spelling, expected) in [
        ("cross-module", RiskClass::CrossModule),
        ("open-design", RiskClass::OpenDesign),
    ] {
        let facts: UnitFacts = yaml::from_str(&format!("risk: {spelling}")).unwrap();
        assert_eq!(facts.risk, expected);
    }
    for spelling in ["Security", "crossmodule"] {
        assert!(yaml::from_str::<UnitFacts>(&format!("risk: {spelling}")).is_err());
    }
}

#[test]
fn unit_spec_rejects_unknown_keys_by_name() {
    for (key, field) in [("model", "model: opus"), ("speed", "facts: {speed: fast}")] {
        let error = yaml::from_str::<UnitSpec>(&format!("{MINIMAL_UNIT}{field}\n"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("unknown field `{key}`")), "{error}");
    }
    let error = yaml::from_str::<Vec<WaivedPath>>("- path: docs/history.md\n  why: history\n")
        .unwrap_err()
        .to_string();
    assert!(error.contains("unknown field `why`"), "{error}");

    for key in ["lane", "brief", "id", "owns"] {
        let prefix = format!("{key}:");
        let input = MINIMAL_UNIT
            .lines()
            .filter(|line| !line.starts_with(&prefix))
            .collect::<Vec<_>>()
            .join("\n");
        let error = yaml::from_str::<UnitSpec>(&input).unwrap_err().to_string();
        assert!(error.contains(&format!("missing field `{key}`")), "{error}");
    }
}

#[test]
fn a_unit_check_keeps_both_criterion_forms() {
    let input = format!(
        "{MINIMAL_UNIT}check:\n  - \"pytest tests/store\"\n  - command: pytest tests/store -q\n    timeout_secs: 90\n    exit_code: 0\n    stdout_contains: [passed]\n"
    );
    let unit: UnitSpec = yaml::from_str(&input).unwrap();
    let [AcceptanceCriterion::Simple(command), AcceptanceCriterion::Extended(check)] =
        unit.check.as_slice()
    else {
        panic!("expected both check forms, got {:?}", unit.check);
    };
    assert_eq!(command, "pytest tests/store");
    assert_eq!(check.command, "pytest tests/store -q");
    assert_eq!(check.timeout_secs, Some(90));
    assert_eq!(check.exit_code, Some(0));
    assert_eq!(check.stdout_contains, ["passed"]);
    let serialized = yaml::to_string(&unit).unwrap();
    assert_eq!(
        yaml::from_str::<serde_json::Value>(&serialized).unwrap(),
        yaml::from_str::<serde_json::Value>(&input).unwrap()
    );
}

#[test]
fn an_empty_unit_serialises_without_optional_keys() {
    let unit: UnitSpec = yaml::from_str(MINIMAL_UNIT).unwrap();
    let serialized = yaml::to_string(&unit).unwrap();
    for key in ["creates", "changes", "after", "facts", "check", "why"] {
        assert!(
            !serialized
                .lines()
                .any(|line| line.starts_with(&format!("{key}:"))),
            "{serialized}"
        );
    }
}

#[test]
fn risk_class_is_kebab_case() {
    for (risk, spelling) in [
        (RiskClass::None, "none"),
        (RiskClass::CrossModule, "cross-module"),
        (RiskClass::Concurrency, "concurrency"),
        (RiskClass::Security, "security"),
        (RiskClass::OpenDesign, "open-design"),
    ] {
        assert_eq!(yaml::to_string(&risk).unwrap().trim(), spelling);
        assert_eq!(yaml::from_str::<RiskClass>(spelling).unwrap(), risk);
    }
}
