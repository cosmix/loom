//! Building a [`ContextItem`] from a ranked source-graph node.

use super::excerpt::bounded_excerpt;
use super::{finalize_item, PackRequest};
use crate::context::freshness::GraphState;
use crate::context::rank::{neighbor_explanation, RankedCandidate};
use crate::context::render::rendered_item_tokens;
use crate::context::schema::{
    Channel, ChunkId, ContextItem, FileCoverage, ItemKind, LifecycleState, RequiredRepresentation,
    SourceNode, SourcePointer,
};
use std::path::Path;

/// The caveat on a node extracted from a file that was only partly parsed.
const PARTIAL_COVERAGE_CAVEAT: &str = "partial coverage";

impl PackRequest {
    /// The snapshot state a source file's items are served under: a stale
    /// layer reads as current for a file outside [`Self::changed_paths`].
    pub(super) fn snapshot_state_for(&self, path: &Path) -> GraphState {
        let state = self.semantic_freshness.state();
        match &self.changed_paths {
            Some(changed)
                if state == GraphState::Stale
                    && !path.to_str().is_none_or(|path| changed.contains(path)) =>
            {
                GraphState::Current
            }
            _ => state,
        }
    }
}

/// Add the snapshot caveat to a source item when the graph it came from is not
/// current for the item's file, joining any caveat it already carries
/// (`partial coverage; snapshot stale`), and re-price the item: the caveat is
/// rendered, so it costs tokens.
/// Knowledge items are untouched; they are not read from the snapshot.
pub(super) fn stamp_snapshot_caveat(item: &mut ContextItem, request: &PackRequest) {
    if item.kind != ItemKind::SourceNode {
        return;
    }
    let state = request.snapshot_state_for(&item.pointer.path);
    if state == GraphState::Current {
        return;
    }
    let snapshot = format!("snapshot {}", state.as_str());
    item.caveat = Some(match item.caveat.take() {
        Some(existing) => format!("{existing}; {snapshot}"),
        None => snapshot,
    });
    item.token_count = rendered_item_tokens(item);
}

/// Build one `ContextItem` from a ranked candidate and its backing source node.
///
/// `state` is always [`LifecycleState::Active`]: a source node has no curation
/// lifecycle (draft/deprecated/superseded) the way a hand-written knowledge
/// chunk does — it is simply whatever the code on disk currently says. Do not
/// try to derive one from `node.coverage`; that describes extraction quality,
/// not trustworthiness.
///
/// `content_hash` is `node.body_hash`, already `sha256:<hex>` over this node's
/// exact source bytes — strictly more precise than the owning file's hash for
/// the delivery-record suppression `ContextItem::content_hash` feeds, since it
/// changes only when this node's own bytes do.
///
/// Under [`RequiredRepresentation::Compact`], `excerpt` goes through
/// [`bounded_excerpt`], never `crate::utils::truncate_for_display`:
/// `bounded_excerpt` is what enforces the documented contract on
/// `ContextItem::excerpt` (bounded by `schema::EXCERPT_MAX_TOKENS`, truncated
/// text ends with the schema truncation marker on its own line). A signature
/// is short, so this is nearly always a no-op, but using the other helper
/// would silently make source items the only ones in the corpus violating
/// that contract.
///
/// Under [`RequiredRepresentation::Full`] — the default, and what every
/// `--require-id` reservation gets unless the caller asks for `Compact` —
/// `excerpt` is `node.signature.clone()` verbatim, with no bound at all:
/// `Full` exists precisely to let a caller demand the whole unit regardless
/// of `EXCERPT_MAX_TOKENS`, so the bound above does not apply to it.
///
/// No file reads here or anywhere else in the packer: retrieval is a pure
/// function of bytes already loaded into the `SourceNode`, not of the working
/// tree at query time.
pub(super) fn build_source_item(
    candidate: &RankedCandidate,
    node: &SourceNode,
    terms: &[String],
    representation: RequiredRepresentation,
) -> ContextItem {
    let (excerpt, truncated) = match representation {
        RequiredRepresentation::Full => (node.signature.clone(), false),
        RequiredRepresentation::Compact => bounded_excerpt(&node.signature, terms),
    };
    finalize_item(ContextItem {
        id: ChunkId::from(node.id.as_str()),
        kind: ItemKind::SourceNode,
        pointer: SourcePointer {
            path: node.path.clone(),
            anchor: String::new(),
            line_start: Some(node.span.line_start),
            line_end: Some(node.span.line_end),
        },
        summary: format!(
            "{} {} - {}:{}-{}",
            node.kind.as_str(),
            node.scope.join("::"),
            node.path.display(),
            node.span.line_start,
            node.span.line_end
        ),
        source: Channel::Source,
        token_count: 0,
        score: candidate.score,
        reasons: candidate.reasons.clone(),
        // See `build_chunk_item`: the cap rides on the candidate, not the
        // reasons, so both item builders must ask the candidate.
        confidence: candidate.confidence(),
        state: LifecycleState::Active,
        content_hash: node.body_hash.clone(),
        excerpt: Some(excerpt),
        truncated,
        matched_term_count: candidate.matched_term_count,
        explanation: candidate.via.as_ref().map(neighbor_explanation),
        caveat: (!matches!(node.coverage, FileCoverage::Full))
            .then(|| PARTIAL_COVERAGE_CAVEAT.to_string()),
        window: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::freshness::Freshness;
    use crate::context::schema::RequiredRepresentation;
    use std::collections::BTreeSet;

    fn request(semantic: Freshness, changed: Option<&[&str]>) -> PackRequest {
        PackRequest {
            query: String::new(),
            scope: Vec::new(),
            budget_tokens: 100,
            structural_freshness: Freshness::default(),
            semantic_freshness: semantic,
            dropped_terms: Vec::new(),
            surviving_terms: Vec::new(),
            required_representation: RequiredRepresentation::Compact,
            degraded: None,
            text_search: None,
            changed_paths: changed.map(|paths| {
                paths
                    .iter()
                    .map(|path| path.to_string())
                    .collect::<BTreeSet<_>>()
            }),
        }
    }

    fn stale() -> Freshness {
        Freshness {
            revision: "rev".to_string(),
            stale: true,
            ..Freshness::default()
        }
    }

    #[test]
    fn a_stale_layer_is_current_for_files_outside_the_changed_set() {
        let changed = request(stale(), Some(&["src/edited.rs"]));
        assert_eq!(
            changed.snapshot_state_for(Path::new("src/edited.rs")),
            GraphState::Stale
        );
        assert_eq!(
            changed.snapshot_state_for(Path::new("src/untouched.rs")),
            GraphState::Current
        );
    }

    #[test]
    fn without_a_changed_set_every_file_reads_stale() {
        let whole = request(stale(), None);
        assert_eq!(
            whole.snapshot_state_for(Path::new("src/untouched.rs")),
            GraphState::Stale
        );
    }

    #[test]
    fn a_missing_graph_is_not_narrowed_by_the_changed_set() {
        let never_built = request(Freshness::never_built("rev"), Some(&["src/edited.rs"]));
        assert_eq!(
            never_built.snapshot_state_for(Path::new("src/untouched.rs")),
            GraphState::NeverBuilt
        );
    }
}
