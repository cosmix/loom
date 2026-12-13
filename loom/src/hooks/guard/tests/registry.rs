use std::collections::HashSet;

use crate::hooks::guard::registry::interest::interest_names;
use crate::hooks::guard::registry::{find, names, OnBadPayload};

#[test]
fn every_registered_guard_has_exactly_one_parse_interest_row() {
    let mut rows: Vec<_> = interest_names().collect();
    let mut registered: Vec<_> = names().collect();
    rows.sort_unstable();
    registered.sort_unstable();
    assert_eq!(rows, registered);
}

#[test]
fn every_registered_name_is_unique() {
    let mut seen = HashSet::new();
    for name in names() {
        assert!(seen.insert(name), "{name} is registered twice");
    }
}

#[test]
fn git_add_guard_blocks_a_bad_payload_and_needs_no_variable() {
    let guard = find("git-add-guard").expect("git-add-guard is registered");
    assert_eq!(guard.on_bad_payload, OnBadPayload::Block);
    assert!(guard.requires_env.is_empty());
    assert!(find("no-such-guard").is_none());
}
