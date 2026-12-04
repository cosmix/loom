use crate::plan_server::live::text::diff::{hunks, Hunk};
use anyhow::{ensure, Context, Result};
use std::ops::Range;
use yrs::updates::decoder::Decode;
use yrs::{
    ClientID, Doc, GetString, OffsetKind, Options, ReadTxn, StateVector, Text, TextRef, Transact,
    TransactionMut, Update,
};

const TEXT: &str = "text";

fn options() -> Options {
    Options {
        offset_kind: OffsetKind::Utf16,
        skip_gc: true,
        ..Default::default()
    }
}

/// Creates the in-memory document from LF-normalized file text.
pub fn new_doc(text: &str) -> Doc {
    let doc = Doc::with_options(options());
    let root = doc.get_or_insert_text(TEXT);
    root.insert(&mut doc.transact_mut(), 0, text);
    doc
}

/// The document text and full CRDT state at the last disk sync.
///
/// The state is the whole encoded document because yrs 0.28.2 encodes a
/// `Snapshot` cut inside a block with a right origin as a malformed update
/// (`ItemSlice::encode` keeps the right-origin flag but drops the ID). Revisit
/// when a yrs release fixes snapshot encoding and capture cost matters.
#[derive(Clone)]
pub struct Base {
    text: String,
    state: Vec<u8>,
    state_vector: StateVector,
}

impl Base {
    pub fn capture(doc: &Doc) -> Self {
        let txn = doc.transact();
        Self {
            text: txn
                .get_text(TEXT)
                .map(|t| t.get_string(&txn))
                .unwrap_or_default(),
            state: txn.encode_state_as_update_v1(&StateVector::default()),
            state_vector: txn.state_vector(),
        }
    }
}

pub struct DiskMerge {
    /// State of the disk fork after its update, including only edits present on disk.
    pub(in crate::plan_server::live) disk_base: Base,
    /// The v1 update already applied to the live document, ready to broadcast.
    pub update: Vec<u8>,
    pub collisions: Vec<Range<usize>>,
    /// For each collision, the overlapping edits in the pre-merge live text.
    pub(in crate::plan_server::live) live_edits: Vec<Vec<Range<usize>>>,
}

/// Merges disk text into the live document from its last synced base.
/// Supply a fresh random client ID below 2^53 on every call, including repeated
/// merges from the same base. Each fork starts its own client clock at zero.
/// Live updates must arrive in causal order: a document holding an update
/// whose predecessors are missing cannot be re-encoded, so the fork rebuilt
/// from the base would lack text. When the fork does not reproduce the base
/// text, the merge returns an error and leaves the live document untouched.
pub fn merge_disk(doc: &Doc, base: &Base, disk: &str, client: u64) -> Result<DiskMerge> {
    ensure!(client < (1 << 53), "disk merge client ID exceeds 53 bits");
    let disk = disk.replace("\r\n", "\n").replace('\r', "\n");
    let edits = hunks(&base.text, &disk);
    let client = ClientID::new(client);
    let (update, disk_base) = fork_update(base, &disk, &edits, client)?;
    let decoded = Update::decode_v1(&update).context("decode disk branch update")?;
    let (before, after) = {
        let mut txn = doc
            .try_transact_mut()
            .context("open live document for merge")?;
        let live = txn.state_vector();
        ensure!(
            live.get(&client) == 0,
            "disk merge client ID already in use"
        );
        ensure!(
            live >= base.state_vector,
            "live document is missing history from the last synced base"
        );
        let root = txn.get_text(TEXT).context("missing live text root")?;
        let before = root.get_string(&txn);
        txn.apply_update(decoded)
            .context("merge disk branch into live document")?;
        (before, root.get_string(&txn))
    };
    let (collisions, live_edits) = collisions(&base.text, &before, &after, &edits)
        .into_iter()
        .unzip();
    Ok(DiskMerge {
        disk_base,
        update,
        collisions,
        live_edits,
    })
}

// The branch carries only the fork's own transaction: its new blocks and the
// deletions it made, so applying it twice changes nothing.
fn fork_update(
    base: &Base,
    disk: &str,
    edits: &[Hunk],
    client: ClientID,
) -> Result<(Vec<u8>, Base)> {
    let fork = Doc::with_options(Options {
        client_id: client,
        ..options()
    });
    let root = fork.get_or_insert_text(TEXT);
    restore(&fork, &root, base)?;
    let mut txn = fork.try_transact_mut().context("open disk branch")?;
    apply_edits(&root, &mut txn, base, disk, edits)?;
    let update = txn.encode_update_v1();
    drop(txn);
    Ok((update, Base::capture(&fork)))
}

