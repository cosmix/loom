//! Contract of the bridge with one chat implementation: the turn gate comes from the config, no
//! mode call exists, and a second authoring start runs beside the first.

use super::fake_host::*;
use crate::plan_session::kind::SessionKind::Authoring;

#[test]
fn the_bridge_runs_several_sessions_with_no_mode_call() {
    let h = Harness::ready(|config| config.turn_cap = 2);
    let first = h.idle(Authoring);
    let second = h.idle(Authoring);
    assert_ne!(first.id, second.id);

    let listed: Vec<String> = h.bridge.sessions().into_iter().map(|row| row.0).collect();
    for id in [&first.id, &second.id] {
        assert!(listed.contains(id), "{id} is not listed: {listed:?}");
    }
    assert_eq!(h.bridge.turn_slots().cap, Some(2));
}
