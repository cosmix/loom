//! Finding ids declared by plans and metaplan entries.

use std::collections::HashSet;

use crate::fs::knowledge::splice::fence_mask;

/// Parse the first unfenced declaration before the plan metadata.
pub fn parse(text: &str) -> Vec<String> {
    declaration(text).map_or_else(Vec::new, |(_, value)| ids(value))
}

/// The declaration's zero-based line and value.
pub(super) fn declaration(text: &str) -> Option<(usize, &str)> {
    let lines: Vec<&str> = text.lines().collect();
    let mask = fence_mask(&lines);
    lines
        .into_iter()
        .zip(mask)
        .enumerate()
        .filter(|(_, (_, fenced))| !fenced)
        .take_while(|(_, (line, _))| !line.contains("<!-- loom METADATA"))
        .find_map(|(index, (line, _))| Some((index, line.strip_prefix("Resolves:")?)))
}

/// Collect the canonical finding ids in a declaration, in first occurrence order.
pub(super) fn ids(value: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    value
        .split(',')
        .map(str::trim)
        .filter(|id| valid_id(id) && seen.insert(*id))
        .map(str::to_owned)
        .collect()
}

fn valid_id(id: &str) -> bool {
    let Some(digits) = id.strip_prefix("F-") else {
        return false;
    };
    matches!(digits.as_bytes().first(), Some(b'1'..=b'9')) && digits.parse::<u64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn reads_only_the_first_unfenced_declaration_and_keeps_distinct_ids_in_order() {
        let text = "# Plan\n\n```md\n<!-- loom METADATA\nResolves: F-1\n```\n\n\
                    Resolves: F-12, F-40, F-12, G-2, F-02, F-0, F-+5, F-9 F-10\n\
                    Resolves: F-11\n";
        assert_eq!(parse(text), ["F-12", "F-40"]);
    }

    #[test]
    fn ignores_declarations_after_metadata() {
        assert!(parse("# Plan\n<!-- loom METADATA\nResolves: F-12\n").is_empty());
    }
}
