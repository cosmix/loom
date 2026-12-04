use std::ops::Range;

use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{EditBatch, HunkText};

use super::diff::{hunks, Hunk};
use super::merge3::merge3;
use super::position::{
    map_offset, map_range, map_range_batch, map_range_hunks, rematch_quote, Bias, Mapped,
    MappedRange,
};

fn apply(old: &str, hunks: &[Hunk], new: &str) -> String {
    let mut text = String::new();
    let mut cursor = 0;
    for hunk in hunks {
        text.push_str(&old[cursor..hunk.old.start]);
        text.push_str(&new[hunk.new.clone()]);
        cursor = hunk.old.end;
    }
    text.push_str(&old[cursor..]);
    text
}

fn assert_round_trip(old: &str, new: &str) {
    let edits = hunks(old, new);
    for edit in &edits {
        assert!(edit.old.start <= edit.old.end);
        assert!(edit.new.start <= edit.new.end);
        assert!(old.is_char_boundary(edit.old.start) && old.is_char_boundary(edit.old.end));
        assert!(new.is_char_boundary(edit.new.start) && new.is_char_boundary(edit.new.end));
    }
    for pair in edits.windows(2) {
        assert!(pair[0].old.end < pair[1].old.start);
        assert!(pair[0].new.end < pair[1].new.start);
    }
    assert_eq!(apply(old, &edits, new), new, "old text was {old:?}");
}

#[test]
fn test_hunks_round_trip_edge_cases() {
    for (old, new) in [
        ("", ""),
        ("", "é\r\n"),
        ("é\r\n", ""),
        ("same\r\n", "same\r\n"),
        ("a\r\nb\rc\n", "à\rb\r\nc\n"),
        ("a\r", "a\r\n"),
        ("naïve café ☕ ok", "naïve cafè 🦀 ok!"),
        ("middle\n", "start\nmiddle\nend"),
        ("start\nmiddle\nend", "middle\n"),
    ] {
        assert_round_trip(old, new);
    }
    assert!(hunks("same\r\n", "same\r\n").is_empty());
}

#[test]
fn test_hunks_refine_a_word_in_a_changed_line() {
    let old = "naïve café ok\r\n";
    let new = "naïve thé ok\r\n";
    assert_eq!(
        hunks(old, new),
        [Hunk {
            old: 7..12,
            new: 7..11
        }]
    );
}

struct EditRng(u32);

impl EditRng {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % bound
    }

    fn tokens(&mut self, count: usize) -> Vec<&'static str> {
        const TOKENS: &[&str] = &["a", "b", " ", "\t", "\r", "\n", "é", "🦀", "\u{2003}"];
        (0..count)
            .map(|_| TOKENS[self.below(TOKENS.len())])
            .collect()
    }
}

#[test]
fn test_hunks_round_trip_seeded_edits() {
    for seed in [0x7681_fc53, 0x9223_b8d1] {
        let mut rng = EditRng(seed);
        for _ in 0..100 {
            let count = rng.below(80);
            let mut edited = rng.tokens(count);
            let old = edited.concat();
            for _ in 0..5 {
                let start = rng.below(edited.len() + 1);
                let removed = rng.below((edited.len() - start).min(8) + 1);
                let inserted = rng.below(9);
                edited.splice(start..start + removed, rng.tokens(inserted));
            }
            assert_round_trip(&old, &edited.concat());
        }
    }
}

#[test]
fn test_merge3_applies_disjoint_and_identical_edits_once() {
    for (base, ours, theirs, expected) in [
        ("", "", "", ""),
        ("", "", "é\r\n", "é\r\n"),
        ("a b c\r\n", "A b c\r\n", "a b C\r\n", "A b C\r\n"),
        ("a\rb\r", "a\rb\r", "a\rB\r", "a\rB\r"),
        ("α\nβ\n", "inserted\nα\nβ\n", "β\n", "inserted\nβ\n"),
        ("", "same", "same", "same"),
        (
            "first\nsame\nlast\n",
            "extra\nfirst\nSAME\nlast\n",
            "first\nSAME\nlast\n",
            "extra\nfirst\nSAME\nlast\n",
        ),
    ] {
        let merged = merge3(base, ours, theirs);
        assert_eq!(merged.text, expected);
        assert!(merged.overlaps.is_empty(), "{merged:?}");
    }
}

