//! Bounding the terms a corpus is scored on.
//!
//! BM25 here sums over every surviving query-term occurrence for every
//! document, so scoring cost is documents times terms: a 2 KB prompt over a
//! 77k-node source graph spends seconds where a one-line prompt spends
//! milliseconds. Past a few dozen terms the extra ones add little: the sum is
//! carried by the rarest terms, whose inverse document frequency is highest.

use std::collections::BTreeMap;

use crate::context::config::RetrievalConfig;

/// Passed as a term cap by a pass that scores every surviving term.
pub(crate) const UNCAPPED: usize = usize::MAX;

/// What one ranking pass knows about its query besides the terms.
pub(super) struct QueryFrame<'a> {
    pub raw_query: &'a str,
    pub config: &'a RetrievalConfig,
    /// Most surviving term occurrences a document is scored on; see
    /// [`cap_scored_terms`].
    pub term_cap: usize,
}

/// `terms` reduced to at most `cap` occurrences, keeping those with the lowest
/// document frequency (highest IDF) and the order of the rest.
///
/// A term no document holds scores nothing, so it ranks behind every term one
/// does. Ties keep the earlier occurrence, which makes the result a pure
/// function of the query and the corpus. A repeated term spends one slot per
/// repeat, as it contributes once per repeat to the sum.
///
/// Revisit the cap when ranking over long prompts is measured to drop a
/// relevant result its rarest terms did not carry, or when scoring stops
/// growing with the term count.
pub(super) fn cap_scored_terms(
    terms: &[String],
    document_frequencies: &BTreeMap<String, usize>,
    cap: usize,
) -> Vec<String> {
    if terms.len() <= cap {
        return terms.to_vec();
    }
    let frequency = |index: usize| {
        document_frequencies
            .get(&terms[index])
            .copied()
            .unwrap_or(0)
    };
    let mut by_distinctiveness: Vec<usize> = (0..terms.len()).collect();
    by_distinctiveness.sort_by_key(|&index| {
        let frequency = frequency(index);
        (frequency == 0, frequency, index)
    });
    by_distinctiveness.truncate(cap);
    by_distinctiveness.sort_unstable();
    by_distinctiveness
        .into_iter()
        .map(|index| terms[index].clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::prepare_lexical_cached;
    use super::*;

    fn terms(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_string()).collect()
    }

    fn frequencies(entries: &[(&str, usize)]) -> BTreeMap<String, usize> {
        entries
            .iter()
            .map(|(term, count)| ((*term).to_string(), *count))
            .collect()
    }

    #[test]
    fn terms_within_the_cap_are_returned_unchanged() {
        let query = terms(&["beta", "alpha", "beta"]);
        let counts = frequencies(&[("alpha", 1), ("beta", 9)]);

        assert_eq!(cap_scored_terms(&query, &counts, 3), query);
        assert_eq!(cap_scored_terms(&query, &counts, UNCAPPED), query);
    }

    #[test]
    fn the_cap_keeps_the_rarest_occurrences_in_query_order() {
        let query = terms(&["common", "rare", "mid", "rarer", "common"]);
        let counts = frequencies(&[("common", 500), ("mid", 20), ("rare", 3), ("rarer", 1)]);

        assert_eq!(
            cap_scored_terms(&query, &counts, 3),
            terms(&["rare", "mid", "rarer"])
        );
    }

    #[test]
    fn a_term_no_document_holds_ranks_behind_every_term_one_does() {
        let query = terms(&["absent", "frequent", "unlisted"]);
        let counts = frequencies(&[("absent", 0), ("frequent", 4000)]);

        assert_eq!(cap_scored_terms(&query, &counts, 1), terms(&["frequent"]));
    }

    #[test]
    fn equal_frequencies_keep_the_earlier_occurrence() {
        let query = terms(&["first", "second", "third"]);
        let counts = frequencies(&[("first", 7), ("second", 7), ("third", 7)]);

        assert_eq!(
            cap_scored_terms(&query, &counts, 2),
            terms(&["first", "second"])
        );
    }

    #[test]
    fn a_repeated_term_spends_one_slot_per_repeat() {
        let query = terms(&["rare", "rare", "rare", "other"]);
        let counts = frequencies(&[("rare", 1), ("other", 2)]);

        assert_eq!(
            cap_scored_terms(&query, &counts, 2),
            terms(&["rare", "rare"])
        );
    }

    #[test]
    fn a_capped_pass_scores_the_cap_and_still_reports_every_surviving_term() {
        let documents: Vec<Vec<(String, f32)>> = (0..60)
            .map(|index| vec![(format!("word{index:02}"), 1.0)])
            .collect();
        let doc_ids: Vec<String> = (0..60).map(|index| format!("doc{index}")).collect();
        let ids: Vec<&str> = doc_ids.iter().map(String::as_str).collect();
        let query: Vec<String> = (0..40).map(|index| format!("word{index:02}")).collect();
        let raw = query.join(" ");
        let config = RetrievalConfig::default();

        let capped =
            prepare_lexical_cached(&query, &ids, || documents.clone(), &raw, &config, None, 8);
        let uncapped =
            prepare_lexical_cached(&query, &ids, || documents, &raw, &config, None, UNCAPPED);

        assert_eq!(capped.scored_terms.len(), 8);
        assert_eq!(capped.surviving_terms().len(), 40);
        assert_eq!(uncapped.scored_terms.len(), 40);
        assert!(capped.score(60.0, 0).0 > 0.0, "a kept term still scores");
    }
}
