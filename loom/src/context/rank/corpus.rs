//! The document-agnostic corpus machinery both channels score through:
//! per-document weighted tokens, document frequencies, query-term stopwording,
//! and BM25.
//!
//! Both the knowledge and source rankers use these statistics.
//!
//! ## Two representations, one arithmetic
//!
//! A corpus reaches this module in one of two shapes: freshly tokenized by the
//! caller (the scan), or read back from the persistent inverted index
//! ([`crate::context::lexical_index`], A.13). They must score IDENTICALLY —
//! bit for bit, including `matched_term_count` — because which one a given
//! prompt gets depends on nothing but whether a cache file happened to be
//! warm. So the BM25 formula is written ONCE, in [`score_terms`], and the two
//! representations differ only in the closure that answers "what weight does
//! this document give this term?". WHICH terms are scored at all is a separate
//! question, answered once for both representations in [`stopwords`].

use crate::context::config::RetrievalConfig;
use crate::context::lexical_index::{naming_terms_of, LexicalCache, LexicalIndex, QueryPostings};
use std::collections::{BTreeMap, BTreeSet};

/// How a prepared corpus answers term-weight questions.
enum LexicalDocuments {
    /// Per-document weighted tokens, derived this run. The correctness oracle.
    Scanned(Vec<Vec<(String, f32)>>),
    /// Postings read back from the persistent index, for the surviving terms.
    Indexed(QueryPostings),
}

/// Query-dependent corpus statistics that do not depend on what a document
/// *is*: the surviving query terms, per-document weighted tokens and lengths,
/// the corpus average length, and per-term document frequencies.
pub(crate) struct LexicalCorpus {
    /// Query terms that SURVIVED stopwording, in query order, repeats intact.
    /// What candidacy and naming questions are asked of; [`Self::scored_terms`]
    /// is what a document's score sums over.
    query_terms: Vec<String>,
    /// The surviving terms a document is scored on: `query_terms` itself, or
    /// its most distinctive occurrences when the pass capped them
    /// ([`cap_scored_terms`]), in query order.
    scored_terms: Vec<String>,
    /// The corpus itself, in whichever representation this pass obtained.
    /// Private, and reachable only through [`LexicalCorpus::score`]: a caller
    /// that reached past it would have to handle both representations, and the
    /// one that forgot to would silently score every document zero.
    documents: LexicalDocuments,
    /// Token count per document, in corpus order.
    lengths: Vec<usize>,
    /// Mean document length; `0.0` for an empty corpus.
    average_length: f32,
    /// How many documents contain each query term — EVERY tokenized term, not
    /// just the survivors. The dropped ones stay because the exact-rung gate
    /// (`lexical::ExactGate`) asks this map how rare a candidate's name is, and
    /// the names it most needs to reject are exactly the ubiquitous words
    /// stopwording just dropped. Serving `0` for "point" because "point" was
    /// dropped would readmit every prose word the gate exists to keep out.
    pub(crate) document_frequencies: BTreeMap<String, usize>,
    /// Query terms dropped before scoring, deduplicated in first-seen order.
    /// Reported on [`crate::context::schema::ContextPack::dropped_terms`].
    pub(crate) dropped_terms: Vec<String>,
    /// Scored terms only the rescue floor put back; see [`Self::naming_matches`].
    rescued_terms: BTreeSet<String>,
}

impl LexicalCorpus {
    /// The query terms this pass scores, repeats intact and in query order.
    ///
    /// Exposed for a candidacy question rather than a scoring one: the source
    /// channel asks whether the prompt supplied every word of a node's own name
    /// (`rank_source::candidacy`), and a name part that stopwording dropped was
    /// never going to match anything, so counting it as supplied would admit a
    /// node on evidence no document ever saw. `score` remains the only way to
    /// turn these into a number.
    pub(crate) fn surviving_terms(&self) -> &[String] {
        &self.query_terms
    }

    /// How many DISTINCT scored terms occur in `name_terms`, the tokens a
    /// document is named by. Neither a function word (headings are phrased with
    /// them; no prompt names a topic by one) nor a rescued term (ubiquitous by
    /// construction) counts, so a prompt answered on rescued terms names nothing.
    pub(crate) fn naming_matches(&self, name_terms: &BTreeSet<String>) -> usize {
        name_terms
            .iter()
            .filter(|term| self.query_terms.contains(*term))
            .filter(|term| !self.rescued_terms.contains(*term))
            .filter(|term| !stopwords::is_function_word(term))
            .count()
    }

