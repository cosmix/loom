//! Subagent sessions of an agy worker (NS5, NS7, NS8, NS9).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::super::machine::children::{child_id, child_title, ChildRun};
use super::super::model::NativeEvent;
use super::wire::PromptUsage;
use super::Action;

#[derive(Debug)]
struct Child {
    run: ChildRun,
    title: Option<String>,
    parent: Option<String>,
    cancel: bool,
}

impl Child {
    /// Whether the update is one to journal.
    fn apply_update(
        &mut self,
        seen: Option<ChildRun>,
        new_title: Option<String>,
        parsed_cancel: Option<bool>,
    ) -> bool {
        let before = self.run;
        self.run = match (seen, before) {
            // "unknown" ends no run.
            (Some(ChildRun::Announced), ChildRun::Running) => before,
            _ => seen.unwrap_or(before),
        };
        if let Some(cancel) = parsed_cancel {
            self.cancel = cancel;
        }
        let mut title_known = false;
        if self.title.is_none() && new_title.is_some() {
            self.title = new_title;
            title_known = true;
        }
        let ran_changed = (before == ChildRun::Running) != (self.run == ChildRun::Running);
        let ended_unseen = before == ChildRun::Announced && self.run == ChildRun::Ended;
        // A child not yet seen running has its title held: a second report that it
        // is not live would read as its end.
        ran_changed || ended_unseen || (title_known && self.run != ChildRun::Announced)
    }

