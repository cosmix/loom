//! The planner token pass's input: the chat session's transcripts.

use crate::plan_session::bridge::registry::read_agent_meta;
use crate::plan_session::bridge::Bridge;
use crate::tokens::PlannerGroup;

/// The chat session's group, or none while there is no chat or no main transcript yet. Every
/// subagent transcript counts, a teammate's too (the table lists teammates); an agent's type
/// comes from its meta file. Takes the bridge's lock only through the two calls below.
pub(super) fn chat_groups(bridge: &Bridge) -> Vec<PlannerGroup> {
    bridge
        .chat_session_id()
        .and_then(|id| group(bridge, id))
        .into_iter()
        .collect()
}

pub(super) fn session_groups(bridge: &Bridge) -> Vec<PlannerGroup> {
    bridge
        .sessions()
        .into_iter()
        .filter(|(_, kind, _)| *kind != crate::plan_session::kind::SessionKind::Summary)
        .filter_map(|(id, _, _)| group(bridge, id))
        .collect()
}

fn group(bridge: &Bridge, id: String) -> Option<PlannerGroup> {
    let transcripts = bridge.transcripts(&id)?;
    let main = transcripts.main?;
    let subagents = transcripts
        .subagents
        .into_iter()
        .map(|(agent, path)| {
            let meta = path
                .parent()
                .and_then(|dir| read_agent_meta(dir, &agent))
                .unwrap_or_default();
            (agent, path, meta.agent_type)
        })
        .collect();
    Some(PlannerGroup {
        id,
        main,
        subagents,
    })
}