#[test]
fn test_merge3_reports_conflicting_insertions_and_replacements() {
    for (base, ours, theirs, expected, region) in [
        ("", "é", "🦀", "🦀é", 0..6),
        ("a b c", "a B c", "a β c", "a βB c", 2..5),
        (
            "head\nalpha\ntail\n",
            "head\ntail\n",
            "head\nBETA\ntail\n",
            "head\nBETA\ntail\n",
            5..10,
        ),
        (
            "head a\tb c\ntail\n",
            "head ours\ntail\n",
            "head A\tb C\ntail\n",
            "head A\tb Cours\ntail\n",
            5..14,
        ),
    ] {
        let merged = merge3(base, ours, theirs);
        assert_eq!(merged.text, expected);
        assert_eq!(merged.overlaps, [region]);
    }
}

#[test]
fn test_map_offset_with_bias_and_edits() {
    use Bias::{After, Before};
    use Mapped::{At, Removed};

    for (old, new, offset, bias, expected) in [
        ("", "", usize::MAX, After, At(0)),
        ("", "é", 0, Before, At(0)),
        ("", "é", 0, After, At(2)),
        ("é", "é", 1, Before, At(0)),
        ("é\r\n", "head\r\né\r\nend", 1, Before, At(0)),
        ("é\r\n", "head\r\né\r\nend", 1, After, At(8)),
        ("é\r\n", "head\r\né\r\nend", 4, Before, At(10)),
        ("é\r\n", "head\r\né\r\nend", usize::MAX, After, At(13)),
        ("head\n🦀\nend", "head\nend", 6, After, Removed),
        ("café, fox", "red café! fox", 4, Before, At(7)),
        ("café, fox", "red café! fox", 4, After, At(9)),
        ("café-fox", "café-bear,café-fox!", 4, Before, At(14)),
        ("left old right", "left new right", 7, After, At(5)),
    ] {
        let mapped = map_offset(old, new, offset, bias);
        assert_eq!(mapped, expected, "{old:?} -> {new:?} at {offset} {bias:?}");
        if let At(at) = mapped {
            assert!(new.is_char_boundary(at));
        }
    }
}

#[test]
fn test_map_range_for_utf8_edges_and_replacements() {
    use MappedRange::{Kept, Moved, Removed};

    for (old, new, range, expected) in [
        ("", "", 0..0, Kept(0..0)),
        ("", "é", 0..0, Kept(2..2)),
        ("é\r\n", "head\r\né\r\nend", 1..2, Kept(6..8)),
        ("é\r\n", "head\r\né\r\nend", 0..usize::MAX, Kept(6..10)),
        ("é", "é", 1..1, Kept(0..0)),
        ("abc", "xyz", Range { start: 2, end: 1 }, Removed),
        ("The cat", "There is a cat", 0..3, Removed),
        ("beta\nkeep beta\n", "keep beta\n", 0..4, Removed),
        (
            "beta\nkeep beta\nstay\n",
            "keep beta\nstay\nbeta\n",
            0..4,
            Moved(15..19),
        ),
        ("café, fox", "red café! fox", 0..5, Moved(4..9)),
        ("café, fox", "red café! fox", 0..9, Moved(4..13)),
        (
            "head\ncafé\ntail\nlower\n",
            "head\ntail\nlower\ncafé\n",
            5..10,
            Moved(16..21),
        ),
        ("head\ncafé\ntail\n", "head\ntail\n", 5..10, Removed),
    ] {
        let mapped = map_range(old, new, range.clone());
        assert_eq!(mapped, expected, "{old:?} -> {new:?} for {range:?}");
        if let Kept(range) | Moved(range) = mapped {
            assert!(range.start <= range.end);
            assert!(new.is_char_boundary(range.start) && new.is_char_boundary(range.end));
        }
    }
}