    fn event(&self, id: String) -> NativeEvent {
        NativeEvent::Child {
            id,
            title: self.title.clone(),
            parent: self.parent.clone(),
            live: self.run == ChildRun::Running,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Children {
    known: BTreeMap<String, Child>,
    own_counted: BTreeSet<String>,
}

impl Children {
    /// Actions for one notification. `parent`: the worker's session id, empty
    /// before `session/new` answered; `turn`: the oldest outstanding prompt's turn id, and
    /// whether usage snapshots of that turn are journaled already (the worker's own
    /// per-call rows of the turn then count nothing);
    /// `lane`: the worker's (model, effort), written on its per-call `Usage` events.
    pub(super) fn on_notification(
        &mut self,
        parent: &str,
        turn: Option<(&str, bool)>,
        lane: (&str, &str),
        method: &str,
        params: &Value,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Vec<Action> {
        if method != "session/update" || parent.is_empty() {
            return Vec::new();
        }
        let Some(outer) = params.get("sessionId").and_then(Value::as_str) else {
            return Vec::new();
        };
        let is_parent = outer == parent;
        if !is_parent && !self.known.contains_key(outer) {
            return Vec::new();
        }
        let Some(update) = params.get("update") else {
            return Vec::new();
        };
        match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("subagent_update") => self.on_subagent_update(parent, outer, update, classify),
            Some("token_usage") => self.on_token_usage(is_parent, outer, turn, lane, update),
            _ => Vec::new(),
        }
    }

    /// Per-call usage of the worker's own session was persisted for `turn`: its usage
    /// snapshots (`acp/prompts.rs`) and its answer's figure (`acp/answers.rs`) count nothing.
    pub(super) fn own_calls_counted(&self, turn: &str) -> bool {
        self.own_counted.contains(turn)
    }

    /// Children that may still be running (not reported idle) whose `subagent_update` advertised `capabilities.cancel`,
    /// deepest descendants first and then by id.
    pub(super) fn cancellable_live(&self) -> Vec<String> {
        let mut live: Vec<(Reverse<usize>, &str)> = self
            .known
            .iter()
            .filter(|(_, child)| child.run != ChildRun::Ended && child.cancel)
            .map(|(id, _)| (Reverse(self.depth(id)), id.as_str()))
            .collect();
        live.sort_unstable();
        live.into_iter().map(|(_, id)| id.to_owned()).collect()
    }

    fn on_subagent_update(
        &mut self,
        parent: &str,
        outer: &str,
        update: &Value,
        classify: fn(Option<&str>, &str) -> bool,
    ) -> Vec<Action> {
        let Some(id) = update
            .get("sessionId")
            .and_then(Value::as_str)
            .and_then(child_id)
        else {
            return Vec::new();
        };
        if id == parent || id == outer {
            return Vec::new();
        }
        let mut actions = Vec::new();
        if is_throttled_failure(update, classify) {
            actions.push(Action::Persist(NativeEvent::Throttled {
                will_retry: false,
            }));
        }
        let events = self.upsert_child(parent, outer, id, update);
        actions.extend(events.into_iter().map(Action::Persist));
        actions
    }

    /// The events to journal for one update of the child `id`.
    fn upsert_child(
        &mut self,
        parent: &str,
        outer: &str,
        id: String,
        update: &Value,
    ) -> Vec<NativeEvent> {
        let new_title = update_title(update);
        let seen = parse_run(update);
        let parsed_cancel = parse_cancel(update);
        if let Some(child) = self.known.get_mut(&id) {
            let journal = child.apply_update(seen, new_title, parsed_cancel);
            return journal.then(|| child.event(id)).into_iter().collect();
        }
        let child = Child {
            run: seen.unwrap_or_default(),
            title: new_title,
            parent: (outer != parent).then(|| outer.to_owned()),
            cancel: parsed_cancel.unwrap_or(false),
        };
        // An end never seen running is two reports: the announcement, then the end.
        let reports = if child.run == ChildRun::Ended { 2 } else { 1 };
        let event = child.event(id.clone());
        self.known.insert(id, child);
        vec![event; reports]
    }

    fn on_token_usage(
        &mut self,
        is_parent: bool,
        outer: &str,
        turn: Option<(&str, bool)>,
        lane: (&str, &str),
        update: &Value,
    ) -> Vec<Action> {
        if is_parent && matches!(turn, Some((_, true))) {
            return Vec::new();
        }
        let Some(usage) = update.get("usage").and_then(disjoint) else {
            return Vec::new();
        };
        // A row of zeros states no call: the answer's figure still counts.
        let empty = usage.input + usage.cache_read + usage.cache_write + usage.output == 0;
        if is_parent && empty {
            return Vec::new();
        }
        if is_parent {
            if let Some((turn_id, _)) = turn {
                self.own_counted.insert(turn_id.to_owned());
            }
        }
        let turn_id = turn.map_or("idle", |(id, _)| id).to_owned();
        let model = update
            .get("model")
            .and_then(Value::as_str)
            .filter(|model| !model.is_empty())
            .unwrap_or(lane.0)
            .to_owned();
        vec![Action::Persist(NativeEvent::Usage {
            turn_id,
            model,
            effort: lane.1.to_owned(),
            input: usage.input,
            cache_read: usage.cache_read,
            cache_write: usage.cache_write,
            output: usage.output,
            thought: usage.thought,
            child: (!is_parent).then(|| outer.to_owned()),
        })]
    }

    fn depth<'a>(&'a self, mut id: &'a str) -> usize {
        let mut depth = 0;
        while let Some(parent) = self.known.get(id).and_then(|child| child.parent.as_deref()) {
            depth += 1;
            if depth >= self.known.len() {
                break;
            }
            id = parent;
        }
        depth
    }
}

fn update_title(update: &Value) -> Option<String> {
    update
        .get("title")
        .and_then(Value::as_str)
        .and_then(child_title)
        .or_else(|| {
            update
                .get("description")
                .and_then(Value::as_str)
                .and_then(child_title)
        })
}

/// Only `running` and `requires_action` (a turn waiting for an answer) show a child
/// running; `unknown` and no state say only that it may be.
fn parse_run(update: &Value) -> Option<ChildRun> {
    match update.get("state")?.get("state")?.as_str()? {
        "running" | "requires_action" => Some(ChildRun::Running),
        "unknown" => Some(ChildRun::Announced),
        "idle" => Some(ChildRun::Ended),
        _ => None,
    }
}

fn parse_cancel(update: &Value) -> Option<bool> {
    let caps = update.get("capabilities")?.as_object()?;
    Some(caps.get("cancel").is_some_and(Value::is_object))
}

fn is_throttled_failure(update: &Value, classify: fn(Option<&str>, &str) -> bool) -> bool {
    let Some(state) = update.get("state") else {
        return false;
    };
    if state.get("state").and_then(Value::as_str) != Some("idle")
        || state.get("stopReason").and_then(Value::as_str) != Some("error")
    {
        return false;
    }
    let Some(error) = state.get("error") else {
        return false;
    };
    let code = error
        .get("code")
        .and_then(Value::as_number)
        .map(ToString::to_string);
    let message = error.get("message").and_then(Value::as_str);
    if code.is_none() && message.is_none() {
        return false;
    }
    classify(code.as_deref(), message.unwrap_or(""))
}

/// Takes inclusive per-call ACP counts apart into loom's disjoint `PromptUsage`
/// fields so `input + cache_read + cache_write + output == totalTokens` and
/// `thought <= output`.
fn disjoint(usage: &Value) -> Option<PromptUsage> {
    let total = usage.get("totalTokens").and_then(Value::as_u64)?;
    let part = |name: &str| usage.get(name).and_then(Value::as_u64);
    let output = part("outputTokens")
        .or_else(|| part("inputTokens").map(|input| total.saturating_sub(input)))
        .unwrap_or(0)
        .min(total);
    let rest = total - output;
    let cache_read = part("cachedReadTokens").unwrap_or(0).min(rest);
    let rest = rest - cache_read;
    let cache_write = part("cachedWriteTokens").unwrap_or(0).min(rest);
    let input = rest - cache_write;
    let thought = part("thoughtTokens").unwrap_or(0).min(output);
    Some(PromptUsage {
        input,
        cache_read,
        cache_write,
        output,
        thought,
    })
}

#[cfg(test)]
#[path = "children_tests.rs"]
mod tests;
