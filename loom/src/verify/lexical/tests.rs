//! Engine cases: nesting, unterminated forms, comment and literal order, cost bound, `span_at`.

use std::time::{Duration, Instant};

use super::{lex_spans, span_at, Span, SpanKind, Syntax};

/// Lexes `content` under the syntax `id` as one `"<kind>:<text>"` string per span.
pub(super) fn render(content: &str, id: &str) -> Vec<String> {
    let syntax = Syntax::for_id(id).expect("syntax id");
    lex_spans(content, syntax)
        .iter()
        .map(|span| {
            let kind = match span.kind {
                SpanKind::LineComment => "line",
                SpanKind::BlockComment => "block",
                SpanKind::Literal => "lit",
            };
            format!("{kind}:{}", &content[span.start..span.end])
        })
        .collect()
}

#[test]
fn comment_before_literal_order() {
    assert_eq!(render("assert!(x /* ) */);", "rust"), ["block:/* ) */"]);
    assert_eq!(
        render("f(a /* don't */)", "javascript"),
        ["block:/* don't */"]
    );
    assert_eq!(
        render("\"// no\" // yes", "c"),
        ["lit:\"// no\"", "line:// yes"]
    );
}

#[test]
fn nested_block_comments_need_every_closer() {
    assert_eq!(
        render("/* a /* b */ c */ d", "rust"),
        ["block:/* a /* b */ c */"]
    );
    assert_eq!(render("/* a /* b */ c */ d", "c"), ["block:/* a /* b */"]);
}

#[test]
fn unterminated_single_line_literal_stops_at_the_line_break() {
    for id in ["javascript", "go", "c", "java", "css"] {
        assert_eq!(render("x = \"abc\ny = 1", id), ["lit:\"abc"], "syntax {id}");
    }
}

#[test]
fn unterminated_block_comment_runs_to_end_of_file() {
    for id in ["rust", "javascript", "c", "css", "sql"] {
        assert_eq!(
            render("a /* b\nc\n", id),
            ["block:/* b\nc\n"],
            "syntax {id}"
        );
    }
}

#[test]
fn unterminated_multi_line_literal_runs_to_end_of_file() {
    assert_eq!(render("a = `b\nc\n", "javascript"), ["lit:`b\nc\n"]);
    assert_eq!(render("a = r#\"b\"\nc", "rust"), ["lit:r#\"b\"\nc"]);
}

#[test]
fn a_trailing_backslash_stays_inside_the_content() {
    assert_eq!(render("\"a\\", "rust"), ["lit:\"a\\"]);
}

#[test]
fn a_line_of_failing_regex_candidates_lexes_quickly() {
    let content = "(/[".repeat(200_000);
    let syntax = Syntax::for_id("javascript").expect("syntax id");
    let started = Instant::now();
    let spans = lex_spans(&content, syntax);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "took {:?}",
        started.elapsed()
    );
    assert!(spans.is_empty());
}

#[test]
fn span_at_covers_start_through_last_byte_only() {
    let content = "a // b\n\"cd\" e /* f */";
    let syntax = Syntax::for_id("rust").expect("syntax id");
    let spans = lex_spans(content, syntax);
    assert_eq!(spans.len(), 3);
    for span in &spans {
        assert_eq!(span_at(&spans, span.start), Some(span));
        assert_eq!(span_at(&spans, span.end - 1), Some(span));
        assert_ne!(span_at(&spans, span.end), Some(span));
    }
    for offset in [0, 1, 6, 11, 12, content.len()] {
        assert_eq!(span_at(&spans, offset), None, "offset {offset}");
    }
    assert_eq!(span_at(&[] as &[Span], 0), None);
}
