use super::*;

fn full_counts(old: &str, new: &str) -> (u32, u32) {
    hunk_line_counts(old, new, &hunks(old, new))
}

#[test]
fn test_trimmed_counts_agree_with_the_whole_diff_when_no_edge_line_repeats() {
    let long = "a paragraph of stable text\n".repeat(400);
    let cases = [
        (String::new(), "one\n".to_owned()),
        ("one\n".to_owned(), String::new()),
        ("a\nb".to_owned(), "a\nb".to_owned()),
        ("a\nb".to_owned(), "a\n".to_owned()),
        ("a\nb".to_owned(), "a\nbc".to_owned()),
        ("x\n".to_owned(), "x\nx\n".to_owned()),
        (
            "one\ntwo\nthree\n".to_owned(),
            "one\n2\nthree\nfour".to_owned(),
        ),
        (
            "one\n2\nthree\nfour".to_owned(),
            "zero\none\n2\nthree\nfour\n".to_owned(),
        ),
        (
            format!("{long}old line\n{long}"),
            format!("{long}new line\n{long}"),
        ),
        (format!("{long}tail"), format!("{long}tail\nmore")),
        (format!("head\n{long}"), long.clone()),
        (format!("{long}é\n"), format!("{long}è\n")),
    ];
    for (old, new) in &cases {
        assert_eq!(
            line_counts(old, new),
            full_counts(old, new),
            "{old:?} -> {new:?}"
        );
    }
}

#[test]
fn test_a_line_repeated_in_a_trimmed_edge_can_change_the_counts() {
    // Trimmed, the remaining `X` is unique and anchors the Patience diff elsewhere.
    let (old, new) = ("X\nX\nA\nA\nA\n", "X\nA\nA\nA\nX\n");
    assert_eq!(full_counts(old, new), (1, 1));
    assert_eq!(line_counts(old, new), (3, 3));
}

#[test]
fn test_only_the_changed_lines_are_diffed() {
    let long = "stable\n".repeat(2000);
    let old = format!("{long}before\n{long}");
    let new = format!("{long}after\n{long}");
    assert_eq!(changed_lines(&old, &new), ("before\n", "after\n"));
    assert_eq!(changed_lines("same\n", "same\n"), ("", ""));
}
