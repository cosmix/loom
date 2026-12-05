use super::*;
use anyhow::{ensure, Context, Result};
use yrs::block::{
    BLOCK_GC_REF_NUMBER, BLOCK_ITEM_DELETED_REF_NUMBER, BLOCK_ITEM_STRING_REF_NUMBER,
    BLOCK_SKIP_REF_NUMBER, HAS_ORIGIN, HAS_PARENT_SUB, HAS_RIGHT_ORIGIN,
};
use yrs::encoding::read::Read;
use yrs::types::Delta;
use yrs::updates::decoder::{Decode, Decoder, DecoderV1};
use yrs::{Any, ClientID, Observable, Out, StateVector, Text, Update};

/// yrs keeps client IDs in 53 bits and debug-asserts it while decoding, so a
/// wider ID must be refused before any yrs decoder reads it.
pub(super) fn client_id(reader: &mut impl Read) -> Result<ClientID> {
    let client: u64 = reader.read_var()?;
    ensure!(client < 1 << 53, "client ID exceeds 53 bits");
    Ok(ClientID::new(client))
}

fn origin(reader: &mut DecoderV1) -> Result<()> {
    client_id(reader)?;
    reader.read_var::<u32>()?;
    Ok(())
}

// Check the item header even for items deleted later in the same update.
fn block_length(reader: &mut DecoderV1, info: u8) -> Result<u32> {
    if matches!(info, BLOCK_GC_REF_NUMBER | BLOCK_SKIP_REF_NUMBER) {
        return Ok(reader.read_len()?);
    }
    ensure!(info & HAS_PARENT_SUB == 0, "map key in text");
    if info & HAS_ORIGIN != 0 {
        origin(reader)?;
    }
    if info & HAS_RIGHT_ORIGIN != 0 {
        origin(reader)?;
    }
    if info & (HAS_ORIGIN | HAS_RIGHT_ORIGIN) == 0 {
        ensure!(
            reader.read_parent_info()? && reader.read_string()? == "text",
            "foreign root"
        );
    }
    match info & 0x1f {
        BLOCK_ITEM_STRING_REF_NUMBER => {
            Ok(reader.read_string()?.encode_utf16().count().try_into()?)
        }
        BLOCK_ITEM_DELETED_REF_NUMBER => Ok(reader.read_len()?),
        _ => anyhow::bail!("non-text item"),
    }
}

fn validate_blocks(bytes: &[u8], vector: &StateVector) -> Result<()> {
    let mut reader = DecoderV1::from(bytes);
    for _ in 0..reader.read_var::<u32>()? {
        let count = reader.read_var::<u32>()?;
        let client = client_id(&mut reader)?;
        let mut clock = reader.read_var::<u32>()?;
        let known = vector.get(&client);
        ensure!(clock <= known, "missing predecessor");
        for _ in 0..count {
            let info = reader.read_info()?;
            let len = block_length(&mut reader, info)?;
            clock = clock.checked_add(len).context("invalid client clock")?;
            ensure!(
                info != BLOCK_SKIP_REF_NUMBER || clock <= known,
                "missing skipped history"
            );
        }
    }
    validate_deletions(&mut reader)
}

// yrs adds each range's clock and length without an overflow check.
fn validate_deletions(reader: &mut DecoderV1) -> Result<()> {
    for _ in 0..reader.read_var::<u32>()? {
        client_id(reader)?;
        for _ in 0..reader.read_var::<u32>()? {
            let clock = reader.read_var::<u32>()?;
            let len = reader.read_var::<u32>()?;
            clock.checked_add(len).context("invalid deletion range")?;
        }
    }
    Ok(())
}

pub(super) struct Applied {
    pub hunks: Vec<HunkText>,
    pub before_len: usize,
    pub after_len: usize,
    pub correction: Option<Vec<u8>>,
    pub vector: StateVector,
}

impl LiveDocs {
    pub(super) fn record_edit(
        &self,
        entry: &mut Entry,
        path: &Path,
        author: Author,
        hunks: Vec<HunkText>,
        before_len: usize,
        after_len: usize,
    ) -> EditBatch {
        entry.dirty = true;
        entry.last_edit = Instant::now();
        authorship::apply(&mut entry.spans, &hunks, &author);
        entry.seq = self.next_edit_seq(path);
        EditBatch {
            path: path.into(),
            seq: entry.seq,
            author,
            hunks,
            before_len,
            after_len,
        }
    }
}

pub(super) fn apply(entry: &mut Entry, bytes: &[u8]) -> Result<Applied> {
    let mut txn = entry.doc.try_transact_mut().context("busy")?;
    validate_blocks(bytes, &txn.state_vector())?;
    let root = txn.get_text("text").context("missing text")?;
    let before = root.get_string(&txn);
    // Take ownership until both transactions succeed. A failed preview can
    // contain pending dependencies or split strings and must never be reused.
    let scratch = match entry.replica.take() {
        Some(doc) => doc,
        None => replica_of(&txn)?,
    };
    let (after, mut hunks) = preview(&scratch, bytes, &before)?;
    // Live text is LF-only (D10); a CR would reach the file and the next base.
    ensure!(
        !hunks.iter().any(|h| h.inserted.contains('\r')),
        "carriage return in edit"
    );
    txn.apply_update(Update::decode_v1(bytes)?)
        .context("apply validated edit")?;
    drop(txn);
    let mut correction = None;
    // A text already over the limit may still shrink toward it.
    if after.len() > doc::MAX_EDIT_BYTES && after.len() > before.len() {
        let mut txn = entry.doc.try_transact_mut().context("busy")?;
        remove_insertions(&root, &mut txn, &after, &mut hunks);
        correction = Some(txn.encode_update_v1());
    }
    entry.replica = Some(scratch);
    if let Some(update) = &correction {
        entry.mirror(update);
    }
    let after_len = before.len() - hunks.iter().map(|h| h.old.len()).sum::<usize>()
        + hunks.iter().map(|h| h.new.len()).sum::<usize>();
    let vector = entry.doc.try_transact().context("busy")?.state_vector();
    Ok(Applied {
        hunks,
        before_len: before.len(),
        after_len,
        correction,
        vector,
    })
}

