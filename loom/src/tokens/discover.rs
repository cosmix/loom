//! The files each stage's agents write: the Claude transcript of every stage
//! session, the subagent transcripts beside it, the Codex rollouts of the
//! stage's native workers and, for its agy workers, the invocation journal
//! (see [`super::discover_agy`]).

use super::accumulate::{NativeUnit, StageAgents};
use super::children::StageThread;
use super::discover_native::native_sources;
use super::model::AgentKind;
use super::run_evidence::{RunEvidence, SessionRuns};
use crate::agent_state::is_safe_id;
use crate::context::untrusted::inline_safe;
use crate::fs::work_dir::WorkDir;
use crate::models::session::Session;
use crate::provider_data::claude_sidecar::read_sidecar;
use crate::provider_data::codex_discovery::{codex_root, collect_jsonl, CodexDiscovery};
use crate::provider_data::ledger::StartedAgentTypeIndex;
use crate::provider_data::resolve::{agent_id_from_path, list_agent_files};
use crate::provider_data::sessions::load_all_sessions;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) const MAIN_PREFIX: &str = "main-";
pub(crate) const CODEX_PREFIX: &str = "codex-";
/// How long after a first miss a Codex thread is looked for again; the delay
/// doubles with each further miss.
pub(super) const MISS_RETRY_BASE_SECS: i64 = 5;
/// The longest delay between two lookups of a thread without a rollout.
pub(super) const MISS_RETRY_MAX_SECS: i64 = 60;
/// Length of the `YYYY-MM-DDThh-mm-ss` timestamp in a rollout file name.
const ROLLOUT_TIMESTAMP_LEN: usize = 19;

/// One file to read, and the agent its usage belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Source {
    pub(super) stage_id: String,
    /// The agent's checkpoint key: `main-<session uuid>`, the subagent id,
    /// `codex-<thread id>` or `agy-<session id>`.
    pub(super) key: String,
    pub(super) kind: AgentKind,
    pub(super) path: String,
    pub(super) agent_type: Option<String>,
    /// For a subagent source: the agent id its sidecar names as its spawner.
    pub(super) parent: Option<String>,
    /// For a codex or agy source: the native worker unit whose thread or session it is.
    pub(super) unit: Option<NativeUnit>,
    /// For a native worker's child thread: when the child started. Rows stamped
    /// before it replay history and set the baseline without counting.
    pub(super) not_before: Option<DateTime<Utc>>,
    /// What loom recorded of the agent's latest run; `None` when nothing did.
    pub(super) run: Option<RunEvidence>,
    /// For a subagent source: its session is over, so `run` is final.
    pub(super) session_over: bool,
}

/// Where a Codex thread's rollout was found, or when it was last looked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ThreadLookup {
    pub(super) rollout: Option<String>,
    pub(super) checked_at: i64,
    /// How many lookups in a row found no rollout.
    #[serde(default)]
    pub(super) misses: u32,
}

/// Every source of every stage. `threads` caches rollout lookups between
/// passes; the Codex sessions root (`codex_sessions_root`, else
/// `<codex root>/sessions` and `<codex root>/archived_sessions`) is walked at
/// most once, and only for threads not looked up yet or whose retry delay has
/// passed: [`MISS_RETRY_BASE_SECS`] after a first miss, doubling to
/// [`MISS_RETRY_MAX_SECS`]. A file reached twice (two session records naming
/// one transcript) is read for one agent. `known` are the agents by stage id as
/// the last pass left them.
pub(super) fn discover(
    work_root: &Path,
    codex_sessions_root: Option<&Path>,
    threads: &mut BTreeMap<String, ThreadLookup>,
    known: &BTreeMap<String, StageAgents>,
    now: i64,
) -> Result<Vec<Source>> {
    let mut sessions = load_all_sessions(&WorkDir::new(work_root)?)?;
    sessions.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    let mut sources = claude_sources(work_root, &sessions, known, now);
    let stages: BTreeSet<&str> = sessions
        .iter()
        .filter_map(|s| s.stage_id.as_deref())
        .filter(|stage| is_safe_id(stage))
        .collect();
    let sessions = sessions.iter().map(|s| (s.id.as_str(), s)).collect();
    let native = native_sources(work_root, &stages, &sessions, now);
    resolve_threads(threads, &native.threads, codex_sessions_root, now);
    let codex = native
        .threads
        .into_iter()
        .filter_map(|thread| codex_source(thread, threads));
    sources.extend(codex.chain(native.agy).map(|source| {
        Source {
            run: native
                .runs
                .get(&(source.stage_id.clone(), source.key.clone()))
                .copied(),
            ..source
        }
    }));
    let mut paths = HashSet::new();
    let mut keys = HashSet::new();
    sources.retain(|s| {
        paths.insert(s.path.clone()) && keys.insert((s.stage_id.clone(), s.key.clone()))
    });
    Ok(sources)
}

