//! Bounded excerpts for verification reports.

use std::borrow::Cow;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

// Claude Code's Bash output default is 30,000 characters, so 24 KiB of excerpts
// plus headings stays under it. 8 KiB per criterion holds a libtest failures section.
pub const EXCERPT_HEAD_BYTES: usize = 1024;
pub const EXCERPT_TAIL_BYTES: usize = 7168;
pub const REPORT_EXCERPT_BUDGET_BYTES: usize = 24576;
pub const REJECTION_FILE: &str = "rejection.txt";

/// Keeps the beginning and end of a log, preferring to cut at line breaks.
pub fn head_and_tail(text: &str, head: usize, tail: usize) -> Cow<'_, str> {
    if text.len() <= head.saturating_add(tail) {
        return Cow::Borrowed(text);
    }

    let bytes = text.as_bytes();
    // Include the limit byte when it is a newline, since the marker replaces it.
    let mut head_end = head_cut(&bytes[..=head]).min(head);
    while !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    let mut tail_start = text.len() - tail;
    tail_start += tail_cut(&bytes[tail_start..]);
    while !text.is_char_boundary(tail_start) {
        tail_start += 1;
    }

    Cow::Owned(join_excerpt(
        &text[..head_end],
        &text[tail_start..],
        (tail_start - head_end) as u64,
    ))
}

/// Reads the bounded ends of a log and returns its excerpt and original byte length.
pub fn read_head_and_tail(path: &Path, head: usize, tail: usize) -> io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let len = file.metadata()?.len();
    let budget = head.saturating_add(tail);
    if len <= budget as u64 {
        let mut bytes = vec![0; len as usize];
        file.read_exact(&mut bytes)?;
        return Ok((String::from_utf8_lossy(&bytes).into_owned(), len));
    }

    let mut bytes = vec![0; budget];
    let (head_bytes, tail_bytes) = bytes.split_at_mut(head);
    file.read_exact(head_bytes)?;
    file.seek(SeekFrom::Start(len - tail as u64))?;
    file.read_exact(tail_bytes)?;

    let head_bytes = whole_head(head_bytes);
    let tail_bytes = whole_tail(tail_bytes);
    let dropped = len - head_bytes.len() as u64 - tail_bytes.len() as u64;
    let excerpt = join_excerpt(
        &String::from_utf8_lossy(head_bytes),
        &String::from_utf8_lossy(tail_bytes),
        dropped,
    );
    Ok((excerpt, len))
}

/// The head window cut at [`head_cut`]; without a line break there, a
/// character the window cut short is dropped.
fn whole_head(window: &[u8]) -> &[u8] {
    let end = head_cut(window);
    let head = &window[..end];
    if end < window.len() {
        return head;
    }
    let Some(lead) = head.iter().rposition(|&byte| !is_continuation(byte)) else {
        return head;
    };
    match std::str::from_utf8(&head[lead..]) {
        Err(error) if error.error_len().is_none() => &head[..lead],
        _ => head,
    }
}

/// The tail window from [`tail_cut`]; without a line break there, the rest of
/// a character that started before the window (at most 3 bytes) is dropped.
fn whole_tail(window: &[u8]) -> &[u8] {
    let start = tail_cut(window);
    let tail = &window[start..];
    if start > 0 {
        return tail;
    }
    let cut = tail
        .iter()
        .take(3)
        .take_while(|&&byte| is_continuation(byte))
        .count();
    &tail[cut..]
}

fn is_continuation(byte: u8) -> bool {
    byte & 0xC0 == 0x80
}

/// The end of the head window: its last line break after any leading blank
/// lines, so a long line is cut inside rather than leaving only those blanks.
fn head_cut(bytes: &[u8]) -> usize {
    let text_start = bytes.iter().position(|&byte| byte != b'\n').unwrap_or(0);
    bytes[text_start..]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(bytes.len(), |index| text_start + index)
}

/// The start of the tail window: past its first line break before any trailing
/// ones, so a last line longer than the window is kept from where it was cut.
fn tail_cut(bytes: &[u8]) -> usize {
    let text_end = bytes
        .iter()
        .rposition(|&byte| byte != b'\n')
        .map_or(0, |index| index + 1);
    bytes[..text_end]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(0, |index| index + 1)
}

fn join_excerpt(head: &str, tail: &str, dropped: u64) -> String {
    format!("{head}\n[... {dropped} bytes omitted ...]\n{tail}")
}

#[cfg(test)]
#[path = "excerpt_tests.rs"]
mod tests;
