//! Heredoc bodies: the lines after the line that opened them, up to the
//! terminator line. Body text is data, never a command.

use super::scan::Scanner;

impl Scanner<'_> {
    /// Register the heredoc `index` opened here: its body starts after the
    /// next newline.
    pub(super) fn pend_heredoc(&mut self, index: usize) {
        self.pending.push((index, self.syntax.processes()));
    }

    /// Whether a newline here starts a body bash 3.2 does not start: one
    /// of a heredoc opened outside the process substitution the scanner is
    /// in. bash reads a substitution's text whole, newlines included, and
    /// gathers the bodies at the next newline after it.
    pub(super) fn newline_splits_process(&self) -> bool {
        let depth = self.syntax.processes();
        self.pending.iter().any(|&(_, opened)| opened < depth)
    }

    /// A process substitution `depth` deep just closed: whether a heredoc
    /// opened inside it is still pending. bash 3.2 read the `<<` as text of
    /// the substitution and reads the lines this scanner takes for its body
    /// as commands.
    pub(super) fn process_holds_pending(&self, depth: usize) -> bool {
        self.pending.iter().any(|&(_, opened)| opened >= depth)
    }

    /// Read the bodies of the heredocs opened on the line just ended, in
    /// order. A body with no terminator line runs to the end of the input.
    ///
    /// bash 3.2 finds the end of a process substitution counting the
    /// parentheses and quotes of its text, bodies included: a body inside
    /// one holding such characters may end it where this scanner does not,
    /// and once bash may have ended it early, it reads no body inside it.
    pub(super) fn heredoc_bodies(&mut self) {
        let start = self.pos;
        for (index, _) in std::mem::take(&mut self.pending) {
            if self.heredoc_body(index) {
                break;
            }
        }
        let read = &self.chars[start.min(self.pos)..self.pos];
        let counted = |c: &char| "()'\"`\\$".contains(*c);
        let differs = self.syntax.process_skewed || read.iter().any(counted);
        self.syntax.ambiguous |= self.syntax.processes() > 0 && differs;
    }

    /// Read one body into `out.heredocs[index]`. Returns true when, inside
    /// `$(..)`, a body line holding the marker followed by `)` ended both the
    /// body and the substitution, as bash reads it: the scan resumes at that
    /// `)`.
    fn heredoc_body(&mut self, index: usize) -> bool {
        let heredoc = &self.out.heredocs[index];
        let (delimiter, strip_tabs, quoted) = (
            heredoc.delimiter.clone(),
            heredoc.strip_tabs,
            heredoc.quoted,
        );
        let start = self.pos;
        let mut lines = Vec::new();
        let mut closes_substitution = false;
        while self.pos < self.chars.len() {
            let (line, end, joined) = self.body_line(quoted);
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
            // The marker's place in the text is known only on one line.
            self.out.ambiguous |= self.subst.is_some() && marker_then_paren && joined;
            if self.subst.is_some() && marker_then_paren && !joined {
                let tabs = line.chars().count() - text.chars().count();
                self.pos += tabs + delimiter.chars().count();
                closes_substitution = true;
                break;
            }
            lines.push(text.to_string());
            self.pos = (end + 1).min(self.chars.len());
        }
        let read = &self.chars[start..self.pos];
        self.out.join_hazard |= join_hazard(read, &delimiter, strip_tabs);
        let heredoc = &mut self.out.heredocs[index];
        heredoc.body = lines.join("\n");
        if heredoc.quoted {
            self.out.literal_dollar |= heredoc.body.contains('$');
        }
        closes_substitution
    }

    /// The body line at the current position and the position of the
    /// newline ending it, and whether it joined lines: in an unquoted body
    /// a line ending in an odd number of backslashes, as bash reads it,
    /// continues on the next, so `E\<newline>` and an empty line make the
    /// terminator `E`.
    fn body_line(&self, quoted: bool) -> (String, usize, bool) {
        let (mut line, mut start, mut joined) = (String::new(), self.pos, false);
        loop {
            let end = self.chars[start..]
                .iter()
                .position(|&c| c == '\n')
                .map_or(self.chars.len(), |offset| start + offset);
            let part = &self.chars[start..end];
            let escapes = part.iter().rev().take_while(|&&c| c == '\\').count();
            if quoted || escapes % 2 == 0 || end == self.chars.len() {
                line.extend(part);
                return (line, end, joined);
            }
            line.extend(&part[..part.len() - 1]);
            (start, joined) = (end + 1, true);
        }
    }
}

/// Whether removing the backslash-newlines of a body this scanner keeps
/// apart, as bash 3.2 does throughout a `$(..)`, may change what runs: a
/// join swallows or makes a terminator line, or the body may hold a script
/// (a `#` on a joined line, or a `<<`) where a swallowed line matters.
/// `read` is the body with its terminator, if it has one.
fn join_hazard(read: &[char], delimiter: &str, strip_tabs: bool) -> bool {
    let delimiter: Vec<char> = delimiter.chars().collect();
    let tabs = |line: &[char]| {
        let tab = |c: &&char| strip_tabs && **c == '\t';
        line.iter().take_while(tab).count()
    };
    let ends = |line: &[char]| {
        line[tabs(line)..]
            .strip_prefix(delimiter.as_slice())
            .is_some_and(|rest| rest.first().is_none_or(|&c| c == ')'))
    };
    // The start of the line bash 3.2 joins, as far as `ends` can tell apart.
    let mut head: Option<Vec<char>> = None;
    let (mut continued, mut comment) = (false, false);
    for line in read.split(|&c| c == '\n') {
        let rest = line.strip_suffix(&['\\']);
        continued |= rest.is_some();
        comment |= rest.is_some() && line.contains(&'#');
        if (head.is_some() || rest.is_some()) && ends(line) {
            return true;
        }
        let after_join = head.is_some();
        let mut joined = head.take().unwrap_or_default();
        let part = rest.unwrap_or(line);
        let skip = if joined.is_empty() { tabs(part) } else { 0 };
        let room = (delimiter.len() + 1).saturating_sub(joined.len());
        joined.extend(part[skip..].iter().take(room));
        if after_join && ends(&joined) {
            return true;
        }
        head = rest.map(|_| joined);
    }
    comment || continued && read.windows(2).any(|pair| pair == ['<', '<'])
}
