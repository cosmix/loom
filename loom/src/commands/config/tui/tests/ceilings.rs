//! Contract of stage admission: the `loom config` screen edits each key of
//! `[ceilings]` on its own row, and its inspector prints the waiting figure.

use std::path::Path;

use ratatui::{backend::TestBackend, Terminal};
use serde_json::{json, Value};

use super::super::{render, state::ConfigState};
use super::{focus_by_name, retype_focused_row, scratch};
use crate::plan_stats::waits::contract_tests::seed_plan;

/// Each key with its default and the value typed on its row.
const KEYS: [(&str, &str, &str); 5] = [
    ("ceilings.claude_workers", "0", "3"),
    ("ceilings.codex_workers", "0", "4"),
    ("ceilings.agy_workers", "0", "5"),
    ("ceilings.max_parallel", "6", "7"),
    ("ceilings.shift_percent", "75", "60"),
];
const CODEX_LINE: &str = "ready codex workers waited 40 s behind a limit after a throttle \
    (waits: 2) and 0 s behind the ceiling (waits: 0), runs: 1";

/// Archive one record of the project at `root` with Codex waits and Claude shifts.
fn publish_waits(home: &Path, root: &Path) {
    let project = crate::planning::runtime::project_name(root).expect("project name");
    seed_plan(home, &project, 1, 0, 1);
    let archive = std::fs::read_dir(home.join("stats/plans"))
        .expect("list the archive")
        .map(|file| file.expect("archive entry").path())
        .next()
        .expect("the archived record");
    let bytes = std::fs::read(&archive).expect("read the record");
    let mut record: Value = serde_json::from_slice(&bytes).expect("the record is JSON");
    let provider = |waited: Value, shifted: u64| {
        json!({
            "behind_limit": waited,
            "behind_ceiling": {"secs": 0, "count": 0},
            "shifted_leading": shifted,
            "shifted_no_room": 0,
            "shifted_unavailable": 0,
        })
    };
    record["waits"] = json!({
        "stages": {"secs": 90, "count": 4},
        "claude": provider(json!({"secs": 11, "count": 1}), 5),
        "codex": provider(json!({"secs": 40, "count": 2}), 0),
        "agy": provider(json!({"secs": 13, "count": 3}), 0),
    });
    std::fs::write(&archive, record.to_string()).expect("write the record");
}

fn focus(state: &mut ConfigState, key: &str) {
    state.move_to_first();
    focus_by_name(state, key);
}

/// One string per row of a wide and short frame, where the inspector is a strip
/// that holds the figure on one row.
fn screen(state: &ConfigState) -> Vec<String> {
    let width = 160;
    let mut terminal = Terminal::new(TestBackend::new(width, 16)).expect("terminal");
    terminal
        .draw(|frame| render::draw(frame, state))
        .expect("draw the screen");
    let cells = &terminal.backend().buffer().content;
    cells
        .chunks(usize::from(width))
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect()
}

#[test]
fn ceilings_keys_on_the_screen() {
    let scratch = scratch();
    for (key, default, typed) in KEYS {
        let mut state = scratch.state();
        focus(&mut state, key);
        assert_eq!(state.displayed_value(), default, "{key} before its edit");
        retype_focused_row(&mut state, typed);
        state.commit_edit();
        state.save();
        assert!(!state.status_is_error(), "{key}: {}", state.status());
    }
    let mut state = scratch.state();
    for (key, _, typed) in KEYS {
        focus(&mut state, key);
        assert_eq!(state.displayed_value(), typed, "{key} after the reload");
    }

    // The scratch user file is in the scratch tree, which makes that tree the loom home too.
    publish_waits(&scratch.base, &scratch.base);
    let mut state = scratch.state();
    focus(&mut state, "ceilings.codex_workers");
    let rows = screen(&state);
    assert!(
        rows.iter().any(|row| row.contains(CODEX_LINE)),
        "no figure in the inspector: {rows:#?}"
    );
}
