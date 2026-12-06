//! The BM25 arithmetic both corpus representations score through.

use super::super::{BM25_B, BM25_K1};
use std::collections::{BTreeMap, BTreeSet};

/// BM25 lexical score for the document at `index`, summed across query terms.
///
/// The full-scan scorer, and the oracle the indexed path is checked against: it
/// depends on nothing but its arguments, so a test can pin it one input at a
/// time. Production reaches it through [`LexicalCorpus::score`], which is also
/// what picks between it and the indexed path.
///
/// Returns the score and how many DISTINCT query terms matched the document.
/// The count is de-duplicated because `query_terms` may legitimately repeat a
/// term (a prompt saying "cache" twice tokenizes to two entries), and a repeat
/// is not extra evidence — the hook's emit floor counts *how much of the query*
/// an item covers, not how often the caller typed a word. The BM25 sum is
/// deliberately left alone: a repeated term contributing twice is the existing
/// weighting, and changing it is a ranking decision, not a counting one.
///
/// A term missing from `document_frequencies` scores nothing rather than
/// panicking. This runs inside a hook contractually forbidden to disturb a
/// session, so an indexing panic here is an outage in the editor, not a test
/// failure — and since [`prepare_lexical`] now hands back only the SURVIVING
/// terms, "every term has an entry" is no longer an invariant anyone can lean
/// on anyway.
pub(crate) fn score_bm25(
    query_terms: &[String],
    document_frequencies: &BTreeMap<String, usize>,
    documents: &[Vec<(String, f32)>],
    lengths: &[usize],
    average_length: f32,
    corpus_size: f32,
    index: usize,
) -> (f32, usize) {
    score_terms(
        query_terms,
        document_frequencies,
        lengths[index],
        average_length,
        corpus_size,
        |term: &str| scanned_frequency(&documents[index], term),
    )
}

/// BM25 over one document, given a way to look its term weights up.
///
/// `weighted_frequency` returns `None` when the document does not contain the
/// term at all — which is NOT the same as a weight of zero: a term the document
/// lacks contributes neither score nor a `matched_term_count`.
pub(super) fn score_terms(
    query_terms: &[String],
    document_frequencies: &BTreeMap<String, usize>,
    length: usize,
    average_length: f32,
    corpus_size: f32,
    weighted_frequency: impl Fn(&str) -> Option<f32>,
) -> (f32, usize) {
    let mut lexical_score = 0.0;
    let mut matched_terms: BTreeSet<&str> = BTreeSet::new();
    for term in query_terms {
        let document_frequency = document_frequencies.get(term).copied().unwrap_or(0);
        if document_frequency == 0 {
            continue;
        }
        let Some(weighted) = weighted_frequency(term) else {
            continue;
        };
        let frequency = document_frequency as f32;
        let idf = (1.0 + (corpus_size - frequency + 0.5) / (frequency + 0.5)).ln();
        let normalization = BM25_K1 * (1.0 - BM25_B + BM25_B * length as f32 / average_length);
        lexical_score += idf * (weighted * (BM25_K1 + 1.0)) / (weighted + normalization);
        matched_terms.insert(term.as_str());
    }
    (lexical_score, matched_terms.len())
}

/// The summed weight `document` gives `term`, or `None` when it does not
/// contain it.
///
/// Written as an explicit fold rather than `filter().map().sum()` so the seed
/// and the accumulation order are visible: the persistent index reproduces this
/// exact sum, and it can only do that if it folds the same way, in the same
/// order, from the same `0.0`.
pub(super) fn scanned_frequency(document: &[(String, f32)], term: &str) -> Option<f32> {
    let mut total = 0.0f32;
    let mut found = false;
    for (value, weight) in document {
        if value == term {
            total += weight;
            found = true;
        }
    }
    found.then_some(total)
}
