//! `$LOOM_SCRATCH_DIR/verdict-wait-round.json`: the dispute ids one wait
//! covers, kept across a `pending` rerun so a verdict applied during an
//! earlier call is still reported.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::fs::safe_read::{is_not_found, read_bounded_no_follow};

pub(super) const ROUND_FILE: &str = "verdict-wait-round.json";
const ROUND_VERSION: u32 = 2;
/// Filings one round records at most.
const MAX_FILINGS: usize = 16;
/// Largest command line a filing keeps, as the round file encodes it.
pub(super) const MAX_COMMAND_JSON_BYTES: usize = 32 * 1024;
/// Every filing's command at its cap, and the rest of the record.
const MAX_ROUND_BYTES: u64 = (MAX_FILINGS * MAX_COMMAND_JSON_BYTES + 64 * 1024) as u64;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    v: u32,
    stage_id: String,
    session_id: String,
    disputes: BTreeSet<u32>,
    #[serde(default)]
    filings: BTreeMap<String, String>,
    /// Filings whose request ticket an earlier call found in the scratch
    /// directory with no inbox entry: the relay hook runs after the Bash call
    /// that filed, so one call may find a ticket not yet relayed.
    #[serde(default)]
    unrelayed: BTreeSet<String>,
    /// A refused filing was shown to the session; the ledger's newest refusal
    /// must not be shown again once the round ends.
    #[serde(default)]
    refusal_shown: bool,
}

#[derive(Debug)]
pub(super) struct Round {
    path: PathBuf,
    record: Record,
}

impl Round {
    /// The stored round of this stage and session; an empty one when there is
    /// none, it does not parse, or it names another stage or session.
    pub(super) fn load_or_new(
        scratch_dir: &Path,
        stage_id: &str,
        session_id: &str,
    ) -> Result<Self> {
        let path = scratch_dir.join(ROUND_FILE);
        let stored = match read_bounded_no_follow(&path, MAX_ROUND_BYTES) {
            Ok(bytes) => serde_json::from_slice::<Record>(&bytes).ok(),
            Err(error) if is_not_found(&error) => None,
            Err(error) => return Err(error.context(format!("failed to read {}", path.display()))),
        };
        let record = stored
            .filter(|record| {
                record.v == ROUND_VERSION
                    && record.stage_id == stage_id
                    && record.session_id == session_id
            })
            .unwrap_or_else(|| Record {
                v: ROUND_VERSION,
                stage_id: stage_id.to_string(),
                session_id: session_id.to_string(),
                disputes: BTreeSet::new(),
                filings: BTreeMap::new(),
                unrelayed: BTreeSet::new(),
                refusal_shown: false,
            });
        Ok(Self { path, record })
    }

    /// Add `ids`; true when any was new.
    pub(super) fn add(&mut self, ids: Vec<u32>) -> bool {
        let before = self.record.disputes.len();
        self.record.disputes.extend(ids);
        self.record.disputes.len() != before
    }

    pub(super) fn filings(&self) -> &BTreeMap<String, String> {
        &self.record.filings
    }
    pub(super) fn add_filing(&mut self, id: &str, command: &str) -> Result<()> {
        if !self.record.filings.contains_key(id) && self.record.filings.len() >= MAX_FILINGS {
            anyhow::bail!("too many recorded filings");
        }
        self.record
            .filings
            .insert(id.to_owned(), command.to_owned());
        self.record.refusal_shown = false;
        Ok(())
    }
    pub(super) fn settle_filing(&mut self, id: &str) {
        self.record.filings.remove(id);
        self.record.unrelayed.remove(id);
    }
    /// Notes that filing `id` has an unrelayed ticket; true the first time.
    pub(super) fn note_unrelayed(&mut self, id: &str) -> bool {
        self.record.unrelayed.insert(id.to_owned())
    }
    pub(super) fn mark_refusal_shown(&mut self) {
        self.record.refusal_shown = true;
    }

    pub(super) fn is_empty(&self) -> bool {
        self.record.disputes.is_empty()
    }

    /// The ids in ascending order.
    pub(super) fn ids(&self) -> Vec<u32> {
        self.record.disputes.iter().copied().collect()
    }

    /// Replace the file through a temporary name, so a killed call never
    /// leaves half a record.
    pub(super) fn save(&self) -> Result<()> {
        let temporary = self.path.with_extension("json.tmp");
        remove_if_present(&temporary)?;
        let bytes = serde_json::to_vec(&self.record).context("encoding the verdict-wait round")?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)
            .and_then(|mut file| file.write_all(&bytes))
            .with_context(|| format!("failed to write {}", temporary.display()))?;
        std::fs::rename(&temporary, &self.path)
            .with_context(|| format!("failed to publish {}", self.path.display()))
    }

    /// Ends the round. After a refused filing was shown the file stays, empty,
    /// so the next wait does not read the same refusal back from the ledger.
    pub(super) fn finish(&mut self) -> Result<()> {
        if !self.record.refusal_shown {
            return remove_if_present(&self.path);
        }
        self.record.disputes.clear();
        self.record.filings.clear();
        self.record.unrelayed.clear();
        self.save()
    }
}

fn remove_if_present(path: &Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("failed to remove {}", path.display()))
        }
        _ => Ok(()),
    }
}
