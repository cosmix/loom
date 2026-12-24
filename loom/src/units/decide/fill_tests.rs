use super::*;
use crate::models::stage::units::UnitFacts;

fn unit(id: &str, lane: Lane, mechanical: bool, risk: RiskClass) -> UnitSpec {
    UnitSpec {
        id: id.into(),
        owns: vec!["src/a.rs".into()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "brief".into(),
        after: Vec::new(),
        lane,
        effort: None,
        facts: UnitFacts {
            mechanical,
            risk,
            ..UnitFacts::default()
        },
        check: Vec::new(),
        why: String::new(),
    }
}

#[test]
fn each_unit_becomes_a_waiting_entry_on_its_lane() {
    let units: Vec<_> = Lane::ALL
        .into_iter()
        .chain([Lane::Sonnet, Lane::CodexSol])
        .enumerate()
        .map(|(i, lane)| {
            let mechanical = lane == Lane::CodexLuna;
            unit(&format!("u{i}"), lane, mechanical, RiskClass::None)
        })
        .collect();
    let entries = fill_entries(&units, &Default::default());
    assert_eq!(entries.len(), 12);
    for (entry, unit) in entries.iter().zip(&units) {
        assert_eq!(entry.id, unit.id);
        assert_eq!(entry.kind, UnitKind::Implement);
        assert_eq!(entry.state, UnitState::Waiting);
        assert_eq!(entry.attempt, 1);
        assert_eq!(entry.lane, unit.lane);
        let spec = lane::spec(unit.lane);
        let (agent_type, model) = match spec.starts {
            Starts::Agent { agent_type, model } => (Some(agent_type), model),
            Starts::Model { id } => (None, id),
        };
        assert_eq!(entry.agent_type.as_deref(), agent_type);
        assert_eq!(entry.model.as_deref(), Some(model));
        assert_eq!(entry.effort.as_deref(), Some(spec.effort));
    }
}

#[test]
fn an_open_design_unit_becomes_a_lead_entry() {
    let entry = entry_for(
        &unit("a", Lane::CodexTerra, false, RiskClass::OpenDesign),
        &Default::default(),
    );
    assert_eq!(entry.kind, UnitKind::Lead);
    assert!(entry.open_design);
    assert_eq!(entry.lane, Lane::Opus);
    assert_eq!(entry.agent_type.as_deref(), Some("loom-lead-engineer"));
    assert_eq!(entry.model.as_deref(), Some("opus"));
    assert_eq!(entry.effort.as_deref(), Some("medium"));
}

#[test]
fn codex_luna_only_for_a_mechanical_unit() {
    let kept = entry_for(
        &unit("a", Lane::CodexLuna, true, RiskClass::None),
        &Default::default(),
    );
    assert_eq!(kept.lane, Lane::CodexLuna);
    assert_eq!(kept.effort.as_deref(), Some("medium"));
    let raised = entry_for(
        &unit("b", Lane::CodexLuna, false, RiskClass::None),
        &Default::default(),
    );
    assert_eq!(raised.lane, Lane::CodexTerra);
    assert_eq!(raised.effort.as_deref(), Some("high"));
}

#[test]
fn a_mechanical_floor_unit_runs_at_medium() {
    for lane in [Lane::Haiku, Lane::CodexTerra, Lane::AgyHelium] {
        let entry = entry_for(&unit("a", lane, true, RiskClass::None), &Default::default());
        assert_eq!(entry.effort.as_deref(), Some("medium"), "{lane:?}");
    }
}

#[test]
fn rooted_maps_owns_from_the_working_directory() {
    let mut spec = unit("a", Lane::Haiku, false, RiskClass::None);
    spec.owns = vec!["src/cart/**".into(), "../api/schema.json".into()];
    assert_eq!(
        rooted(vec![spec], Some("web"))[0].owns,
        ["web/src/cart/**", "api/schema.json"]
    );
    let mut spec = unit("b", Lane::Haiku, false, RiskClass::None);
    spec.owns = vec!["src/a.py".into()];
    assert_eq!(rooted(vec![spec], None)[0].owns, ["src/a.py"]);
}

#[test]
fn owns_are_the_units_owns_only() {
    let mut spec = unit("a", Lane::Haiku, false, RiskClass::None);
    spec.owns = vec!["a".into(), "b".into()];
    spec.creates = vec!["sym_c".into()];
    assert_eq!(entry_for(&spec, &Default::default()).owns, ["a", "b"]);
}