fn restore(fork: &Doc, root: &TextRef, base: &Base) -> Result<()> {
    let state = Update::decode_v1(&base.state).context("decode last synced state")?;
    let mut txn = fork
        .try_transact_mut()
        .context("open disk branch for restore")?;
    txn.apply_update(state)
        .context("restore base into disk branch")?;
    ensure!(
        root.get_string(&txn) == base.text,
        "disk branch text differs from the last synced base: \
         the live document holds updates applied out of causal order"
    );
    ensure!(
        root.len(&txn) as usize == base.text.encode_utf16().count(),
        "disk branch text root contains non-text content"
    );
    Ok(())
}

fn apply_edits(
    root: &TextRef,
    txn: &mut TransactionMut,
    base: &Base,
    disk: &str,
    edits: &[Hunk],
) -> Result<()> {
    // Walk backwards so each edit keeps its base offset. Count UTF-16 units
    // only in the segment traversed since the previous edit.
    let mut end_byte = base.text.len();
    let mut end_units = base.text.encode_utf16().count();
    for edit in edits.iter().rev() {
        let gap = &base.text[edit.old.end..end_byte];
        let removed = &base.text[edit.old.clone()];
        let length = removed.encode_utf16().count();
        let start = end_units - gap.encode_utf16().count() - length;
        let index = u32::try_from(start).context("disk edit offset exceeds yrs limit")?;
        let count = u32::try_from(length).context("disk removal exceeds yrs limit")?;
        if count > 0 {
            root.remove_range(txn, index, count);
        }
        root.insert(txn, index, &disk[edit.new.clone()]);
        end_byte = edit.old.start;
        end_units = start;
    }
    Ok(())
}

type Collision = (Range<usize>, Vec<Range<usize>>);

fn collisions(base: &str, live: &str, merged: &str, disk: &[Hunk]) -> Vec<Collision> {
    if disk.is_empty() || base == live {
        return Vec::new();
    }
    let live_edits = hunks(base, live);
    let mut overlaps = Vec::new();
    for edit in collision_passages(base, disk) {
        let old = &edit.old;
        let first = live_edits.partition_point(|h| h.old.end < old.start);
        for other in live_edits[first..]
            .iter()
            .take_while(|h| h.old.start <= old.end)
        {
            if let Some(range) = overlap(old, &other.old) {
                overlaps.push((range, &other.new));
            }
        }
    }
    if overlaps.is_empty() {
        return Vec::new();
    }
    let merged_edits = collision_passages(base, &hunks(base, merged));
    let mut ranges: Vec<Collision> = Vec::new();
    for (overlap, live_edit) in overlaps {
        let start = merged_offset(&merged_edits, overlap.start, false);
        let end = merged_offset(&merged_edits, overlap.end, true);
        if let Some((last, edits)) = ranges.last_mut().filter(|(range, _)| start <= range.end) {
            last.end = last.end.max(end);
            edits.push(live_edit.clone());
        } else {
            ranges.push((start..end, vec![live_edit.clone()]));
        }
    }
    ranges
}

// A word diff can match spaces between rewritten words and move an insertion
// onto a hunk boundary. Treat those spaces as part of the rewritten passage
// for collision detection and projection only.
fn collision_passages(base: &str, edits: &[Hunk]) -> Vec<Hunk> {
    let mut passages: Vec<Hunk> = Vec::new();
    for edit in edits {
        if let Some(last) = passages.last_mut() {
            let gap = &base[last.old.end..edit.old.start];
            if !last.old.is_empty()
                && !edit.old.is_empty()
                && gap.chars().all(|c| c != '\n' && c.is_whitespace())
            {
                last.old.end = edit.old.end;
                last.new.end = edit.new.end;
                continue;
            }
        }
        passages.push(edit.clone());
    }
    passages
}

// Insertions collide at a common gap or strictly inside a replacement.
fn overlap(a: &Range<usize>, b: &Range<usize>) -> Option<Range<usize>> {
    let intersects = a.start < b.end && b.start < a.end;
    (intersects || (a.is_empty() && a == b)).then(|| a.start.max(b.start)..a.end.min(b.end))
}

// Within a rewritten passage, project the endpoints outwards to include
// surviving concurrent text. Equal runs translate exactly by their byte delta.
fn merged_offset(edits: &[Hunk], offset: usize, right: bool) -> usize {
    let i = edits.partition_point(|h| h.old.end < offset);
    match edits.get(i) {
        Some(h) if offset < h.old.start => h.new.start - (h.old.start - offset),
        Some(h) if h.old.is_empty() => {
            if right {
                h.new.end
            } else {
                h.new.start
            }
        }
        Some(h) if offset == h.old.end || (right && offset > h.old.start) => h.new.end,
        Some(h) => h.new.start,
        None => edits
            .last()
            .map_or(offset, |h| h.new.end + (offset - h.old.end)),
    }
}
