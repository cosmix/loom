//! By-model block contracts.

use super::*;
use crate::tokens::TokenUsage;

fn entry(model: &str, effort: Option<&str>, usage: [u64; 4]) -> ModelUsage {
    ModelUsage {
        model: model.into(),
        effort: effort.map(str::to_owned),
        total: TokenUsage {
            input: usage[0],
            cache_write: usage[1],
            cache_read: usage[2],
            output: usage[3],
        },
    }
}

fn four() -> Vec<ModelUsage> {
    vec![
        entry(
            "claude-sonnet-5-6",
            Some("medium"),
            [50_000, 900_000, 13_000_000, 160_000],
        ),
        entry(
            "claude-opus-5-6",
            Some("xhigh"),
            [30_000, 450_000, 7_000_000, 80_000],
        ),
        entry(
            "gpt-6.2-sol",
            Some("xhigh"),
            [30_000, 300_000, 4_000_000, 50_000],
        ),
        entry(
            "claude-opus-5-6",
            Some("high"),
            [10_000, 150_000, 2_000_000, 20_000],
        ),
    ]
}

fn text(line: &Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

fn texts(models: &[ModelUsage], width: u16) -> Vec<String> {
    model_lines(models, width).iter().map(text).collect()
}

#[test]
fn test_title_and_model_rows_in_share_order() {
    let rows = texts(&four(), 132);
    assert_eq!(rows[0], " BY MODEL · weighted share · fresh so far");
    // Weighted: sonnet 50k + 1125k + 800k + 1300k = 3275k; opus 1692.5k + 497.5k
    // = 2190k; sol 1055k; sum 6520k, so 50%, 34% and 16%. The numbers are fresh.
    for needle in ["claude-sonnet-5-6", "50%", "1.11M"] {
        assert!(rows[1].contains(needle), "{needle}: {rows:#?}");
    }
    for needle in ["claude-opus-5-6", "34%", "740k"] {
        assert!(rows[3].contains(needle), "{needle}: {rows:#?}");
    }
}

#[test]
fn test_effort_rows_follow_their_model() {
    let rows = texts(&four(), 132);
    for needle in ["xhigh", "560k", "7.00M"] {
        assert!(rows[4].contains(needle), "{needle}: {rows:#?}");
    }
    for needle in ["high", "180k", "2.00M"] {
        assert!(rows[5].contains(needle), "{needle}: {rows:#?}");
    }
    assert!(rows[6].contains("gpt-6.2-sol") && rows[6].contains("16%"));
}

#[test]
fn test_empty_or_zero_input_gives_no_lines() {
    assert!(model_lines(&[], 132).is_empty());
    assert!(model_lines(&[entry("m", None, [0, 0, 0, 0])], 132).is_empty());
}

#[test]
fn test_narrow_width_drops_the_bar() {
    let rows = texts(&four(), 50);
    assert!(rows.iter().all(|row| !row.contains('█')), "{rows:#?}");
    assert!(rows[1].contains("50%"));
    assert!(texts(&four(), 80)[1].contains('█'));
}

#[test]
fn test_no_line_exceeds_the_width() {
    for width in [50, 80, 132] {
        for row in texts(&four(), width) {
            assert!(row.chars().count() <= usize::from(width), "{width}: {row}");
        }
    }
}

#[test]
fn test_missing_effort_shows_a_dash() {
    let rows = texts(&[entry("other", None, [1, 2, 3, 4])], 132);
    assert!(rows[2].contains('—'), "{rows:#?}");
}

/// `count` models in descending order, one effort row each.
fn many(count: u64) -> Vec<ModelUsage> {
    (0..count)
        .map(|n| entry(&format!("model-{n}"), Some("high"), [0, 0, 0, 1_000 - n]))
        .collect()
}

#[test]
fn test_rows_are_cut_to_the_block_maximum() {
    let rows = texts(&many(8), 132);
    assert_eq!(rows.len(), MODEL_BLOCK_MAX_ROWS);
    // The title and four models with their effort rows stay; four are hidden.
    assert!(rows[7].contains("model-3"), "{rows:#?}");
    assert_eq!(rows[9], "  +4 more models");
}

#[test]
fn test_one_hidden_model_is_singular() {
    let rows = texts(&many(5), 132);
    assert_eq!(rows.len(), MODEL_BLOCK_MAX_ROWS);
    assert_eq!(rows[9], "  +1 more model");
}

#[test]
fn test_count_line_fits_each_width() {
    for width in [10, 50, 60, 132] {
        let rows = texts(&many(8), width);
        assert_eq!(rows.len(), MODEL_BLOCK_MAX_ROWS);
        assert!(rows[9].contains("+4 more"), "{width}: {rows:#?}");
        assert!(
            rows.iter()
                .all(|row| row.chars().count() <= usize::from(width)),
            "{width}: {rows:#?}"
        );
    }
}

#[test]
fn test_cut_effort_rows_alone_add_no_count_line() {
    let efforts: Vec<ModelUsage> = (0..12)
        .map(|n| entry("m", Some(&format!("e{n}")), [0, 0, 0, 100]))
        .collect();
    let rows = texts(&efforts, 132);
    assert_eq!(rows.len(), MODEL_BLOCK_MAX_ROWS);
    assert!(rows.iter().all(|row| !row.contains("more")), "{rows:#?}");
}

#[test]
fn test_long_name_drops_the_bar_at_sixty_columns() {
    let name = "abcdefghijklmnopqrstuvwx";
    let models = [entry(name, Some("high"), [500_000, 0, 9_000_000, 0])];
    let rows = texts(&models, 60);
    assert!(
        rows[1].contains(name) && rows[1].contains("500k"),
        "{rows:#?}"
    );
    assert!(rows.iter().all(|row| !row.contains('█')), "{rows:#?}");
    assert!(
        rows.iter().all(|row| row.chars().count() <= 60),
        "{rows:#?}"
    );
}

#[test]
fn test_long_names_are_truncated_to_the_name_column() {
    let long = "m".repeat(40);
    let rows = texts(&[entry(&long, Some("low"), [0, 0, 0, 100])], 132);
    assert!(
        rows[1].contains('…') && !rows[1].contains(&long),
        "{rows:#?}"
    );
}

/// Two entries of 1.9 weighted tokens each outrank one of 3: the fractions are
/// summed before anything is floored.
#[test]
fn test_shares_sum_exact_weights_across_efforts() {
    let rows = texts(
        &[
            entry("a", Some("high"), [0, 0, 19, 0]),
            entry("a", Some("low"), [0, 0, 19, 0]),
            entry("b", Some("high"), [3, 0, 0, 0]),
        ],
        132,
    );
    assert!(
        rows[1].contains(" a ") && rows[1].contains("56%"),
        "{rows:#?}"
    );
}

#[test]
fn test_a_model_below_one_weighted_token_is_listed() {
    let rows = texts(&[entry("m", None, [0, 0, 9, 0])], 132);
    assert!(rows.len() > 1 && rows[1].contains("100%"), "{rows:#?}");
}