/// Main and subagent transcripts of every session record with a safe stage id
/// and a transcript path, oldest session first. A handed-off stage has several
/// records; each counts, and a transcript two of them name is listed once.
fn claude_sources(
    work_root: &Path,
    sessions: &[Session],
    known: &BTreeMap<String, StageAgents>,
    now: i64,
) -> Vec<Source> {
    let index = StartedAgentTypeIndex::load(Some(work_root));
    // Of the records naming one transcript, the newest says whether it still runs.
    let newest: HashMap<&str, &Session> = sessions
        .iter()
        .filter_map(|session| Some((session.transcript_path.as_deref()?, session)))
        .collect();
    let mut sources = Vec::new();
    let mut listed = HashSet::new();
    for session in sessions {
        let (Some(stage_id), Some(transcript)) = (
            session.stage_id.as_deref(),
            session.transcript_path.as_deref(),
        ) else {
            continue;
        };
        if is_safe_id(stage_id) && listed.insert(transcript) {
            let runs = |parent: &str| {
                let known = known.get(stage_id);
                SessionRuns::new(work_root, stage_id, newest[transcript], parent, known, now)
            };
            session_sources(stage_id, transcript, &index, runs, &mut sources);
        }
    }
    sources
}

/// One session's main transcript and the `agent-<id>.jsonl` files under
/// `<transcript dir>/<stem>/subagents/`, each with the spawning agent its
/// sidecar names and what `runs` reads for the stem says of its run. Files
/// whose stem or agent id fails `is_safe_id` are skipped.
fn session_sources<'a>(
    stage_id: &str,
    transcript: &str,
    index: &StartedAgentTypeIndex,
    runs: impl FnOnce(&str) -> SessionRuns<'a>,
    sources: &mut Vec<Source>,
) {
    let path = Path::new(transcript);
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    if !is_safe_id(stem) {
        return;
    }
    let mut runs = runs(stem);
    sources.extend(main_source(stage_id, transcript).map(|source| Source {
        run: runs.main(),
        ..source
    }));
    for file in list_agent_files(&path.with_file_name(stem).join("subagents")) {
        let agent_id = agent_id_from_path(&file);
        let agent_type = index
            .get_metadata(&agent_id, stem)
            .map(|metadata| inline_safe(&metadata.agent_type));
        // One bounded read per subagent file per pass. Revisit when a pass over
        // a plan's recorded sessions takes visibly longer.
        let parent = read_sidecar(&file).and_then(|sidecar| sidecar.parent_agent_id);
        let source = subagent_source(stage_id, &agent_id, &file, agent_type, parent);
        sources.extend(source.map(|source| Source {
            run: runs.subagent(&agent_id, &file),
            session_over: runs.over(),
            ..source
        }));
    }
}

/// The source of the main transcript `transcript` of `stage_id`; `None` when
/// its file stem is not a safe id.
pub(super) fn main_source(stage_id: &str, transcript: &str) -> Option<Source> {
    let stem = Path::new(transcript).file_stem()?.to_str()?;
    is_safe_id(stem).then(|| Source {
        stage_id: stage_id.to_owned(),
        key: format!("{MAIN_PREFIX}{stem}"),
        kind: AgentKind::Main,
        path: transcript.to_owned(),
        agent_type: None,
        parent: None,
        unit: None,
        not_before: None,
        run: None,
        session_over: false,
    })
}

/// The source of subagent `agent_id`'s transcript `path`; `None` when the id
/// is not safe or the path is not UTF-8.
pub(super) fn subagent_source(
    stage_id: &str,
    agent_id: &str,
    path: &Path,
    agent_type: Option<String>,
    parent: Option<String>,
) -> Option<Source> {
    let path = path.to_str().filter(|_| is_safe_id(agent_id))?;
    Some(Source {
        stage_id: stage_id.to_owned(),
        key: agent_id.to_owned(),
        kind: AgentKind::Subagent,
        path: path.to_owned(),
        agent_type,
        parent,
        unit: None,
        not_before: None,
        run: None,
        session_over: false,
    })
}

