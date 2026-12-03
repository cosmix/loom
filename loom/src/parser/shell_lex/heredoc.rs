//! Heredoc bodies: the lines after the line that opened them, up to the
//! terminator line. Body text is data, never a command.

use super::scan::Scanner;

impl Scanner<'_> {
    /// Read the bodies of the heredocs opened on the line just ended, in
    /// order. A body with no terminator line runs to the end of the input.
    pub(super) fn heredoc_bodies(&mut self) {
        for index in std::mem::take(&mut self.pending) {
            if self.heredoc_body(index) {
                return;
            }
        }
    }

    /// Read one body into `out.heredocs[index]`. Returns true when, inside
    /// `$(..)`, a body line holding the marker followed by `)` ended both the
    /// body and the substitution, as bash reads it: the scan resumes at that
    /// `)`.
    fn heredoc_body(&mut self, index: usize) -> bool {
        let delimiter = self.out.heredocs[index].delimiter.clone();
        let strip_tabs = self.out.heredocs[index].strip_tabs;
        let mut lines = Vec::new();
        let mut closes_substitution = false;
        while self.pos < self.chars.len() {
            let end = self.chars[self.pos..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(self.chars.len(), |offset| self.pos + offset);
            let line = self.slice(self.pos, end);
            let text = if strip_tabs {
                line.trim_start_matches('\t')
            } else {
                line.as_str()
            };
            if text == delimiter {
                self.pos = (end + 1).min(self.chars.len());
                break;
            }
            let marker_then_paren = text
                .strip_prefix(delimiter.as_str())
                .is_some_and(|rest| rest.starts_with(')'));
            if self.subst.is_some() && marker_then_paren {
                let tabs = line.chars().count() - text.chars().count();
                self.pos += tabs + delimiter.chars().count();
                closes_substitution = true;
                break;
            }
            lines.push(text.to_string());
            self.pos = (end + 1).min(self.chars.len());
        }
        let heredoc = &mut self.out.heredocs[index];
        heredoc.body = lines.join("\n");
        if heredoc.quoted {
            self.out.literal_dollar |= heredoc.body.contains('$');
        }
        closes_substitution
    }
}
