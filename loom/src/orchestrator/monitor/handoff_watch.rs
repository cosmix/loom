//! Recovering a handoff from the handoff DOCUMENT rather than the stage file.
//!
//! A worktree session runs sandboxed: it may write `.loom/work/handoffs` but not
//! `.loom/work/stages`. So when an agent hits its context ceiling and runs
//! `loom handoff --trigger ceiling`, the document lands and the
//! `Executing -> NeedsHandoff` transition does not. Everything downstream of
//! the status — [`super::budget_latch::needs_handoff_event`], the takedown,
//! the re-queue — is level-triggered on that status, so none of it ever armed
//! and the stage sat `Executing` behind an agent that had already stopped.
//!
//! The document is the signal the sandbox does allow, so the daemon reads it
//! directly. A document is a takedown request only when it carries
//! [`HandoffOrigin::AgentCeiling`]: precompact, session_end and manual
//! documents record context for a session that is still working, and the
//! daemon's own advisory snapshots carry their own origins. Acting on those
//! would kill a healthy agent every time it compacted.
//!
//! # Cost
//!
//! This runs once per poll tick (5 s). Successfully inspected artifacts are
//! immutable and cached by filename. Failed or incomplete reads retry with
//! bounded backoff; a failed read cannot become a permanent negative result.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

use crate::fs::safe_read::read_bounded;
use crate::handoff::HandoffOrigin;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageStatus};
use crate::parser::frontmatter::split_frontmatter_raw;
use crate::stage_service::ownership::matches_owner;

use super::ceiling::writer_works_through_wait;
use super::events::MonitorEvent;

/// The largest document inspected. The whole document is read (and cached by
/// filename once inspected), so a frontmatter that carries a long stage
/// `goals` text still closes and parses; only a document past this size, or
/// one whose frontmatter has not closed yet, is retried.
const MAX_HANDOFF_BYTES: usize = 1024 * 1024;
const MAX_RETRY_BACKOFF_EXPONENT: u32 = 4;

/// The takedown a handoff document asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct TakedownRequest {
    session_id: String,
    stage_id: String,
}

/// The frontmatter fields this watch reads. Deliberately a subset of
/// `HandoffV2`: a document missing unrelated fields still names its session
/// perfectly well, and failing to parse it would lose a real request.
#[derive(Debug, Deserialize)]
struct HandoffFrontmatter {
    session_id: String,
    stage_id: String,
    #[serde(default)]
    origin: Option<HandoffOrigin>,
}

/// A successfully inspected immutable document, or a read to retry.
enum DocumentState {
    NonRequest,
    Request,
    Retry { failures: u32, next_poll: u64 },
}

/// Per-filename memory of handoff documents and their takedown requests.
#[derive(Default)]
pub(super) struct HandoffWatch {
    examined: HashMap<String, DocumentState>,
    requests: HashSet<(String, String)>,
    poll: u64,
    #[cfg(test)]
    directory_reads: u64,
}

impl HandoffWatch {
    /// The `SessionNeedsHandoff` a handoff document asks for, if one does.
    ///
    /// Only for a stage still `Executing` (or, for its contract writer,
    /// `WaitingForInput`) and still naming this session: a stage already in `NeedsHandoff` belongs to the status-triggered path,
    /// and re-emitting there would duplicate its work for nothing.
    ///
    /// Re-emit while the stage still executes and names the session. A writer
    /// that survives its takedown needs another request from this watch. A
    /// failed stage-session takedown retries through `NeedsHandoff`.
    pub(super) fn needs_handoff_from_document(
        &self,
        session: &Session,
        stages: &[Stage],
    ) -> Option<MonitorEvent> {
        let stage_id = session.stage_id.as_deref()?;
        if !stage_is_executing_for(stages, stage_id, session) {
            return None;
        }

        self.requested(stage_id, &session.id)
            .then(|| MonitorEvent::SessionNeedsHandoff {
                session_id: session.id.clone(),
                stage_id: stage_id.to_string(),
            })
    }

    /// Whether an inspected document asks for this session's takedown.
    pub(super) fn requested(&self, stage_id: &str, session_id: &str) -> bool {
        self.requests
            .contains(&(stage_id.to_string(), session_id.to_string()))
    }

    /// What a contract writer that ended unfrozen asks of the daemon: a
    /// continuation when it filed a ceiling handoff first, else a charged
    /// replacement.
    pub(super) fn ended_writer_event(&self, stage_id: String, session_id: String) -> MonitorEvent {
        if self.requested(&stage_id, &session_id) {
            MonitorEvent::SessionNeedsHandoff {
                session_id,
                stage_id,
            }
        } else {
            MonitorEvent::ContractSessionEnded {
                stage_id,
                session_id,
            }
        }
    }

