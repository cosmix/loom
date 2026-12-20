use super::{cell_span, CellBudget, MAX_PLAN_CELLS, WORKING_CELL_SECS};
use crate::plan_stats::{WorkingStats, DISPLAYABLE_SECS};

/// 2026-11-03T10:00:00Z, a multiple of the cell.
const T10: i64 = 1_793_700_000;
const CELL: i64 = WORKING_CELL_SECS;

fn series(
    start: i64,
    bucket_secs: i64,
    main: &[u32],
    subagent: &[u32],
    codex: &[u32],
    agy: &[u32],
) -> WorkingStats {
    WorkingStats {
        start,
        bucket_secs,
        main: main.to_vec(),
        subagent: subagent.to_vec(),
        codex: codex.to_vec(),
        agy: agy.to_vec(),
    }
}

/// One kind only: `main` holds `counts`, the other kinds are zero.
fn mains(start: i64, bucket_secs: i64, counts: &[u32]) -> WorkingStats {
    let zeros = vec![0; counts.len()];
    series(start, bucket_secs, counts, &zeros, &zeros, &zeros)
}

fn take(working: &WorkingStats) -> Option<super::WorkingCells> {
    CellBudget::new().take(Some(working))
}

#[test]
fn cells_start_on_a_multiple_of_the_cell_and_cover_the_last_bucket() {
    // 120 s past a cell boundary, nine 30 s buckets: 120..390 covers cells 0 and 1.
    let grid = take(&mains(T10 + 120, 30, &[1; 9])).expect("sound series");
    assert_eq!(grid.start, T10);
    assert_eq!(grid.cell_secs, CELL);
    assert_eq!(grid.main, [1, 1]);
    assert_eq!(grid.start.rem_euclid(CELL), 0);
}

#[test]
fn a_cell_holds_the_maximum_of_its_buckets_per_kind_never_the_sum() {
    let main = [1, 3, 2, 1, 1, 1, 1, 1, 1, 1, 2];
    let subagent = [0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0];
    let codex = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5];
    let agy = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 7];
    let grid = take(&series(T10, 30, &main, &subagent, &codex, &agy)).expect("sound series");
    assert_eq!(grid.main, [3, 2]);
    assert_eq!(grid.subagent, [4, 0]);
    assert_eq!(grid.codex, [2, 5]);
    assert_eq!(grid.agy, [1, 7]);
}

#[test]
fn a_bucket_longer_than_a_cell_fills_every_cell_it_overlaps() {
    // Two 960 s buckets from 60 s past a boundary: 60..1020 and 1020..1980.
    let grid =
        take(&series(T10 + 60, 960, &[2, 1], &[0, 3], &[0, 0], &[5, 0])).expect("sound series");
    assert_eq!(grid.start, T10);
    assert_eq!(grid.main, [2, 2, 2, 2, 1, 1, 1]);
    assert_eq!(grid.subagent, [0, 0, 0, 3, 3, 3, 3]);
    assert_eq!(grid.codex, [0; 7]);
    assert_eq!(grid.agy, [5, 5, 5, 5, 0, 0, 0]);
}

#[test]
fn a_start_before_1970_lands_on_the_cell_below_it() {
    let grid = take(&mains(-1, 30, &[1])).expect("sound series");
    assert_eq!(grid.start, -CELL);
    assert_eq!(grid.main, [1, 1]);
}

#[test]
fn an_unsound_series_is_left_out_and_counted() {
    let last = *DISPLAYABLE_SECS.end();
    let unsound = [
        series(T10, 30, &[1, 1], &[1], &[1, 1], &[1, 1]),
        series(T10, 30, &[1, 1], &[1, 1], &[1, 1], &[1]),
        mains(T10, 0, &[1]),
        mains(T10, -30, &[1]),
        mains(T10, 30, &[]),
        mains(*DISPLAYABLE_SECS.start() - 1, 30, &[1]),
        mains(last - 10, 30, &[1]),
        mains(T10, i64::MAX, &[1, 1]),
    ];
    let mut budget = CellBudget::new();
    for working in &unsound {
        assert_eq!(budget.take(Some(working)), None, "{working:?}");
    }
    assert_eq!(budget.left_out, 8);
}

#[test]
fn a_record_without_a_series_is_not_counted() {
    let mut budget = CellBudget::new();
    assert_eq!(budget.take(None), None);
    assert_eq!(budget.left_out, 0);
}

#[test]
fn a_series_over_the_plan_limit_is_left_out_whole() {
    let cells = i64::try_from(MAX_PLAN_CELLS).expect("small");
    let fits = mains(T10, cells * CELL, &[1]);
    assert_eq!(cell_span(&fits), Some((T10, MAX_PLAN_CELLS)));
    let over = mains(T10, cells * CELL + 1, &[1]);
    assert_eq!(cell_span(&over), None);
}

#[test]
fn the_payload_budget_leaves_out_what_no_longer_fits_and_keeps_taking_smaller_ones() {
    let mut budget = CellBudget::with_cells(5);
    let three = mains(T10, CELL, &[1, 1, 1]);
    assert!(budget.take(Some(&three)).is_some());
    assert_eq!(
        budget.take(Some(&three)),
        None,
        "3 cells do not fit the 2 left"
    );
    let two = mains(T10, CELL, &[1, 1]);
    assert!(budget.take(Some(&two)).is_some());
    assert_eq!(budget.left_out, 1);
}
