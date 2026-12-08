//! Which agent spawned which, as a stage's flow publishes it, and the lane
//! order that follows. The stored parent ids come from untrusted files, so both
//! are computed iteratively, in one visit per agent.

use super::accumulate::{AgentState, StageAgents};
use super::model::AgentKind;
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// An agent key and its state.
pub(super) type Row<'a> = (&'a str, &'a AgentState);

/// Child key to parent key. An entry exists when both are subagents of the
/// stage, their transcripts lie in one directory (one Claude session), and the
/// child is on no parent cycle. A self-parent is a cycle of one; an agent whose
/// parent is on a cycle keeps that parent.
pub(super) fn effective_parents(agents: &StageAgents) -> HashMap<&str, &str> {
    let mut parents = session_parents(agents);
    for key in cycle_members(&parents) {
        parents.remove(key);
    }
    parents
}

/// `base` with the rows that have no parent kept in their order, and each child
/// directly after its parent and that parent's earlier children; siblings keep
/// their order in `base`. `parents` is [`effective_parents`] of the same
/// agents: without cycles, every row is returned exactly once.
pub(super) fn preorder<'a>(base: Vec<Row<'a>>, parents: &HashMap<&str, &str>) -> Vec<Row<'a>> {
    let count = base.len();
    let mut roots = Vec::new();
    let mut children: HashMap<&str, Vec<Row<'a>>> = HashMap::new();
    for row in base {
        match parents.get(row.0) {
            Some(parent) => children.entry(parent).or_default().push(row),
            None => roots.push(row),
        }
    }
    let mut stack: Vec<Row<'a>> = roots.into_iter().rev().collect();
    let mut ordered = Vec::with_capacity(count);
    while let Some(row) = stack.pop() {
        ordered.push(row);
        if let Some(spawned) = children.remove(row.0) {
            stack.extend(spawned.into_iter().rev());
        }
    }
    ordered
}

/// The parent each subagent stores, when it names a subagent of the same
/// session. A stage can hold several sessions, so the stage's agent map alone
/// does not settle that.
fn session_parents(agents: &StageAgents) -> HashMap<&str, &str> {
    agents
        .iter()
        .filter(|(_, agent)| agent.kind == AgentKind::Subagent)
        .filter_map(|(key, agent)| {
            let parent = agent.parent.as_deref()?;
            let spawner = agents.get(parent)?;
            let valid =
                spawner.kind == AgentKind::Subagent && session_dir(spawner) == session_dir(agent);
            valid.then_some((key.as_str(), parent))
        })
        .collect()
}

/// The directory of the agent's transcript: one per Claude session.
fn session_dir(agent: &AgentState) -> Option<&Path> {
    Path::new(&agent.file.path).parent()
}

/// The keys of `parents` that following parents from them returns to.
fn cycle_members<'a>(parents: &HashMap<&'a str, &'a str>) -> Vec<&'a str> {
    let mut visited = HashSet::new();
    let mut looped = Vec::new();
    for start in parents.keys().copied() {
        let mut walk = Vec::new();
        let mut next = Some(start);
        while let Some(key) = next.filter(|key| visited.insert(*key)) {
            walk.push(key);
            next = parents.get(key).copied();
        }
        // The walk ended at a root, at an agent an earlier walk settled, or
        // back on itself: only the last closes a cycle.
        if let Some(at) = next.and_then(|back| walk.iter().position(|key| *key == back)) {
            looped.extend_from_slice(&walk[at..]);
        }
    }
    looped
}

#[cfg(test)]
#[path = "flow_tree_tests.rs"]
mod tests;
