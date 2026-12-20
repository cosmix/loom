//! The ledger dashboard behind `loom status --live`: one row per stage with its state
//! spelled out, a needs-attention panel, and a legend on demand.

use std::collections::HashMap;

use crate::commands::status::ui::tui::state::TuiActivityLog;
use crate::orchestrator::busy::LoopState;
use crate::orchestrator::scheduling_report::Alert;
use crate::status::attention_model::AttentionEntry;
use crate::status::data::{StageSummary, StatusData};

/// Per-cell content builders for a ledger row.
pub mod cells;
/// Ledger table column definitions.
pub mod columns;
/// One needs-attention entry's lines.
mod entries;
/// Ledger dashboard header rendering.
pub mod header;
/// The daemon span of the header's top line.
mod header_daemon;
/// Ledger dashboard layout rendering.
pub mod layout;
/// Row budget and areas of the dashboard.
mod layout_tokens;
/// Ledger dashboard legend rendering.
pub mod legend;
/// Ledger dashboard attention panels.
pub mod panels;
/// Provider quota line in the footer.
pub mod quota;
/// Ledger dashboard row rendering.
pub mod rows;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_alignment;
#[cfg(test)]
mod tests_attention;
#[cfg(test)]
mod tests_completion;
#[cfg(test)]
mod tests_tokens;
#[cfg(test)]
mod tests_viewport;
/// Cell width and truncation helpers.
pub mod text;
#[cfg(test)]
mod tokens_agy_contract_tests;
mod tokens_columns;
mod tokens_jobs;
mod tokens_models;
mod tokens_pane;

/// Render the ledger dashboard.
pub use layout::render;
/// Compact token counts (`812`, `12.3k`, `9.84M`), shared with the plan overview.
pub(in crate::commands::status::ui::tui) use tokens_pane::compact_tokens;

/// Narrowest terminal the ledger lays out; below this a notice replaces the dashboard.
pub const MIN_COLS: u16 = 64;
/// Minimum terminal height required for the ledger dashboard.
pub const MIN_ROWS: u16 = 16;
/// Width at which every column is shown at its designed width.
pub const FULL_WIDTH: u16 = 132;

/// The kind of data shown in a ledger column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    /// Stage state.
    State,
    /// Stage identifier and name.
    Stage,
    /// Stage dependencies.
    DependsOn,
    /// Models assigned to the stage.
    Models,
    /// Current stage activity.
    Activity,
    /// Stage context usage.
    Context,
    /// Token flow rate or total.
    Tokens,
    /// Stage elapsed time.
    Time,
    /// Stage merge state.
    Merge,
}

/// A ledger column and its current width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    /// The data represented by the column.
    pub kind: ColumnKind,
    /// The column width in terminal cells.
    pub width: u16,
}

/// Everything one frame needs, borrowed from `TuiApp`.
pub struct LedgerView<'a> {
    /// The current status data.
    pub data: &'a StatusData,
    /// The execution level for each stage.
    pub levels: &'a HashMap<String, usize>,
    /// `data.stages` sorted by level then id (see `LiveStatus::all_stages`).
    pub ordered: &'a [&'a StageSummary],
    /// Stages that need human attention.
    pub attention: &'a [AttentionEntry],
    /// The stage activity log.
    pub activity: &'a TuiActivityLog,
    /// Scheduling alerts.
    pub alerts: &'a [Alert],
    /// The current spinner character.
    pub spinner: char,
    /// The vertical scroll offset.
    pub scroll_y: u16,
    /// Whether the legend is open.
    pub legend_open: bool,
    /// What `.loom/work/orchestrator.tick` says the scheduler loop is doing.
    pub loop_state: LoopState,
    /// The most recent error, if any.
    pub last_error: Option<&'a str>,
    /// Epoch seconds when this frame was built; drives quota countdowns and staleness.
    pub now_epoch: i64,
    /// Whether the stage table overflows its viewport, so `↑↓ scroll` is meaningful.
    pub scrollable: bool,
    /// Whether the per-agent tokens pane is open.
    pub show_tokens: bool,
}

/// What `render` reports back so the app can bound scrolling.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderOutcome {
    /// Rows available for stage lines this frame (0 when the size notice rendered).
    pub table_viewport_rows: u16,
}