pub(super) fn replica_of(txn: &impl yrs::ReadTxn) -> Result<yrs::Doc> {
    let doc = merge::new_doc("");
    integrate(
        &doc,
        &txn.encode_state_as_update_v1(&StateVector::default()),
    )?;
    Ok(doc)
}

pub(super) fn integrate(doc: &yrs::Doc, bytes: &[u8]) -> Result<()> {
    let mut txn = doc.try_transact_mut().context("open preview replica")?;
    txn.apply_update(Update::decode_v1(bytes)?)
        .context("advance preview replica")?;
    ensure!(
        txn.store().pending_update().is_none() && txn.store().pending_ds().is_none(),
        "missing replica dependencies"
    );
    Ok(())
}

impl Entry {
    pub(super) fn mirror(&mut self, update: &[u8]) {
        if let Some(doc) = &self.replica {
            if let Err(error) = integrate(doc, update) {
                tracing::warn!(%error, "rebuilding live preview on next update");
                self.replica = None;
            }
        }
    }
}

fn preview(scratch: &yrs::Doc, bytes: &[u8], before: &str) -> Result<(String, Vec<HunkText>)> {
    let root = scratch.get_or_insert_text("text");
    let observed = Arc::new(Mutex::new(Vec::new()));
    let sink = observed.clone();
    root.observe("edit-delta", move |txn, event| {
        *lock(&sink) = event.delta(txn).to_vec();
    });
    let mut txn = scratch.try_transact_mut()?;
    txn.apply_update(Update::decode_v1(bytes)?)
        .context("preview inbound edit")?;
    ensure!(
        txn.store().pending_update().is_none() && txn.store().pending_ds().is_none(),
        "missing dependencies"
    );
    let after = root.get_string(&txn);
    drop(txn);
    root.unobserve("edit-delta");
    let hunks = byte_hunks(before, &lock(&observed))?;
    // yrs can split a surrogate pair even when the visible delta is empty.
    let mut old = 0;
    let mut remaining = after.as_str();
    for h in &hunks {
        remaining = remaining
            .strip_prefix(&before[old..h.old.start])
            .and_then(|tail| tail.strip_prefix(&h.inserted))
            .context("delta differs from preview")?;
        old = h.old.end;
    }
    ensure!(remaining == &before[old..], "delta differs from preview");
    Ok((after, hunks))
}

fn advance(text: &str, units: u32) -> Result<usize> {
    let mut left = units;
    let mut end = 0;
    for c in text.chars() {
        if left == 0 {
            break;
        }
        left = left
            .checked_sub(c.len_utf16() as u32)
            .context("split character")?;
        end += c.len_utf8();
    }
    ensure!(left == 0, "offset exceeds text");
    Ok(end)
}

fn byte_hunks(before: &str, delta: &[Delta]) -> Result<Vec<HunkText>> {
    let mut hunks = Vec::new();
    let (mut old, mut new) = (0, 0);
    let mut change: Option<HunkText> = None;
    for op in delta {
        if let Delta::Retain(n, None) = op {
            if let Some(h) = change.take() {
                hunks.push(h);
            }
            let kept = advance(&before[old..], *n)?;
            old += kept;
            new += kept;
            continue;
        }
        let h = change.get_or_insert_with(|| HunkText {
            old: old..old,
            new: new..new,
            removed: String::new(),
            inserted: String::new(),
        });
        match op {
            Delta::Inserted(Out::Any(Any::String(s)), None) => {
                h.inserted.push_str(s);
                new += s.len();
                h.new.end = new;
            }
            Delta::Deleted(n) => {
                let end = old + advance(&before[old..], *n)?;
                h.removed.push_str(&before[old..end]);
                old = end;
                h.old.end = end;
            }
            _ => anyhow::bail!("non-text delta"),
        }
    }
    hunks.extend(change);
    Ok(hunks)
}

fn remove_insertions(
    root: &yrs::TextRef,
    txn: &mut yrs::TransactionMut,
    after: &str,
    hunks: &mut Vec<HunkText>,
) {
    let mut end = after.len();
    let mut offset = after.encode_utf16().count() as u32;
    for h in hunks.iter().rev() {
        let units = h.inserted.encode_utf16().count() as u32;
        offset -= after[h.new.end..end].encode_utf16().count() as u32 + units;
        if units > 0 {
            root.remove_range(txn, offset, units);
        }
        end = h.new.start;
    }
    let mut removed = 0;
    hunks.retain_mut(|h| {
        let start = h.old.start - removed;
        removed += h.old.len();
        h.new = start..start;
        h.inserted.clear();
        !h.old.is_empty()
    });
}
