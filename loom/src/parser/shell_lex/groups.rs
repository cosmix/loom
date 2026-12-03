//! `Command::groups`: the closers of the groups and subshells enclosing each
//! command.

use std::cmp::Reverse;
use std::collections::HashMap;

use super::{Command, ParseError};

/// The most groups and subshells one command may sit inside, in its own
/// script. Each command stores every enclosing closer, so the output grows
/// with commands times nesting: without this bound a megabyte of `if a; then`
/// would hold gigabytes of group lists. Past it the parse fails, and every
/// guard blocks the command as unparsed rather than reading it partially.
/// Hand-written scripts stay far below it.
pub(super) const MAX_GROUP_NESTING: usize = 64;

/// A `(..)` subshell and its closer: the wordless command at the enclosing
/// depth that carries the redirects and separator after its `)`.
#[derive(Clone, Copy)]
pub(super) struct Subshell {
    pub scope: usize,
    /// The index of the first command after the `(`.
    pub start: usize,
    pub closer: usize,
    /// The closer pipes, redirects or detaches the subshell. Any other closer
    /// only links its body to the groups around it and is then dropped.
    pub kept: bool,
}

/// List, for each command, the closers of the groups and subshells enclosing
/// it in its own script, innermost first, then drop the closers that carry
/// nothing. A closer is not inside its own group; the command that opens a
/// group is.
pub(super) fn assign_groups(
    commands: &mut Vec<Command>,
    scopes: &[usize],
    subshells: &[Subshell],
) -> Result<(), ParseError> {
    assign_brace_groups(commands, scopes)?;
    add_subshells(commands, scopes, subshells)?;
    drop_bare_closers(commands, subshells);
    Ok(())
}

/// Pair group openers with closers at one depth of one script. A command
/// opens one group per opener word it starts with (`{ if a` opens two).
fn assign_brace_groups(commands: &mut [Command], scopes: &[usize]) -> Result<(), ParseError> {
    let kinds: Vec<Option<GroupKind>> = commands.iter().map(group_kind).collect();
    let key = |i: usize, commands: &[Command]| (scopes[i], commands[i].depth);
    // The closer of each opened group, numbered in source order.
    let mut closer_of: Vec<Option<usize>> = Vec::new();
    let mut open: HashMap<(usize, u8), Vec<usize>> = HashMap::new();
    for (i, kind) in kinds.iter().enumerate() {
        let stack = open.entry(key(i, commands)).or_default();
        match kind {
            Some(GroupKind::Open(count)) => {
                stack.extend(closer_of.len()..closer_of.len() + count);
                closer_of.resize(closer_of.len() + count, None);
            }
            Some(GroupKind::Close) => {
                if let Some(group) = stack.pop() {
                    closer_of[group] = Some(i);
                }
            }
            None => {}
        }
    }
    open.clear();
    let mut next = 0;
    for (i, kind) in kinds.iter().enumerate() {
        let stack = open.entry(key(i, commands)).or_default();
        match kind {
            Some(GroupKind::Open(count)) => {
                stack.extend(next..next + count);
                next += count;
            }
            Some(GroupKind::Close) => {
                stack.pop();
            }
            None => {}
        }
        if stack.len() > MAX_GROUP_NESTING {
            return Err(ParseError::NestedTooDeep);
        }
        let groups = stack
            .iter()
            .rev()
            .filter_map(|&group| closer_of[group])
            .collect();
        commands[i].groups = groups;
    }
    Ok(())
}