    /// BM25 score and distinct-matched-term count for the document at `index`.
    ///
    /// The one way to score a prepared corpus. Both arms feed the same
    /// [`score_terms`], so the only difference between them is where a term's
    /// weight comes from.
    pub(crate) fn score(&self, corpus_size: f32, index: usize) -> (f32, usize) {
        match &self.documents {
            LexicalDocuments::Scanned(documents) => score_bm25(
                &self.scored_terms,
                &self.document_frequencies,
                documents,
                &self.lengths,
                self.average_length,
                corpus_size,
                index,
            ),
            LexicalDocuments::Indexed(postings) => score_terms(
                &self.scored_terms,
                &self.document_frequencies,
                self.lengths[index],
                self.average_length,
                corpus_size,
                |term: &str| postings.weighted_frequency(term, index),
            ),
        }
    }
}

/// Assemble the loop-invariant statistics for one ranking pass, dropping the
/// query terms that carry no information about this corpus.
///
/// The scan path: document frequencies are counted over freshly tokenized
/// documents here, while WHICH of the query's terms survive counting them is
/// decided in [`assemble`], the one place that partitions. See [`stopwords`]
/// for why the surviving set is derived from this corpus rather than from a
/// fixed English list of stopwords, and for the rescue floor that keeps a
/// query whose every term the corpus has grown around from retrieving nothing
/// at all.
pub(crate) fn prepare_lexical(
    query_terms: &[String],
    documents: Vec<Vec<(String, f32)>>,
    raw_query: &str,
    config: &RetrievalConfig,
) -> LexicalCorpus {
    let naming_terms = naming_terms_of(&documents);
    let frame = QueryFrame {
        raw_query,
        config,
        term_cap: UNCAPPED,
    };
    scan(query_terms, documents, &naming_terms, &frame)
}

/// [`prepare_lexical`] once the naming terms are known: derived by the caller,
/// or taken off the index a miss just built, so a miss derives them once.
fn scan(
    query_terms: &[String],
    documents: Vec<Vec<(String, f32)>>,
    naming_terms: &BTreeSet<String>,
    frame: &QueryFrame<'_>,
) -> LexicalCorpus {
    let lengths: Vec<usize> = documents.iter().map(Vec::len).collect();

    // Document frequency per query term is loop-invariant: it scans every
    // document but does not depend on which document is currently being
    // scored. Computed once here instead of inside the per-document loop.
    let mut document_frequencies: BTreeMap<String, usize> = BTreeMap::new();
    for term in query_terms {
        document_frequencies.entry(term.clone()).or_insert_with(|| {
            documents
                .iter()
                .filter(|document| document.iter().any(|(value, _)| value == term))
                .count()
        });
    }

    assemble(
        query_terms,
        |_| LexicalDocuments::Scanned(documents),
        lengths,
        document_frequencies,
        naming_terms,
        frame,
    )
}

/// [`prepare_lexical`], but reading the persistent inverted index when it is
/// warm and building it when it is not.
///
/// `build_documents` is a closure, not a `Vec`, because skipping it IS the
/// optimization: tokenizing ~7,900 source nodes is the single largest cost in a
/// prompt-time retrieval, and a hit must not pay it. `doc_ids` are the corpus's
/// document identities in corpus order — cheap to collect, and what proves a
/// warm file describes THIS corpus and not a same-revision-different-documents
/// one.
///
/// A miss falls back to the full scan and then writes the index, best-effort:
/// see [`LexicalCache`], where every failure is a `debug!` line and never an
/// error, because a checkout that cannot write a cache must still retrieve.
///
/// `term_cap` bounds how many surviving term occurrences each document is
/// scored on, see [`cap_scored_terms`]; [`UNCAPPED`] scores them all.
pub(crate) fn prepare_lexical_cached<F>(
    query_terms: &[String],
    doc_ids: &[&str],
    build_documents: F,
    raw_query: &str,
    config: &RetrievalConfig,
    cache: Option<&LexicalCache>,
    term_cap: usize,
) -> LexicalCorpus
where
    F: FnOnce() -> Vec<Vec<(String, f32)>>,
{
    let frame = QueryFrame {
        raw_query,
        config,
        term_cap,
    };
    if let Some(index) = cache.and_then(|cache| cache.load(doc_ids)) {
        return from_index(query_terms, &index, &frame);
    }
    let documents = build_documents();
    // Scoped so the postings are freed before scoring, as on the indexed path.
    let naming_terms = match cache {
        Some(cache) => {
            let index = LexicalIndex::build(cache.revision(), doc_ids, &documents);
            cache.save(&index);
            index.naming_terms().clone()
        }
        None => naming_terms_of(&documents),
    };
    scan(query_terms, documents, &naming_terms, &frame)
}

