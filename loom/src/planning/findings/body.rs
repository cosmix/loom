//! The metadata run and text under a ledger heading.

pub(super) const META_KEYS: [&str; 9] = [
    "Where:",
    "Source:",
    "Group:",
    "Importance:",
    "Status:",
    "Decided-by:",
    "Note:",
    "Sorted:",
    "Pinned:",
];
pub(super) const LEGACY_KEYS: [&str; 3] = ["About:", "Evidence:", "Severity:"];

/// The index and value of the first occurrence of each metadata key.
pub(super) struct Body<'a> {
    pub meta: [Option<(usize, &'a str)>; META_KEYS.len()],
    pub first_legacy: Option<usize>,
    pub last_meta: Option<usize>,
    pub text_start: usize,
}

impl<'a> Body<'a> {
    pub fn get(&self, key: &str) -> Option<(usize, &'a str)> {
        self.meta[META_KEYS.iter().position(|&name| name == key)?]
    }

    pub fn value(&self, key: &str) -> Option<&'a str> {
        self.get(key).map(|(_, value)| value)
    }
}

/// Blank lines may separate metadata. After the first text line, every line is body text.
pub(super) fn scan<'a>(lines: &[&'a str]) -> Body<'a> {
    let mut body = Body {
        meta: [None; META_KEYS.len()],
        first_legacy: None,
        last_meta: None,
        text_start: lines.len(),
    };
    for (index, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(slot) = META_KEYS.iter().position(|key| line.starts_with(key)) {
            let value = line[META_KEYS[slot].len()..].trim();
            body.meta[slot].get_or_insert((index, value));
        } else if LEGACY_KEYS.iter().any(|key| line.starts_with(key)) {
            body.first_legacy.get_or_insert(index);
        } else {
            body.text_start = index;
            break;
        }
        body.last_meta = Some(index);
    }
    body
}
