//! Contract: a native worker's usage is booked under its unit's model and
//! effort until the rollout names its own.

use super::*;
use crate::tokens::tests_fixture::codex_count;

const NOW: i64 = 1_788_523_200;

#[test]
fn a_native_unit_names_the_model_before_the_rollout_does() {
    let mut agent = AgentState::new(AgentKind::Codex, "/r/rollout.jsonl");
    agent.unit = Some(NativeUnit {
        unit_id: "u1".into(),
        model: "gpt-6.1-terra".into(),
        effort: "high".into(),
    });

    agent.ingest(&codex_count(NOW, [100, 40, 10]));

    assert_ne!(agent.total.fresh(), 0, "the line carried usage");
    let booked: Vec<(&str, Option<&str>)> = agent
        .by_model
        .iter()
        .map(|entry| (entry.model.as_str(), entry.effort.as_deref()))
        .collect();
    assert_eq!(booked, vec![("gpt-6.1-terra", Some("high"))]);
    assert_eq!(agent.by_model[0].total, agent.total);
    assert!(
        agent.by_model.iter().all(|entry| entry.model != "unknown"),
        "nothing is booked under the unknown model"
    );
}
