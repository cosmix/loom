//! Advisory definition sites for a search: when an `rg`/`grep` command or a
//! Grep tool call searches for one identifier the source graph defines, the
//! answer names where it is defined, once per identifier per agent. The
//! search always runs: this guard never blocks, denies or rewrites a call.

pub(in crate::hooks::guard) mod pattern;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::session_ledger;
use crate::hooks::guard::verdict::{Unparsed, Verdict};
use crate::map::quick::{self, Definition};

pub(crate) const NAME: &str = "graph-answer";

/// The tools whose calls this guard reads.
pub(crate) const TOOLS: &[&str] = &["Bash", "Grep"];

/// How long the lookup may take before the guard gives up and stays silent.
/// It must stay far below the guard watchdog (`deadline::GUARD_DEADLINE`).
const LOOKUP_BOUND: Duration = Duration::from_secs(1);

/// How long the guard waits for another call holding the ledger lock before
/// it stays silent. The lock is held only to read and append one small file.
const LEDGER_LOCK_WAIT: Duration = Duration::from_millis(200);

/// More definitions than this mean a common word the graph cannot
/// disambiguate; the lookup asks for one more to detect it.
const MAX_DEFINITIONS: usize = 8;

type Lookup = fn(&Path, &str, usize) -> Option<Vec<Definition>>;

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    // A direct call, not the function item as a value: the source graph
    // records call edges, and `loom hook run graph-answer` reaches
    // `definitions` through this one.
    let lookup: Lookup = |root, name, limit| quick::definitions(root, name, limit);
    Ok(answer(ctx, lookup, LOOKUP_BOUND))
}

/// The verdict with an injectable lookup and bound.
fn answer(ctx: &Context, lookup: Lookup, bound: Duration) -> Verdict {
    let Some(name) = searched_identifier(ctx) else {
        return Verdict::Allow;
    };
    let ledger = session_ledger::ledger_file(ctx, "symbols");
    if session_ledger::count(&ledger, &name) > 0 {
        return Verdict::Allow;
    }
    let Some(root) = search_root(ctx) else {
        return Verdict::Allow;
    };
    let Some(definitions) = bounded_lookup(lookup, root, name.clone(), bound) else {
        return Verdict::Allow;
    };
    if definitions.is_empty() || definitions.len() > MAX_DEFINITIONS {
        return Verdict::Allow;
    }
    // The count above runs before a lookup that takes most of a second, so
    // concurrent calls for one name all pass it: only the call that appends
    // the row under the ledger lock answers.
    if !session_ledger::append_once(&ledger, &[&name], LEDGER_LOCK_WAIT) {
        return Verdict::Allow;
    }
    Verdict::Warn(message(&name, &definitions))
}

/// The first identifier the call searches for: the Grep tool's pattern, or
/// the pattern of the first `rg`/`grep` command that names one. An
/// unparseable command searches for nothing.
fn searched_identifier(ctx: &Context) -> Option<String> {
    match ctx.tool_name() {
        "Grep" => pattern::identifier(ctx.grep_pattern()?).map(str::to_owned),
        "Bash" => {
            let commands = &ctx.parse().ok()?.commands;
            (0..commands.len())
                .filter_map(|index| pattern::search_pattern(commands, index))
                .find_map(pattern::identifier)
                .map(str::to_owned)
        }
        _ => None,
    }
}

/// The directory the search runs in: the payload's absolute `cwd`, else the
/// hook process's own directory.
fn search_root(ctx: &Context) -> Option<PathBuf> {
    ctx.cwd()
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute() && dir.is_dir())
        .or_else(|| ctx.process_dir().map(Path::to_path_buf))
}

/// `lookup` on a worker thread, waited for at most `bound`. A lookup still
/// running at the bound is abandoned; the process exits without joining it.
fn bounded_lookup(
    lookup: Lookup,
    root: PathBuf,
    name: String,
    bound: Duration,
) -> Option<Vec<Definition>> {
    let (sender, receiver) = mpsc::sync_channel(1);
    let spawned = std::thread::Builder::new()
        .name("graph-answer-lookup".to_string())
        .spawn(move || {
            let _ = sender.send(lookup(&root, &name, MAX_DEFINITIONS + 1));
        });
    if spawned.is_err() {
        return None;
    }
    receiver.recv_timeout(bound).ok().flatten()
}

fn message(name: &str, definitions: &[Definition]) -> String {
    let sites = definitions
        .iter()
        .map(|definition| {
            format!(
                "{}:{} ({})",
                definition.path, definition.line, definition.kind
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "Source graph: {name} is defined at {sites}. Callers and importers: loom map --impact {name}. This search still runs; rg stays right for literal text."
    )
}
