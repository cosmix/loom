use std::fs;

use super::*;

#[test]
fn keeps_first_and_last_lines_with_utf8_at_both_cuts() {
    let first = "FIRST-LINE\n";
    let last = "LAST-ASSERTION left == right\n";
    let mut bytes = vec![b'a'; 40_000];
    bytes[..first.len()].copy_from_slice(first.as_bytes());
    bytes[40_000 - last.len()..].copy_from_slice(last.as_bytes());
    bytes[40_000 - last.len() - 1] = b'\n';
    let tail_start = bytes.len() - EXCERPT_TAIL_BYTES;
    for cut in [EXCERPT_HEAD_BYTES, tail_start] {
        bytes[cut - 1..=cut].copy_from_slice("é".as_bytes());
    }
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.is_char_boundary(EXCERPT_HEAD_BYTES));
    assert!(!text.is_char_boundary(tail_start));
    let excerpt = head_and_tail(&text, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES);
    assert_eq!(
        excerpt,
        "FIRST-LINE\n[... 39961 bytes omitted ...]\nLAST-ASSERTION left == right\n"
    );
    assert!(excerpt.len() <= EXCERPT_HEAD_BYTES + EXCERPT_TAIL_BYTES + 64);
}

#[test]
fn cuts_unbroken_lines_at_char_boundaries() {
    assert_eq!(
        head_and_tail("aé123456éz", 2, 2),
        "a\n[... 10 bytes omitted ...]\nz"
    );
    assert_eq!(
        head_and_tail("abcdefghij", 2, 2),
        "ab\n[... 6 bytes omitted ...]\nij"
    );
}

#[test]
fn keeps_the_end_of_a_final_line_longer_than_the_tail_budget() {
    let expected = "ab\n[... 6 bytes omitted ...]\nhij\n";
    assert_eq!(head_and_tail("ab\ncdefghij\n", 2, 4), expected);
    assert_eq!(
        head_and_tail("ab\ncdefg\n\n", 2, 4),
        "ab\n[... 4 bytes omitted ...]\nfg\n\n"
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("long-last.log");
    fs::write(&path, "ab\ncdefghij\n").unwrap();
    assert_eq!(
        read_head_and_tail(&path, 2, 4).unwrap(),
        (expected.into(), 12)
    );
}

#[test]
fn keeps_the_start_of_a_long_line_after_a_leading_blank_line() {
    let expected = "\nabc\n[... 5 bytes omitted ...]\nij";
    assert_eq!(head_and_tail("\nabcdefghij", 4, 2), expected);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("blank-first.log");
    fs::write(&path, "\nabcdefghij").unwrap();
    assert_eq!(
        read_head_and_tail(&path, 4, 2).unwrap(),
        (expected.into(), 11)
    );
}

#[test]
fn borrows_text_within_the_budget() {
    let text = "x".repeat(100);
    assert!(matches!(head_and_tail(&text, 70, 30), Cow::Borrowed(value) if value == text));
}

#[test]
fn prefers_line_breaks_and_counts_all_omitted_bytes() {
    let text = "one\n123456789\nlast";
    let expected = "one\n[... 11 bytes omitted ...]\nlast";
    assert_eq!(head_and_tail(text, 6, 6), expected);
    assert_eq!(head_and_tail(text, 3, 5), expected);
}

#[test]
fn reads_a_bounded_excerpt_from_a_large_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("large.log");
    let mut text = "a".repeat(1024 * 1024);
    text.replace_range(..6, "first\n");
    text.replace_range(text.len() - 6.., "\nlast\n");
    fs::write(&path, &text).unwrap();

    let (excerpt, size) =
        read_head_and_tail(&path, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES).unwrap();
    assert_eq!(size, 1024 * 1024);
    assert_eq!(
        excerpt,
        head_and_tail(&text, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES)
    );
    assert!(excerpt.len() <= EXCERPT_HEAD_BYTES + EXCERPT_TAIL_BYTES + 64);
}

#[test]
fn reads_a_small_file_whole() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("small.log");
    fs::write(&path, "small é\n").unwrap();
    assert_eq!(
        read_head_and_tail(&path, 4, 5).unwrap(),
        ("small é\n".into(), 9)
    );
}

#[test]
fn drops_characters_cut_by_the_window_and_counts_omitted_raw_bytes() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("utf8.log");
    fs::write(&path, "é123é").unwrap();
    assert_eq!(
        read_head_and_tail(&path, 1, 1).unwrap(),
        ("\n[... 7 bytes omitted ...]\n".into(), 7)
    );
}

#[test]
fn a_long_multibyte_line_is_cut_between_characters() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("euro.log");
    let text = "€".repeat(4000);
    fs::write(&path, &text).unwrap();

    let (excerpt, _) = read_head_and_tail(&path, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES).unwrap();

    assert!(!excerpt.contains('\u{FFFD}'));
    assert_eq!(
        excerpt,
        head_and_tail(&text, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES)
    );
}
