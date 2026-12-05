use super::*;
use crate::planning::summary::evaluate::{CitationEval, SentenceState, SummaryEval, SummaryState};

#[test]
fn test_locate_nested_headings_and_preamble() {
    let source = Source::new("🌱\n# A\n## Nested\nx\n# A\nend".into());
    let path = Path::new("doc/a.md");
    let (bytes, passage) = source.passage(path, "a").unwrap();
    assert_eq!(passage.quote, "# A\n## Nested\nx\n");
    assert_eq!((bytes.start, passage.start), (5, 3));
    assert_eq!(source.passage(path, "").unwrap().1.quote, "🌱\n");
    assert_eq!(source.passage(path, "a-1").unwrap().1.quote, "# A\nend");
    assert!(source.passage(path, "missing").is_none());
}

fn sentence(id: &str, links: Vec<LinkTarget>) -> SentenceEval {
    SentenceEval {
        id: id.into(),
        line: 1,
        text: id.into(),
        state: SentenceState::Current,
        citations: links
            .into_iter()
            .map(|target| CitationEval {
                target,
                current: true,
            })
            .collect(),
    }
}

#[test]
fn test_overview_unions_cited_sentences() {
    let source = |anchor: &str| LinkTarget::Source {
        path: "doc/product/f/index.md".into(),
        anchor: anchor.into(),
    };
    let member = SummaryEval {
        id: "member".into(),
        source: None,
        state: SummaryState::Current,
        file: None,
        sentences: vec![
            sentence("a", vec![source("one")]),
            sentence("b", vec![source("two"), source("one")]),
        ],
        claim: None,
        error: None,
    };
    let eval = Evaluation {
        summaries: [(member.id.clone(), member)].into(),
        scopes: Default::default(),
        orphans: vec![],
    };
    let link = |id: &str| LinkTarget::Sentence {
        summary: "member".into(),
        id: id.into(),
    };
    let overview = sentence("top", vec![link("a"), link("b"), link("missing")]);
    let found = targets(&eval, "overview", &overview, &["member"].into());
    assert_eq!(
        found
            .into_iter()
            .map(|(_, anchor)| anchor)
            .collect::<Vec<_>>(),
        ["one", "two"]
    );
}

#[test]
fn test_sentence_cites_only_second_thread_passage() {
    let sentence = CitedSentence {
        id: "s".into(),
        passages: vec![("k2".into(), 0..20)],
    };
    let spans = [("k", 40..50), ("k2", 0..10)].map(|(key, range)| ThreadSpan {
        id: "t2".into(),
        doc_key: key.into(),
        range,
        summary_id: Some("summary".into()),
    });
    let placed = place(&[sentence], &spans, "summary");
    assert_eq!(placed.by_sentence["s"], ["t2"]);
    assert!(placed.not_in_summary.is_empty());
}
