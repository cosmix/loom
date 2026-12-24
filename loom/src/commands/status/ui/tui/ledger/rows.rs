use ratatui::text::{Line, Span};

use crate::status::data::StageSummary;
use crate::tokens::StageFlow;

use super::{
    cells::{cell_for, model_spans, padded},
    columns::gap_before,
    Column, ColumnKind,
};

/// Render one padded ledger row for `stage`.
pub fn stage_row(
    stage: &StageSummary,
    level: usize,
    cols: &[Column],
    all: &[&StageSummary],
    flow: Option<&StageFlow>,
) -> Line<'static> {
    let mut spans = Vec::new();
    for column in cols {
        spans.push(Span::raw(" ".repeat(usize::from(gap_before(column.kind)))));
        if column.kind == ColumnKind::Models {
            spans.extend(model_spans(stage, column.width));
        } else {
            let cell = cell_for(stage, level, column, all, flow);
            spans.push(Span::styled(padded(&cell.text, column.width), cell.style));
        }
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::super::cells::{activity_cell, context_cell, model_parts};
    use super::super::text::text_width;
    use super::*;
    use crate::status::data::ActivityStatus;
    use crate::{
        commands::status::ui::tui::ledger::columns::columns_for_width,
        models::session::SessionType,
        models::stage::{StageStatus, StageType},
    };

    fn summary(status: StageStatus) -> StageSummary {
        StageSummary {
            id: "stage".to_owned(),
            name: "stage".to_owned(),
            status,
            model: "opus".to_owned(),
            ..Default::default()
        }
    }

    macro_rules! activity_case {
        ($name:ident, $status:expr, $activity:expr, $expected:expr) => {
            #[test]
            fn $name() {
                let mut stage = summary($status);
                stage.activity_status = $activity;
                assert_eq!(activity_cell(&stage, 40).text, $expected);
            }
        };
        ($name:ident, $status:expr, $activity:expr, $expected:expr, judge: $judge:expr) => {
            #[test]
            fn $name() {
                let mut stage = summary($status);
                stage.activity_status = $activity;
                stage.judge_heartbeat_secs = $judge;
                assert_eq!(activity_cell(&stage, 40).text, $expected);
            }
        };
    }

    activity_case!(
        queued_activity,
        StageStatus::Queued,
        ActivityStatus::Idle,
        "ready"
    );
    activity_case!(
        working_activity,
        StageStatus::Executing,
        ActivityStatus::Working,
        "working"
    );
    activity_case!(
        idle_activity,
        StageStatus::Executing,
        ActivityStatus::Idle,
        "idle"
    );
    activity_case!(
        stale_activity,
        StageStatus::Executing,
        ActivityStatus::Stale,
        "stale"
    );
    activity_case!(
        orphaned_activity,
        StageStatus::Executing,
        ActivityStatus::Orphaned,
        "orphaned"
    );
    activity_case!(
        error_activity,
        StageStatus::Executing,
        ActivityStatus::Error,
        "crashed"
    );
    activity_case!(
        input_activity,
        StageStatus::WaitingForInput,
        ActivityStatus::Idle,
        "awaiting input"
    );
    activity_case!(
        handoff_activity,
        StageStatus::NeedsHandoff,
        ActivityStatus::Idle,
        "handing off"
    );
    activity_case!(
        blocked_activity,
        StageStatus::Blocked,
        ActivityStatus::Idle,
        "error 0/3"
    );
    activity_case!(
        failed_activity,
        StageStatus::CompletedWithFailures,
        ActivityStatus::Idle,
        "failed 0/3"
    );
    activity_case!(
        conflict_activity,
        StageStatus::MergeConflict,
        ActivityStatus::Idle,
        "conflict"
    );
    activity_case!(
        merge_error_activity,
        StageStatus::MergeBlocked,
        ActivityStatus::Idle,
        "merge error"
    );
    activity_case!(
        review_activity,
        StageStatus::NeedsHumanReview,
        ActivityStatus::Idle,
        "awaiting you"
    );

    #[test]
    fn a_parked_stage_with_a_live_agent_reads_agent_running_in_its_column() {
        let mut stage = summary(StageStatus::NeedsHumanReview);
        stage.review_agent_running = true;
        // The Activity column is 14 cells wide.
        assert_eq!(activity_cell(&stage, 14).text, "agent running");

        stage.review_agent_running = false;
        assert_eq!(activity_cell(&stage, 14).text, "awaiting you");
    }

    activity_case!(
        adjudication_activity,
        StageStatus::NeedsAdjudication,
        ActivityStatus::Idle,
        "dispute 0 · judge none"
    );
    activity_case!(
        adjudication_activity_judge_working,
        StageStatus::NeedsAdjudication,
        ActivityStatus::Idle,
        "dispute 0 · judge working",
        judge: Some(300)
    );
    activity_case!(
        adjudication_activity_judge_stale,
        StageStatus::NeedsAdjudication,
        ActivityStatus::Idle,
        "dispute 0 · judge stale",
        judge: Some(301)
    );

    #[test]
    fn contract_phase_activity_shows_writing_contract_tests() {
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.activity_status = ActivityStatus::Working;
        assert_eq!(activity_cell(&stage, 40).text, "writing contract tests");
    }

    #[test]
    fn contract_phase_activity_stale_shows_contract_writer_idle() {
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.activity_status = ActivityStatus::Stale;
        stage.staleness_secs = Some(61);
        assert_eq!(activity_cell(&stage, 40).text, "contract writer idle 1m1s");
    }

    #[test]
    fn contract_testing_outranks_heartbeat_wording_but_not_a_dead_writer() {
        use crate::commands::status::ui::theme::Theme;
        use crate::status::data::ContractTesting;
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.contract_testing = Some(ContractTesting {
            done: 9,
            total: 11,
            queued: false,
            running_secs: Some(372),
        });
        stage.staleness_secs = Some(6 * 60);
        for status in [
            ActivityStatus::Working,
            ActivityStatus::Idle,
            ActivityStatus::Busy,
            ActivityStatus::Quiet,
            ActivityStatus::Stale,
        ] {
            stage.activity_status = status;
            let cell = activity_cell(&stage, 60);
            assert_eq!(cell.text, "contracts written, testing 9/11 · 6m12s");
            assert_eq!(cell.style, Theme::status_contract());
        }
        assert!(
            text_width(&activity_cell(&stage, 20).text) <= 20,
            "narrow columns truncate"
        );
        stage.contract_testing.as_mut().unwrap().queued = true;
        assert_eq!(
            activity_cell(&stage, 60).text,
            "contracts written, waiting to test"
        );
        stage.activity_status = ActivityStatus::Orphaned;
        assert_eq!(activity_cell(&stage, 60).text, "orphaned");
        stage.activity_status = ActivityStatus::Error;
        assert_eq!(activity_cell(&stage, 60).text, "crashed");
    }

    #[test]
    fn busy_activity_names_the_open_tool_and_the_silence() {
        let mut stage = summary(StageStatus::Executing);
        stage.activity_status = ActivityStatus::Busy;
        stage.staleness_secs = Some(12 * 60);
        assert_eq!(activity_cell(&stage, 40).text, "in tool call 12m0s");
        stage.last_tool = Some("Bash".to_owned());
        assert_eq!(activity_cell(&stage, 40).text, "running Bash 12m0s");
        stage.last_tool = Some("mcp__a_very_long_tool_name__that_overflows".to_owned());
        let text = activity_cell(&stage, 20).text;
        assert!(
            text.ends_with(" 12m0s") && text_width(&text) <= 20,
            "{text}"
        );
    }

    #[test]
    fn quiet_activity_is_neutral_and_keeps_the_silence() {
        let mut stage = summary(StageStatus::Executing);
        stage.activity_status = ActivityStatus::Quiet;
        stage.staleness_secs = Some(6 * 60);
        assert_eq!(activity_cell(&stage, 40).text, "quiet 6m0s");
    }

    #[test]
    fn contract_phase_activity_busy_and_quiet_keep_the_writer_wording() {
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.staleness_secs = Some(6 * 60);
        stage.activity_status = ActivityStatus::Busy;
        stage.last_tool = Some("Bash".to_owned());
        assert_eq!(
            activity_cell(&stage, 60).text,
            "contract writer running Bash 6m0s"
        );
        stage.activity_status = ActivityStatus::Quiet;
        assert_eq!(activity_cell(&stage, 60).text, "contract writer quiet 6m0s");
    }

    #[test]
    fn contract_phase_activity_orphaned_shows_orphaned() {
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.activity_status = ActivityStatus::Orphaned;
        assert_eq!(activity_cell(&stage, 40).text, "orphaned");
    }

    #[test]
    fn contract_phase_activity_error_shows_crashed() {
        let mut stage = summary(StageStatus::Executing);
        stage.contract_writer = true;
        stage.activity_status = ActivityStatus::Error;
        assert_eq!(activity_cell(&stage, 40).text, "crashed");
    }

    #[test]
    fn contract_session_on_non_standard_stage_is_not_contract_phase() {
        // The contract-writer phase only exists for Standard stages; a
        // Contract session found on a Knowledge stage falls back to the
        // ordinary activity wording instead.
        let mut stage = summary(StageStatus::Executing);
        stage.stage_type = StageType::Knowledge;
        stage.session_type = Some(SessionType::Contract);
        stage.activity_status = ActivityStatus::Working;
        assert_eq!(activity_cell(&stage, 40).text, "working");
    }

    #[test]
    fn activity_formats_tools_and_staleness() {
        let mut stage = summary(StageStatus::Executing);
        stage.activity_status = ActivityStatus::Working;
        stage.last_tool = Some("git status".to_owned());
        assert_eq!(activity_cell(&stage, 40).text, "working · git status");
        stage.activity_status = ActivityStatus::Idle;
        stage.staleness_secs = Some(61);
        assert_eq!(activity_cell(&stage, 40).text, "idle 1m1s");
    }

    #[test]
    fn models_keep_execution_names_that_fit() {
        let mut stage = summary(StageStatus::Executing);
        stage.execution_models = vec!["sonnet".to_owned(), "terra".to_owned()];
        let (model, execution) = model_parts(&stage, 17);
        assert_eq!(format!("{model}{execution}"), "opus›sonnet,terra");
    }

    #[test]
    fn context_cell_uses_five_cell_bar_and_rounded_percent() {
        let mut stage = summary(StageStatus::Executing);
        stage.context_tokens = Some(487_000);
        stage.context_ceiling_tokens = Some(800_000);
        assert_eq!(context_cell(&stage).text, "━━━╌╌ 61%");
    }

    #[test]
    fn long_content_row_fills_full_width() {
        let mut stage = summary(StageStatus::Executing);
        stage.id = "a-very-long-stage-identifier".repeat(3);
        stage.dependencies = vec!["a-long-dependency".repeat(3), "second".to_owned()];
        stage.execution_models = vec!["a-very-long-model".repeat(3), "terra".to_owned()];
        stage.activity_status = ActivityStatus::Working;
        stage.last_tool = Some("a-very-long-tool-name".repeat(3));
        stage.context_tokens = Some(487_000);
        stage.context_ceiling_tokens = Some(800_000);
        assert_eq!(
            stage_row(&stage, 2, &columns_for_width(132), &[], None).width(),
            132
        );
    }

    #[test]
    fn empty_cells_row_fills_full_width() {
        let stage = summary(StageStatus::Completed);
        assert_eq!(
            stage_row(&stage, 0, &columns_for_width(132), &[], None).width(),
            132
        );
    }
}