/// Prepare a corpus from a warm index instead of from documents.
///
/// `lengths` and the document frequencies are recomputed here rather than read
/// from the file — see `lexical_index`'s module docs on why a derived value is
/// not persisted. Everything downstream of them, the partition included, is
/// [`assemble`]'s, which is what makes this path and the scan agree by
/// construction rather than by two call sites remembering to.
fn from_index(
    query_terms: &[String],
    index: &LexicalIndex,
    frame: &QueryFrame<'_>,
) -> LexicalCorpus {
    let lengths = index.lengths();
    let document_frequencies = index.document_frequencies(query_terms);
    assemble(
        query_terms,
        |surviving| LexicalDocuments::Indexed(index.project(surviving)),
        lengths,
        document_frequencies,
        index.naming_terms(),
        frame,
    )
}

/// Finish a corpus once its lengths and frequencies are known: partition the
/// query, build the representation over the terms that survived, and construct
/// the [`LexicalCorpus`].
///
/// The single place a corpus is constructed AND the single call to
/// [`stopwords::partition_terms`] anywhere. Construction alone was already
/// centralized so the two paths could not disagree about a derived field;
/// folding the partition in extends that to which terms are SCORED, which is
/// the difference a cache hit and a cache miss must never have. A future path
/// cannot partition its own way by passing one argument differently — it would
/// have to be written past this function entirely.
///
/// The surviving terms the documents are scored on are then capped by
/// [`cap_scored_terms`]; candidacy and naming still see all of them.
///
/// `documents` is a closure over the surviving terms because the indexed path
/// projects its postings from exactly them: only terms that will be scored are
/// decoded, and the parsed index — megabytes of postings for the whole
/// vocabulary — is dropped as its caller returns. The scan path already holds
/// its documents and ignores the argument.
fn assemble(
    query_terms: &[String],
    documents: impl FnOnce(&[String]) -> LexicalDocuments,
    lengths: Vec<usize>,
    document_frequencies: BTreeMap<String, usize>,
    naming_terms: &BTreeSet<String>,
    frame: &QueryFrame<'_>,
) -> LexicalCorpus {
    let partition = stopwords::partition_terms(
        query_terms,
        &document_frequencies,
        lengths.len(),
        naming_terms,
        frame.raw_query,
        frame.config,
    );
    let scored_terms =
        cap_scored_terms(&partition.surviving, &document_frequencies, frame.term_cap);
    let documents = documents(&scored_terms);
    LexicalCorpus {
        query_terms: partition.surviving,
        scored_terms,
        documents,
        average_length: mean_length(&lengths),
        lengths,
        document_frequencies,
        dropped_terms: partition.dropped,
        rescued_terms: partition.rescued,
    }
}

/// Mean document length, `0.0` for an empty corpus.
///
/// One expression, called by both paths: BM25's length normalization divides by
/// this, so a scanned corpus and an indexed one computing it even one ULP apart
/// would score every document differently.
fn mean_length(lengths: &[usize]) -> f32 {
    if lengths.is_empty() {
        return 0.0;
    }
    lengths.iter().sum::<usize>() as f32 / lengths.len() as f32
}

/// Corpus-derived query stopwording and its rescue floor. A child module rather
/// than more of this file: it shares nothing with the BM25 arithmetic above but
/// the `(term, df)` map, and both halves are dense enough to be read alone.
mod bm25;
pub(crate) use bm25::score_bm25;
use bm25::score_terms;
mod stopwords;

mod term_cap;
pub(crate) use term_cap::UNCAPPED;
use term_cap::{cap_scored_terms, QueryFrame};
