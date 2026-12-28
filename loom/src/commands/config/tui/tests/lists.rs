//! Coverage for comma-separated list keys: long edits, the panel's entry
//! list, tier counts and refused input.

use super::rendering::{contains, screen_sized};
use super::{focus_by_name, retype_focused_row, state, Scratch};
use crate::commands::config::tui::state::ConfigState;

const KEY: &str = "guard.sensitive_files_extra";

fn list_state(value: &str) -> (Scratch, ConfigState) {
    let (scratch, mut state) = state();
    focus_by_name(&mut state, KEY);
    if !value.is_empty() {
        retype_focused_row(&mut state, value);
        state.commit_edit();
    }
    (scratch, state)
}

fn numbered(count: usize) -> String {
    let entries: Vec<String> = (1..=count).map(|n| format!("dir{n}/")).collect();
    entries.join(",")
}

#[test]
fn a_long_edit_keeps_its_end_and_cursor_visible() {
    let (_scratch, mut state) = list_state("");
    retype_focused_row(&mut state, &format!("{},zz-last.pem", numbered(30)));
    for width in [60, 80, 120] {
        let rows = screen_sized(&state, width, 30);
        assert!(contains(&rows, "zz-last.pem▏"), "{width}: {rows:?}");
        assert!(
            rows.iter()
                .any(|row| row.contains('▏') && row.contains('…')),
            "{width}: {rows:?}"
        );
    }
}

#[test]
fn an_unedited_long_value_ends_in_an_ellipsis() {
    let (_scratch, state) = list_state(&numbered(30));
    let rows = screen_sized(&state, 80, 30);
    assert!(
        rows.iter()
            .any(|row| row.contains("▸•") && row.contains("dir1/,") && row.contains('…')),
        "{rows:?}"
    );
    assert!(contains(&rows, "user 30 entries"), "{rows:?}");
}

#[test]
fn the_panel_lists_one_entry_per_line() {
    let (_scratch, state) = list_state("secrets/, *.sql.gz,myproject/config/prod.yaml");
    let rows = screen_sized(&state, 160, 40);
    for needle in ["kind      list", "│ secrets/ ", "│ *.sql.gz ", "3 entries"] {
        assert!(contains(&rows, needle), "{needle}: {rows:?}");
    }
    assert!(contains(&rows, "│ myproject/config/prod.yaml "), "{rows:?}");
}

#[test]
fn an_empty_list_says_so() {
    let (_scratch, state) = list_state("");
    let rows = screen_sized(&state, 160, 40);
    assert!(contains(&rows, "no entries"), "{rows:?}");
    assert!(contains(&rows, "built-in  none"), "{rows:?}");
    assert!(contains(&screen_sized(&state, 100, 30), "user none"));
}

#[test]
fn a_short_panel_counts_the_entries_it_cannot_show() {
    let (_scratch, state) = list_state(&numbered(30));
    let rows = screen_sized(&state, 160, 30);
    let shown = (1..=30)
        .filter(|n| contains(&rows, &format!("│ dir{n}/ ")))
        .count();
    assert!(shown > 0 && shown < 30, "{rows:?}");
    assert!(
        contains(&rows, &format!("… {} more", 30 - shown)),
        "{rows:?}"
    );
}

#[test]
fn tiny_terminals_do_not_panic() {
    let (_scratch, mut state) = list_state(&numbered(30));
    state.begin_edit();
    for (width, height) in [(1, 1), (10, 5), (40, 8), (112, 6), (160, 12)] {
        screen_sized(&state, width, height);
    }
}

#[test]
fn a_refused_glob_keeps_the_text_and_shows_the_error() {
    let (_scratch, mut state) = list_state("");
    state.begin_edit();
    assert!(state.status().contains("comma-separated"));
    retype_focused_row(&mut state, "*.{pem,key}");
    state.commit_edit();

    assert_eq!(state.edit_buffer(), Some("*.{pem,key}"));
    assert!(!state.is_modified());
    let rows = screen_sized(&state, 120, 30);
    assert!(contains(&rows, "*.{pem,key}▏"), "{rows:?}");
    assert!(contains(&rows, &format!("✗ {KEY}")), "{rows:?}");
}

#[test]
fn a_saved_list_can_be_cleared_and_saved_again() {
    let (scratch, mut state) = list_state("secrets/,*.sql.gz");
    state.save();
    let saved = || std::fs::read_to_string(scratch.user_config()).unwrap();
    assert!(saved().contains("secrets/,*.sql.gz"), "{}", saved());

    state.stage_clear();
    state.save();
    assert!(!saved().contains("sensitive_files_extra"), "{}", saved());
    assert!(contains(&screen_sized(&state, 160, 40), "no entries"));
}