#[test]
fn test_map_range_hunks_with_insertions_deletions_and_replacements() {
    use MappedRange::{Kept, Moved, Removed};

    let edits = [
        Hunk {
            old: 0..0,
            new: 0..2,
        },
        Hunk {
            old: 4..7,
            new: 6..6,
        },
        Hunk {
            old: 10..12,
            new: 9..13,
        },
        Hunk {
            old: 15..15,
            new: 16..18,
        },
    ];
    for (range, expected) in [
        (0..0, Kept(2..2)),
        (0..4, Kept(2..6)),
        (4..7, Removed),
        (5..6, Removed),
        (6..6, Removed),
        (3..5, Moved(5..6)),
        (7..10, Kept(6..9)),
        (11..12, Moved(9..13)),
        (12..15, Kept(13..16)),
        (14..16, Moved(15..19)),
        (15..16, Kept(18..19)),
        (Range { start: 12, end: 10 }, Removed),
        (usize::MAX..usize::MAX, Kept(usize::MAX..usize::MAX)),
    ] {
        assert_eq!(
            map_range_hunks(&edits, range.clone()),
            expected,
            "{range:?}"
        );
    }
}

#[test]
fn test_map_range_hunks_with_adjacent_insertion_and_deletion() {
    let adjacent = [
        Hunk {
            old: 1..1,
            new: 1..3,
        },
        Hunk {
            old: 1..4,
            new: 3..3,
        },
    ];
    assert_eq!(map_range_hunks(&adjacent, 1..4), MappedRange::Removed);
}

#[test]
fn test_rematch_quote_with_exact_and_word_run_ambiguity() {
    for (text, quote, expected) in [
        ("", "", None),
        ("text", "", None),
        ("banana", "ana", None),
        ("aa café\r\nzz", "café", Some(3..8)),
        ("café and café", "café", None),
        ("red fox; red fox", "red fox missing", None),
        ("red fox; blue jay", "red fox blue jay", Some(0..17)),
        ("red fox; and blue jay", "red fox blue jay", None),
        ("red fox", "red fox red fox", Some(0..7)),
        ("a red\r\nfox!", "red fox jumps", Some(2..10)),
        ("fox only", "red fox jumps", None),
        ("foxglove", "red fox", None),
        ("the", "The", None),
    ] {
        for hint in [0, text.len(), usize::MAX] {
            assert_eq!(
                rematch_quote(text, quote, hint),
                expected,
                "{text:?}, {quote:?}"
            );
        }
    }
}

fn batch_hunk(start: usize, new_start: usize, removed: &str, inserted: &str) -> HunkText {
    HunkText {
        old: start..start + removed.len(),
        new: new_start..new_start + inserted.len(),
        removed: removed.to_owned(),
        inserted: inserted.to_owned(),
    }
}

#[test]
fn test_map_range_batch_consecutive_equal_length_replacements() {
    use MappedRange::{Kept, Moved, Removed};

    // Both sentences occupy the same number of bytes before and after each edit.
    for (seq, old, new, expected_left, expected_right) in [
        (1, "red cat", "tan cat", Removed, Moved(6..9)),
        (2, "tan cat", "tan fox", Moved(2..5), Removed),
    ] {
        let batch = EditBatch {
            path: "product/f/a.md".into(),
            seq,
            author: Author::Repository,
            hunks: vec![batch_hunk(2, 2, old, new)],
            before_len: 10,
            after_len: 10,
        };
        for (range, expected) in [
            (2..5, expected_left),
            (6..9, expected_right),
            (9..10, Kept(9..10)),
        ] {
            assert_eq!(map_range_batch(&batch, range), expected, "{old} -> {new}");
        }
    }
}

#[test]
fn test_map_range_batch_maps_across_multiple_hunks() {
    use MappedRange::{Kept, Moved, Removed};

    // Before: "red cat | wet dog". After: "éred fox | dry dog".
    let batch = EditBatch {
        path: "product/f/a.md".into(),
        seq: 1,
        author: Author::Repository,
        hunks: vec![
            batch_hunk(0, 0, "", "é"),
            batch_hunk(0, 2, "red cat", "red fox"),
            batch_hunk(10, 12, "wet dog", "dry dog"),
        ],
        before_len: 17,
        after_len: 19,
    };
    for (range, expected) in [
        (0..3, Moved(2..5)),
        (4..7, Removed),
        (7..10, Kept(9..12)),
        (4..13, Moved(9..12)),
        (14..17, Moved(16..19)),
        (17..17, Kept(19..19)),
    ] {
        assert_eq!(map_range_batch(&batch, range), expected);
    }
}
