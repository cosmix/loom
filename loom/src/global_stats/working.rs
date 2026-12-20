//! A record's working-agent series moved onto the payload's shared grid, so the browser can
//! add plans cell by cell.

use super::wire::WorkingCells;
use crate::plan_stats::{WorkingStats, DISPLAYABLE_SECS};

/// Length of one grid cell in seconds; every cell begins at a multiple of it in UTC epoch
/// seconds. Five minutes is ten of the recorder's 30 s buckets, small enough that a peak
/// keeps its place within an hour and a day is 288 cells, and every time zone offset in use
/// (a multiple of 15 minutes) keeps a cell inside one local hour.
pub const WORKING_CELL_SECS: i64 = 300;

/// Cells one plan's series may take: 30 days. A build writes at most 20,480 buckets, 7 days at
/// 30 s; only a run long enough to coarsen twice comes near. Revisit if real plans run longer.
const MAX_PLAN_CELLS: usize = 8_640;

/// Cells one payload carries over all plans: about 700 plan-days, at most 600,000 counts on
/// the wire (some 1.3 MB of single digits), and one linear pass in the browser per control
/// change. Revisit if real archives are cut by it.
const MAX_PAYLOAD_CELLS: usize = 200_000;

/// What is left of the payload's cell budget, and how many series it left out.
pub(super) struct CellBudget {
    left: usize,
    /// Series left out: unsound, over [`MAX_PLAN_CELLS`], or past the payload's budget.
    pub(super) left_out: u32,
}

impl CellBudget {
    pub(super) fn new() -> Self {
        Self::with_cells(MAX_PAYLOAD_CELLS)
    }

    fn with_cells(left: usize) -> Self {
        Self { left, left_out: 0 }
    }

    /// `working` on the grid, taking its cells from the budget. A series that is unsound or
    /// does not fit is left out whole and counted; a record without one costs nothing.
    pub(super) fn take(&mut self, working: Option<&WorkingStats>) -> Option<WorkingCells> {
        let working = working?;
        match cell_span(working).filter(|(_, cells)| *cells <= self.left) {
            Some((start, cells)) => {
                self.left -= cells;
                Some(on_grid(working, start, cells))
            }
            None => {
                self.left_out = self.left_out.saturating_add(1);
                None
            }
        }
    }
}

/// The first cell's start and the number of cells `working` covers. `None` when the series is
/// unsound (no buckets, uneven columns, a bucket not longer than zero, a start or end outside
/// [`DISPLAYABLE_SECS`]) or needs more than [`MAX_PLAN_CELLS`].
fn cell_span(working: &WorkingStats) -> Option<(i64, usize)> {
    let len = working.main.len();
    let even =
        working.subagent.len() == len && working.codex.len() == len && working.agy.len() == len;
    if !even || len == 0 || working.bucket_secs <= 0 {
        return None;
    }
    let end = working
        .bucket_secs
        .checked_mul(i64::try_from(len).ok()?)?
        .checked_add(working.start)?;
    if !DISPLAYABLE_SECS.contains(&working.start) || !DISPLAYABLE_SECS.contains(&end) {
        return None;
    }
    let first = working.start.div_euclid(WORKING_CELL_SECS);
    let last = (end - 1).div_euclid(WORKING_CELL_SECS);
    let cells = usize::try_from(last - first + 1).ok()?;
    (cells <= MAX_PLAN_CELLS).then_some((first * WORKING_CELL_SECS, cells))
}

/// Each cell holds the maximum of the buckets that overlap it, per kind; a bucket longer than
/// a cell fills every cell it overlaps. The work is the buckets plus the cells.
fn on_grid(working: &WorkingStats, start: i64, cells: usize) -> WorkingCells {
    let mut grid = WorkingCells {
        start,
        cell_secs: WORKING_CELL_SECS,
        main: vec![0; cells],
        subagent: vec![0; cells],
        codex: vec![0; cells],
        agy: vec![0; cells],
    };
    let mut from = working.start;
    for index in 0..working.main.len() {
        let to = from + working.bucket_secs;
        let first = cell_index(from, start);
        let last = cell_index(to - 1, start);
        for cell in first..=last {
            raise(&mut grid.main[cell], working.main[index]);
            raise(&mut grid.subagent[cell], working.subagent[index]);
            raise(&mut grid.codex[cell], working.codex[index]);
            raise(&mut grid.agy[cell], working.agy[index]);
        }
        from = to;
    }
    grid
}

/// The cell holding the epoch second `at` on a grid beginning at `start`; `at >= start`.
fn cell_index(at: i64, start: i64) -> usize {
    usize::try_from((at - start) / WORKING_CELL_SECS).unwrap_or(0)
}

fn raise(cell: &mut u32, value: u32) {
    *cell = (*cell).max(value);
}

#[cfg(test)]
#[path = "working_tests.rs"]
mod tests;