    /// Inspect new documents and retry uncertain reads once their backoff ends.
    /// The caller invokes this once per poll, before inspecting any session.
    pub(super) fn refresh(&mut self, work_dir: &Path) {
        self.poll = self.poll.saturating_add(1);
        let handoffs_dir = work_dir.join("handoffs");
        #[cfg(test)]
        {
            self.directory_reads += 1;
        }
        let entries = match std::fs::read_dir(&handoffs_dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
            Err(error) => {
                tracing::warn!(path = %handoffs_dir.display(), %error, "Cannot list handoffs");
                return;
            }
        };
        let root = match std::fs::canonicalize(work_dir) {
            Ok(root) => root,
            Err(error) => {
                tracing::warn!(path = %work_dir.display(), %error, "Cannot resolve work directory for handoff read");
                return;
            }
        };

        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    tracing::warn!(%error, "Cannot list a handoff entry");
                    continue;
                }
            };
            let Some(filename) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            self.inspect_filename(&root, filename);
        }
    }

    fn inspect_filename(&mut self, root: &Path, filename: String) {
        if !filename.ends_with(".md") {
            return;
        }
        let failures = match self.examined.get(&filename) {
            Some(DocumentState::NonRequest | DocumentState::Request) => return,
            Some(DocumentState::Retry { next_poll, .. }) if *next_poll > self.poll => return,
            Some(DocumentState::Retry { failures, .. }) => *failures,
            None => 0,
        };
        match takedown_request(root, &filename) {
            Ok(Some(request)) => {
                self.requests.insert((request.stage_id, request.session_id));
                self.examined.insert(filename, DocumentState::Request);
            }
            Ok(None) => {
                self.examined.insert(filename, DocumentState::NonRequest);
            }
            Err(error) => {
                let failures = failures.saturating_add(1);
                let delay = 1_u64 << (failures - 1).min(MAX_RETRY_BACKOFF_EXPONENT);
                self.examined.insert(
                    filename.clone(),
                    DocumentState::Retry {
                        failures,
                        next_poll: self.poll.saturating_add(delay),
                    },
                );
                tracing::warn!(%filename, %error, delay_polls = delay, "Cannot inspect handoff; will retry");
            }
        }
    }

    #[cfg(test)]
    pub(super) fn directory_read_count(&self) -> u64 {
        self.directory_reads
    }
}

/// Whether the handoff documents on disk hold `session_id`'s ceiling handoff,
/// for a caller that has no polling watch of its own.
pub(crate) fn filed_ceiling_handoff(work_dir: &Path, stage_id: &str, session_id: &str) -> bool {
    let mut watch = HandoffWatch::default();
    watch.refresh(work_dir);
    watch.requested(stage_id, session_id)
}

/// Whether `stages` says this exact session is the one executing `stage_id`.
fn stage_is_executing_for(stages: &[Stage], stage_id: &str, session: &Session) -> bool {
    stages.iter().any(|stage| {
        stage.id == stage_id
            && (stage.status == StageStatus::Executing || writer_works_through_wait(session, stage))
            && matches_owner(stage, session)
    })
}

/// The takedown request a fully inspected document carries, if any.
fn takedown_request(root: &Path, filename: &str) -> Result<Option<TakedownRequest>> {
    let Some(frontmatter) = frontmatter_head(root, filename)? else {
        return Ok(None);
    };
    let Ok(frontmatter) = crate::yaml::from_str::<HandoffFrontmatter>(&frontmatter) else {
        return Ok(None);
    };
    if frontmatter.origin != Some(HandoffOrigin::AgentCeiling) {
        return Ok(None);
    }
    Ok(Some(TakedownRequest {
        session_id: frontmatter.session_id,
        stage_id: frontmatter.stage_id,
    }))
}

/// The YAML frontmatter at the head of a handoff document.
///
/// Safely bounds the entire artifact before inspecting its head. A partial
/// frontmatter or oversized document remains uncertain and is retried.
fn frontmatter_head(root: &Path, filename: &str) -> Result<Option<String>> {
    let relative = Path::new("handoffs").join(filename);
    let document = read_bounded(root, &relative, MAX_HANDOFF_BYTES)
        .with_context(|| format!("Cannot read handoff: {filename}"))?;
    if document.is_empty() {
        bail!("Handoff document is empty");
    }
    let text = String::from_utf8_lossy(&document);
    let trimmed = text.trim_start();
    match split_frontmatter_raw(trimmed) {
        Ok((yaml, _)) => Ok(Some(yaml.to_string())),
        Err(_)
            if trimmed
                .lines()
                .next()
                .is_some_and(|line| line.trim() == "---") =>
        {
            bail!("Handoff frontmatter is not closed yet")
        }
        Err(_) => Ok(None),
    }
}

#[cfg(test)]
mod frontmatter_tests;
#[cfg(test)]
mod tests;