/// Give each command in a subshell body the body's closer and everything
/// enclosing that closer. Only the innermost subshell is consulted: its
/// closer sits inside every outer one and already holds their closers, so
/// each command costs its own nesting depth. A closer comes after its body,
/// so walking backwards finishes every closer before its body reads it.
/// Groups and subshells nest, so ascending closer indices are innermost first.
fn add_subshells(
    commands: &mut [Command],
    scopes: &[usize],
    subshells: &[Subshell],
) -> Result<(), ParseError> {
    if subshells.is_empty() {
        return Ok(());
    }
    let innermost = innermost_subshells(scopes, subshells);
    for (i, subshell) in innermost.iter().enumerate().rev() {
        let Some(&Subshell { closer, .. }) = subshell.map(|s| &subshells[s]) else {
            continue;
        };
        let mut groups = std::mem::take(&mut commands[i].groups);
        groups.push(closer);
        groups.extend_from_slice(&commands[closer].groups);
        groups.sort_unstable();
        groups.dedup();
        if groups.len() > MAX_GROUP_NESTING {
            return Err(ParseError::NestedTooDeep);
        }
        commands[i].groups = groups;
    }
    Ok(())
}

/// For each command, the index into `subshells` of the innermost subshell
/// whose body holds it in its own script, found in one sweep with a stack of
/// open subshells per script. A closer is outside its own subshell.
fn innermost_subshells(scopes: &[usize], subshells: &[Subshell]) -> Vec<Option<usize>> {
    let len = scopes.len();
    let mut starting: Vec<Vec<usize>> = vec![Vec::new(); len];
    let mut closing: Vec<Option<usize>> = vec![None; len];
    for (s, subshell) in subshells.iter().enumerate() {
        closing[subshell.closer] = Some(s);
        if subshell.start < subshell.closer {
            starting[subshell.start].push(s);
        }
    }
    let mut open: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut innermost = vec![None; len];
    for i in 0..len {
        if let Some(s) = closing[i].filter(|&s| subshells[s].start < i) {
            open.entry(subshells[s].scope).or_default().pop();
        }
        let starts = &mut starting[i];
        starts.sort_unstable_by_key(|&s| Reverse(subshells[s].closer));
        for &s in starts.iter() {
            open.entry(subshells[s].scope).or_default().push(s);
        }
        innermost[i] = open.get(&scopes[i]).and_then(|stack| stack.last().copied());
    }
    innermost
}

/// Remove the closers that are not kept, renumber every group list and
/// recount the nested commands.
fn drop_bare_closers(commands: &mut Vec<Command>, subshells: &[Subshell]) {
    let mut dropped = vec![false; commands.len()];
    for subshell in subshells.iter().filter(|subshell| !subshell.kept) {
        dropped[subshell.closer] = true;
    }
    let mut next = 0;
    let renumbered: Vec<Option<usize>> = dropped
        .iter()
        .map(|&drop| {
            (!drop).then(|| {
                next += 1;
                next - 1
            })
        })
        .collect();
    // Dropped closers up to each index, to recount the nested commands.
    let mut dropped_before = vec![0usize; dropped.len() + 1];
    for (i, &drop) in dropped.iter().enumerate() {
        dropped_before[i + 1] = dropped_before[i] + usize::from(drop);
    }
    for (i, command) in commands.iter_mut().enumerate() {
        let end = i + 1 + command.nested;
        command.nested -= dropped_before[end] - dropped_before[i + 1];
    }
    let mut index = 0;
    commands.retain(|_| {
        index += 1;
        !dropped[index - 1]
    });
    for command in commands.iter_mut() {
        command.groups = command
            .groups
            .iter()
            .filter_map(|&closer| renumbered[closer])
            .collect();
    }
}

#[derive(Clone, Copy)]
enum GroupKind {
    /// The command opens this many groups.
    Open(usize),
    Close,
}

/// Whether the command opens or closes groups: the opener words in its
/// leading run of keywords, or a closer as its first unquoted word after
/// any `then do else elif !`.
fn group_kind(command: &Command) -> Option<GroupKind> {
    let mut opens = 0;
    for word in &command.words {
        let value = if word.quoted { "" } else { word.value.as_str() };
        match value {
            "then" | "do" | "else" | "elif" | "!" => {}
            "{" | "if" | "for" | "while" | "until" | "case" | "select" => opens += 1,
            "}" | "fi" | "done" | "esac" if opens == 0 => return Some(GroupKind::Close),
            _ => break,
        }
        if matches!(value, "for" | "case" | "select") {
            break;
        }
    }
    (opens > 0).then_some(GroupKind::Open(opens))
}
