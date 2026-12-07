//! A main Stop may end an authoring chat once its last assistant text declares it done.

use super::session::Session;
use super::{EndCause, EndMode};
use crate::plan_session::kind::SessionKind;

impl Session {
    /// At a main Stop: end the chat when the turn's last text already holds a done fence.
    /// Claude Code often writes that text after the Stop, so a turn not ended here is
    /// remembered for `late_agent_end`.
    pub(super) fn agent_end(&mut self) {
        if self.kind != SessionKind::Authoring || self.flow.ending.plan.is_some() {
            return;
        }
        let Some(turn) = self.flow.turn.id.clone() else {
            return;
        };
        if !self.check_done_fence(&turn) {
            self.flow.ending.stopped_turn = Some(turn);
        }
    }

    /// After a transcript line: the stopped turn's text may have been read now. Once no turn is
    /// open, a valid done fence on it ends the chat exactly once; the next prompt forgets the
    /// turn (`begin_turn`), so a late text never ends the chat under a newer turn.
    pub(super) fn late_agent_end(&mut self) {
        let mapper_open = self.mapper.turns().last().is_some_and(|turn| turn.open);
        if self.flow.turn.id.is_some() || mapper_open {
            return;
        }
        let Some(turn) = self.flow.ending.stopped_turn.clone() else {
            return;
        };
        let planned = self.flow.ending.plan.is_some();
        if self.check_done_fence(&turn) {
            self.flow.ending.stopped_turn = None;
            if !planned && self.flow.ending.plan.is_some() {
                // The Stop that would latch the close has passed: latch it here.
                self.flow.ending.closing_stopped = self.closing_done();
                self.check_close();
            }
        }
    }

    /// Plans the end when `turn` declares itself done. Returns whether the turn is settled: the
    /// fence was valid (whether or not a queued or delivering message cancelled the end) or
    /// invalid; a turn with no fence yet is not.
    fn check_done_fence(&mut self, turn: &str) -> bool {
        match self.mapper.turn_done(turn) {
            Ok(true) => {
                if self.flow.delivery.queue.is_empty() && self.flow.delivery.delivering.is_none() {
                    self.plan_end(EndMode::FinalWrite, EndCause::Agent, None);
                }
                true
            }
            Ok(false) => false,
            Err(reason) => {
                tracing::warn!(session = %self.id, %turn, %reason,
                    "ignoring invalid loom-done fence");
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use serde_json::json;

    use crate::plan_session::model::Item;
    use crate::plan_session::transcript::Mapper;

    const FENCE: &str = "```loom-done\n{\"decisions\":[],\"questions\":[]}\n```";

    fn reply(mapper: &mut Mapper, id: &str, text: &str) {
        let record = json!({"type": "assistant", "uuid": id,
            "message": {"role": "assistant", "content": [{"type": "text", "text": text}]}});
        mapper.ingest_main(&record.to_string());
    }

    #[test]
    fn a_later_plain_item_replaces_an_earlier_done_fence() {
        let mut mapper = Mapper::new("/project".into());
        let (turn, _) = mapper.begin_turn(Utc::now());
        reply(&mut mapper, "done", FENCE);
        assert_eq!(mapper.turn_done(&turn), Ok(true));
        reply(&mut mapper, "later", "One question remains.");
        assert_eq!(mapper.turn_done(&turn), Ok(false));
        mapper.end_turn(None);
        let (next, _) = mapper.begin_turn(Utc::now());
        assert_eq!(mapper.turn_done(&next), Ok(false));
    }

    #[test]
    fn display_truncation_cannot_turn_an_example_into_an_end() {
        let mut mapper = Mapper::new("/project".into());
        let (turn, _) = mapper.begin_turn(Utc::now());
        let prefix = "x".repeat(64 * 1024 - FENCE.len() - 1);
        reply(
            &mut mapper,
            "example",
            &format!("{prefix}\n{FENCE}\nStill working."),
        );
        assert_eq!(mapper.turn_done(&turn), Ok(false));
        reply(
            &mut mapper,
            "finished",
            &format!("{prefix}more text\n{FENCE}"),
        );
        assert_eq!(mapper.turn_done(&turn), Ok(true));
    }

    #[test]
    fn user_tool_and_subagent_text_do_not_declare_the_main_turn_done() {
        let mut mapper = Mapper::new("/project".into());
        let (turn, _) = mapper.begin_turn(Utc::now());
        for record in [
            json!({"type":"user", "uuid":"user", "message":{"content":FENCE}}),
            json!({"type":"user", "uuid":"result", "message":{"content":[
                {"type":"tool_result", "tool_use_id":"tool", "content":FENCE}]}}),
        ] {
            mapper.ingest_main(&record.to_string());
        }
        let sub = json!({"type":"assistant", "uuid":"sub", "message":{"content":[
            {"type":"text", "text":FENCE}]}});
        mapper.ingest_subagent("a1", None, &sub.to_string());
        assert_eq!(mapper.turn_done(&turn), Ok(false));
    }

    #[test]
    fn a_long_final_fence_stays_in_the_displayed_item() {
        let mut mapper = Mapper::new("/project".into());
        let (turn, _) = mapper.begin_turn(Utc::now());
        let prefix = "x".repeat(64 * 1024);
        reply(&mut mapper, "finished", &format!("{prefix}\n{FENCE}"));
        assert_eq!(mapper.turn_done(&turn), Ok(true));
        let markdown =
            mapper
                .turns()
                .iter()
                .flat_map(|turn| &turn.items)
                .find_map(|item| match item {
                    Item::Text { markdown, .. } => Some(markdown.clone()),
                    _ => None,
                });
        let markdown = markdown.expect("the reply is shown");
        assert!(markdown.ends_with(FENCE));
        assert_eq!(markdown.chars().count(), 64 * 1024);
    }
}
