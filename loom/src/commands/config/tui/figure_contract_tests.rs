//! Contract `inspector-shows-the-waiting-figure`: the config inspector shows the gate-wait figure
//! for `ceilings.check_commands`, computed once when the state loads, and shows nothing of it for
//! a key that has no figure. The figure is rendered in a wide and in a narrow frame.

use ratatui::{backend::TestBackend, Terminal};
use tempfile::TempDir;

use super::{render, state::ConfigState};
use crate::fs::work_dir::WorkDir;
use crate::plan_stats::waits::contract_tests::seed_surface_plans;
use crate::user_config::{keys::KEYS, redirect_user_config};

/// Move to the top, then down to `name`, so the focus is right from any selection.
fn focus_by_name(state: &mut ConfigState, name: &str) {
    for _ in 0..KEYS.len() {
        state.move_up();
    }
    let index = KEYS
        .iter()
        .position(|spec| spec.name == name)
        .unwrap_or_else(|| panic!("no registry key named {name:?}"));
    for _ in 0..index {
        state.move_down();
    }
}

/// Render at an exact terminal size and return one string per terminal row.
fn screen_sized(state: &ConfigState, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| render::draw(frame, state)).unwrap();
    terminal
        .backend()
        .buffer()
        .content
        .chunks(usize::from(width))
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end_matches(' ')
                .to_owned()
        })
        .collect()
}

fn contains(rows: &[String], needle: &str) -> bool {
    rows.iter().any(|row| row.contains(needle))
}

#[test]
fn inspector_shows_the_waiting_figure() {
    let temp: TempDir = tempfile::tempdir().expect("create scratch tree");
    let base = temp.path();
    let _redirect = redirect_user_config(base.join("user-config.toml"));
    WorkDir::new(base)
        .expect("build work dir")
        .initialize()
        .expect("initialize work dir");
    let line = seed_surface_plans(base, base);
    let mut state = ConfigState::load_from(base).expect("load both config tiers");
    // The figure is computed once at load, so a frame must not read the archive again.
    std::fs::remove_dir_all(base.join("stats")).expect("remove the stats archive");

    focus_by_name(&mut state, "ceilings.check_commands");
    let wide = screen_sized(&state, 160, 30);
    assert!(
        contains(&wide, "waited 312 s"),
        "wide frame must show `waited 312 s` for ceilings.check_commands, rows: {wide:?}"
    );
    let narrow = screen_sized(&state, 100, 24);
    assert!(
        contains(&narrow, &line),
        "narrow frame must show `{line}` in one row, rows: {narrow:?}"
    );

    focus_by_name(&mut state, "update.check");
    let wide = screen_sized(&state, 160, 30);
    assert!(
        !contains(&wide, "waited"),
        "wide frame must show no waiting figure for update.check, rows: {wide:?}"
    );
    let narrow = screen_sized(&state, 100, 24);
    assert!(
        !contains(&narrow, "waited"),
        "narrow frame must show no waiting figure for update.check, rows: {narrow:?}"
    );
}
