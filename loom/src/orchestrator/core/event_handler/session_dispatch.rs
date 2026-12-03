//! Monitor events that act on one session, grouped by health and end of session.

use anyhow::Result;

use crate::orchestrator::monitor::MonitorEvent;

use super::super::heartbeat_apply::HeartbeatApply;
use super::announce_context_band;
use super::recover_hung::HungReport;
use super::Orchestrator;

impl Orchestrator {
    pub(super) fn handle_session_health_event(&mut self, event: MonitorEvent) -> Result<()> {
        match event {
            MonitorEvent::SessionContextWarning {
                session_id: id,
                context_tokens: used,
                ceiling_tokens: max,
            } => announce_context_band("Warning", &id, used, max),
            MonitorEvent::SessionContextCritical {
                session_id: id,
                context_tokens: used,
                ceiling_tokens: max,
            } => announce_context_band("Critical", &id, used, max),
            event
            @ (MonitorEvent::SessionHung { .. } | MonitorEvent::AdjudicatorStalled { .. }) => {
                self.handle_session_silence_event(event)?
            }
            MonitorEvent::HeartbeatReceived {
                stage_id: stage,
                session_id: session,
                progress_at: at,
                context_tokens: tokens,
                transcript_path: path,
                last_tool: _,
            } => self.apply_heartbeat(HeartbeatApply::new(stage, session, at, tokens, path))?,
            MonitorEvent::BudgetExceeded {
                session_id,
                stage_id,
                context_tokens,
                ceiling_tokens,
            } => {
                self.handle_budget_exceeded(
                    &session_id,
                    &stage_id,
                    context_tokens,
                    ceiling_tokens,
                )?;
            }
            _ => unreachable!("non-session health event sent to the session health dispatcher"),
        }
        Ok(())
    }

    pub(super) fn handle_session_end_event(&mut self, event: MonitorEvent) -> Result<()> {
        match event {
            MonitorEvent::SessionCrashed {
                session_id,
                stage_id,
                crash_report_path,
            } => self.handle_session_crashed(&session_id, stage_id, crash_report_path)?,
            MonitorEvent::SessionNeedsHandoff {
                session_id,
                stage_id,
            } => self.on_needs_handoff(&session_id, &stage_id)?,
            MonitorEvent::MergeSessionCompleted {
                session_id,
                stage_id,
            } => self.handle_merge_session_completed(&session_id, &stage_id)?,
            MonitorEvent::ContractPhaseFinished {
                stage_id,
                session_id,
            } => self.on_contract_phase_finished(&stage_id, &session_id)?,
            MonitorEvent::ContractSessionEnded {
                stage_id,
                session_id,
            } => self.on_contract_session_ended(&stage_id, &session_id)?,
            _ => unreachable!("non-session end event sent to the session end dispatcher"),
        }
        Ok(())
    }

    fn handle_session_silence_event(&mut self, event: MonitorEvent) -> Result<()> {
        match event {
            MonitorEvent::SessionHung {
                session_id,
                stage_id,
                stale_duration_secs,
                timeout_secs,
                last_activity,
                finished_without_completing,
            } => {
                // Advisory first; `recover_hung` acts on a silence deep
                // enough to prove death, or on a session that never worked.
                self.on_session_hung(HungReport {
                    session_id: &session_id,
                    stage_id: stage_id.as_deref(),
                    stale_duration_secs,
                    timeout_secs,
                    last_activity: last_activity.as_deref(),
                    finished_without_completing,
                })?;
            }
            MonitorEvent::AdjudicatorStalled {
                session_id,
                stage_id,
                stale_duration_secs,
                timeout_secs,
            } => {
                self.on_adjudicator_stalled(
                    &session_id,
                    &stage_id,
                    stale_duration_secs,
                    timeout_secs,
                )?;
            }
            _ => unreachable!("non-session silence event sent to the session silence dispatcher"),
        }
        Ok(())
    }
}
