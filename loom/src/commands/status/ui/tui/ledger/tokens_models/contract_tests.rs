//! Contracts: the by-model block shares cost-weighted tokens and says how many
//! models it cut.

use super::*;
use crate::tokens::TokenUsage;

fn entry(model: &str, effort: Option<&str>, total: TokenUsage) -> ModelUsage {
    ModelUsage {
        model: model.into(),
        effort: effort.map(str::to_owned),
        total,
    }
}

fn output(tokens: u64) -> TokenUsage {
    TokenUsage {
        input: 0,
        cache_write: 0,
        cache_read: 0,
        output: tokens,
    }
}

fn text(line: &Line<'_>) -> String {
    line.spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

#[test]
fn the_block_counts_the_models_it_hides() {
    let mut models = Vec::new();
    for (index, model) in ["m1", "m2", "m3", "m4", "m5", "m6"].iter().enumerate() {
        let tokens = 6_000 - 500 * index as u64;
        models.push(entry(model, Some("high"), output(tokens)));
        models.push(entry(model, Some("low"), output(tokens / 2)));
    }

    let lines = model_lines(&models, 100);

    assert_eq!(lines.len(), MODEL_BLOCK_MAX_ROWS);
    let last = text(lines.last().unwrap());
    assert!(last.contains("+3 more models"), "last line: {last:?}");
}

#[test]
fn the_share_is_cost_weighted() {
    let cache_write = TokenUsage {
        input: 0,
        cache_write: 1000,
        cache_read: 0,
        output: 0,
    };
    let models = vec![
        entry("model-a", None, cache_write),
        entry("model-b", None, output(1000)),
    ];

    let lines = model_lines(&models, 100);

    let rows: Vec<String> = lines
        .iter()
        .map(text)
        .filter(|row| row.contains('%'))
        .collect();
    assert_eq!(rows.len(), 2, "one row per model: {rows:?}");
    assert!(
        rows[0].contains("model-b") && rows[0].contains("80%"),
        "{rows:?}"
    );
    assert!(
        rows[1].contains("model-a") && rows[1].contains("20%"),
        "{rows:?}"
    );
}
