use crate::context::format_chars::is_format;

/// `text` on one line: control characters and whitespace runs become single
/// spaces, and Unicode format (Cf) characters are dropped, so agent-authored
/// text can neither span journal lines, steer a terminal, nor read reordered
/// (a U+202E bidi override) or hide a zero-width character. Every renderer of
/// a review value goes through this.
pub fn single_line(text: &str) -> String {
    let visible: String = text.chars().filter(|&c| !is_format(c)).collect();
    visible
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Return the longest suffix that fits within `max_bytes` on a UTF-8 character boundary.
pub fn clamp_from_front(text: &str, max_bytes: usize) -> &str {
    if text.len() <= max_bytes {
        return text;
    }
    let mut cut = text.len() - max_bytes;
    while !text.is_char_boundary(cut) {
        cut += 1;
    }
    &text[cut..]
}

#[cfg(test)]
mod tests {
    use super::{clamp_from_front, single_line};

    #[test]
    fn clamp_from_front_keeps_text_that_fits() {
        assert_eq!(clamp_from_front("a\u{e9}b", 4), "a\u{e9}b");
    }

    #[test]
    fn clamp_from_front_advances_to_a_character_boundary() {
        assert_eq!(clamp_from_front("a\u{e9}b", 2), "b");
    }

    #[test]
    fn clamp_from_front_returns_empty_text_for_a_zero_budget() {
        assert_eq!(clamp_from_front("a\u{e9}b", 0), "");
    }

    #[test]
    fn single_line_flattens_control_characters_and_whitespace() {
        assert_eq!(single_line(" a\n\tb\u{1b}[31m  c \r\n"), "a b [31m c");
    }

    #[test]
    fn single_line_drops_bidi_overrides_and_zero_width_characters() {
        assert_eq!(
            single_line("ok\u{202E}gnp.exe \u{200B}\u{FEFF} a\u{2066}b\u{E0041}"),
            "okgnp.exe ab"
        );
    }
}