/// Looks every thread of `stage_threads` without a rollout up in one walk of
/// the sessions root, when any of them is due. A rollout is the file `rollout-<timestamp>-<thread id>.jsonl` whose
/// whole thread id matches; a thread without one is recorded as a miss at
/// `now` and is due again after [`miss_retry_secs`]. A running macOS native
/// worker writes its rollout in its private Codex home, which no index names,
/// so it is a miss until the boundary's reclaim moves the rollout here
/// (`native_worker::boundary::private_root`); the backoff finds it within
/// [`MISS_RETRY_MAX_SECS`] of that, and the final pass retries every miss.
pub(super) fn resolve_threads(
    threads: &mut BTreeMap<String, ThreadLookup>,
    stage_threads: &[StageThread],
    sessions_root: Option<&Path>,
    now: i64,
) {
    let due = stage_threads.iter().any(|StageThread { thread_id, .. }| {
        threads.get(thread_id).is_none_or(|lookup| {
            // `checked_at` comes from the checkpoint file: a future value
            // (planted, or the clock stepped back) counts as due, and the
            // difference saturates.
            lookup.rollout.is_none()
                && (lookup.checked_at > now
                    || now.saturating_sub(lookup.checked_at) >= miss_retry_secs(lookup.misses))
        })
    });
    if !due {
        return;
    }
    // One walk serves every thread still without a rollout, so their retry
    // schedules stay aligned and the walk runs once per delay, not once per
    // thread.
    let rollouts = rollout_files(sessions_root);
    let by_thread = rollouts_by_thread(&rollouts);
    for StageThread { thread_id, .. } in stage_threads {
        if threads.get(thread_id).is_some_and(|l| l.rollout.is_some()) {
            continue;
        }
        let rollout = by_thread
            .get(thread_id.as_str())
            .map(|path| (*path).to_owned());
        let misses = match rollout {
            Some(_) => 0,
            None => threads
                .get(thread_id)
                .map_or(0, |lookup| lookup.misses)
                .saturating_add(1),
        };
        let lookup = ThreadLookup {
            rollout,
            checked_at: now,
            misses,
        };
        threads.insert(thread_id.to_owned(), lookup);
    }
}

/// The delay before a thread missed `misses` times in a row is looked up
/// again.
fn miss_retry_secs(misses: u32) -> i64 {
    // `misses` comes from the checkpoint file, so the shift is bounded.
    let doublings = misses.saturating_sub(1).min(32);
    (MISS_RETRY_BASE_SECS << doublings).min(MISS_RETRY_MAX_SECS)
}

/// The first rollout path of each thread id the files name.
fn rollouts_by_thread(rollouts: &[PathBuf]) -> HashMap<&str, &str> {
    let mut by_thread = HashMap::new();
    for path in rollouts {
        if let (Some(thread), Some(path)) = (rollout_thread_id(path), path.to_str()) {
            by_thread.entry(thread).or_insert(path);
        }
    }
    by_thread
}

/// The thread id of a rollout file named
/// `rollout-<YYYY-MM-DDThh-mm-ss>-<thread id>.jsonl`. The fixed-width
/// timestamp is what separates the thread id from the rest of the name: the
/// id itself contains hyphens, so matching on a `-<id>.jsonl` suffix would
/// also accept a short id equal to the last segment of another thread's id.
pub(super) fn rollout_thread_id(path: &Path) -> Option<&str> {
    let name = path.file_name()?.to_str()?;
    let rest = name.strip_prefix("rollout-")?.strip_suffix(".jsonl")?;
    let (timestamp, thread) = rest.split_at_checked(ROLLOUT_TIMESTAMP_LEN)?;
    if !is_rollout_timestamp(timestamp) {
        return None;
    }
    thread.strip_prefix('-').filter(|thread| !thread.is_empty())
}

fn is_rollout_timestamp(text: &str) -> bool {
    text.len() == ROLLOUT_TIMESTAMP_LEN
        && text.bytes().enumerate().all(|(index, byte)| match index {
            4 | 7 | 13 | 16 => byte == b'-',
            10 => byte == b'T',
            _ => byte.is_ascii_digit(),
        })
}

/// Every `.jsonl` file under `sessions_root`, else under the Codex root's
/// `sessions` and then `archived_sessions`, so that a thread named by both
/// resolves to the live rollout.
pub(super) fn rollout_files(sessions_root: Option<&Path>) -> Vec<PathBuf> {
    let roots = match sessions_root {
        Some(root) => vec![root.to_path_buf()],
        None => codex_root(None)
            .map(|root| vec![root.join("sessions"), root.join("archived_sessions")])
            .unwrap_or_default(),
    };
    let mut found = CodexDiscovery::default();
    for root in roots.iter().filter(|root| root.is_dir()) {
        collect_jsonl(root, &mut found);
    }
    found.files
}

pub(super) fn codex_source(
    thread: StageThread,
    threads: &BTreeMap<String, ThreadLookup>,
) -> Option<Source> {
    let path = threads.get(&thread.thread_id)?.rollout.clone()?;
    Some(Source {
        stage_id: thread.stage_id,
        key: format!("{CODEX_PREFIX}{}", thread.thread_id),
        kind: AgentKind::Codex,
        path,
        agent_type: None,
        parent: None,
        unit: Some(thread.unit),
        not_before: thread.not_before,
        run: None,
        session_over: false,
    })
}

#[cfg(test)]
#[path = "discover_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "discover_native_tests.rs"]
mod native_tests;

#[cfg(test)]
#[path = "discover_children_tests.rs"]
mod children_tests;

#[cfg(test)]
mod contract_tests;
