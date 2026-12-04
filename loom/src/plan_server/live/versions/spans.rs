use anyhow::{bail, ensure, Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::{Author, PersonId};
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::live::{docs::AuthorSpan, text::diff::Hunk};

fn put(mut n: usize, out: &mut Vec<u8>) {
    while n >= 128 {
        out.push((n as u8 & 127) | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn take(input: &mut &[u8]) -> Result<usize> {
    let mut value = 0usize;
    for shift in (0..usize::BITS).step_by(7) {
        let (&byte, rest) = input.split_first().context("truncated span integer")?;
        *input = rest;
        let part = usize::from(byte & 127);
        ensure!(part <= usize::MAX >> shift, "span integer overflow");
        value |= part << shift;
        if byte < 128 {
            ensure!(shift == 0 || part != 0, "overlong span integer");
            return Ok(value);
        }
    }
    bail!("span integer overflow")
}

fn string(input: &mut &[u8]) -> Result<String> {
    let len = take(input)?;
    let (value, rest) = input
        .split_at_checked(len)
        .context("truncated author name")?;
    *input = rest;
    Ok(std::str::from_utf8(value)?.to_owned())
}

pub(super) fn author_bytes(author: &Author) -> Vec<u8> {
    let (tag, fields): (u8, Vec<&str>) = match author {
        Author::Repository => (0, vec![]),
        Author::Person(id) => (1, vec![&id.0]),
        Author::Claude {
            chat,
            turn,
            asker: None,
        } => (2, vec![chat, turn]),
        Author::Claude {
            chat,
            turn,
            asker: Some(id),
        } => (3, vec![chat, turn, &id.0]),
        Author::Suggestion {
            suggester,
            accepted_by,
            thread,
        } => (4, vec![&suggester.0, &accepted_by.0, thread]),
    };
    let mut bytes = vec![tag];
    for field in fields {
        put(field.len(), &mut bytes);
        bytes.extend(field.as_bytes());
    }
    bytes
}

fn read_author(input: &mut &[u8]) -> Result<Author> {
    let (&tag, rest) = input.split_first().context("missing author tag")?;
    *input = rest;
    Ok(match tag {
        0 => Author::Repository,
        1 => Author::Person(PersonId(string(input)?)),
        2 | 3 => Author::Claude {
            chat: string(input)?,
            turn: string(input)?,
            asker: (tag == 3)
                .then(|| string(input).map(PersonId))
                .transpose()?,
        },
        4 => Author::Suggestion {
            suggester: PersonId(string(input)?),
            accepted_by: PersonId(string(input)?),
            thread: string(input)?,
        },
        _ => bail!("unknown author tag {tag}"),
    })
}

pub(super) fn decode_author(mut bytes: &[u8]) -> Result<Author> {
    let author = read_author(&mut bytes)?;
    ensure!(bytes.is_empty(), "trailing author bytes");
    Ok(author)
}

// Dictionary entries appear in first-use order, followed by (byte length, dictionary index) runs.
pub(super) fn encode(spans: &[AuthorSpan]) -> Result<Vec<u8>> {
    let mut indices = BTreeMap::new();
    let mut authors = Vec::new();
    let mut runs = Vec::new();
    let mut total = 0usize;
    for span in spans {
        ensure!(span.len <= MAX_EDIT_BYTES - total, "invalid span length");
        total += span.len;
        let bytes = author_bytes(&span.author);
        let next = indices.len();
        let index = *indices.entry(bytes.clone()).or_insert_with(|| {
            authors.extend(bytes);
            next
        });
        put(span.len, &mut runs);
        put(index, &mut runs);
    }
    let mut out = Vec::new();
    put(total, &mut out);
    put(indices.len(), &mut out);
    out.extend(authors);
    put(spans.len(), &mut out);
    out.extend(runs);
    Ok(out)
}

pub(super) fn decode(mut bytes: &[u8]) -> Result<Vec<AuthorSpan>> {
    let expected_len = take(&mut bytes)?;
    ensure!(
        expected_len <= MAX_EDIT_BYTES,
        "document exceeds edit limit"
    );
    let count = take(&mut bytes)?;
    ensure!(count <= bytes.len(), "invalid author count");
    let mut authors = Vec::new();
    let mut entries = BTreeSet::new();
    for _ in 0..count {
        let start = bytes;
        authors.push(read_author(&mut bytes)?);
        ensure!(
            entries.insert(&start[..start.len() - bytes.len()]),
            "duplicate span author"
        );
    }
    let runs = take(&mut bytes)?;
    ensure!(
        runs >= count && runs <= bytes.len() / 2,
        "invalid span count"
    );
    let mut total = 0usize;
    let mut next = 0;
    let mut spans = Vec::new();
    for _ in 0..runs {
        let len = take(&mut bytes)?;
        ensure!(len <= expected_len - total, "invalid span length");
        total += len;
        let index = take(&mut bytes)?;
        ensure!(index <= next, "out-of-order author index");
        let author = authors.get(index).context("unknown span author")?.clone();
        next += usize::from(index == next);
        spans.push(AuthorSpan { len, author });
    }
    ensure!(
        bytes.is_empty() && next == count && total == expected_len,
        "inconsistent span table"
    );
    Ok(spans)
}

pub(super) fn validate(text: &str, spans: &[AuthorSpan]) -> Result<()> {
    let mut end = 0usize;
    for span in spans {
        end = end.checked_add(span.len).context("span length overflow")?;
        ensure!(text.is_char_boundary(end), "invalid span boundary");
    }
    ensure!(end == text.len(), "spans do not cover the document");
    Ok(())
}

pub(super) fn last_writer(spans: &[AuthorSpan], range: Range<usize>) -> Author {
    let mut end = 0usize;
    let mut writer = &Author::Repository;
    for span in spans {
        if end >= range.end {
            break;
        }
        end = end.saturating_add(span.len);
        if span.len > 0 && !range.is_empty() && end > range.start {
            writer = &span.author;
        }
    }
    writer.clone()
}

fn append(out: &mut Vec<AuthorSpan>, len: usize, author: &Author) {
    if let Some(last) = out
        .last_mut()
        .filter(|last| len != 0 && last.len != 0 && &last.author == author)
    {
        last.len += len;
    } else {
        out.push(AuthorSpan {
            len,
            author: author.clone(),
        });
    }
}

// Walk both run lists once. Zero-length runs are LiveDocs deletion credits.
struct Cursor<'a> {
    rest: &'a [AuthorSpan],
    offset: usize,
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(rest: &'a [AuthorSpan]) -> Self {
        Self {
            rest,
            offset: 0,
            pos: 0,
        }
    }

    fn advance(&mut self, end: usize, mut out: Option<&mut Vec<AuthorSpan>>) {
        while self.pos < end {
            let span = &self.rest[0];
            let n = (end - self.pos).min(span.len - self.offset);
            if let Some(output) = out.as_deref_mut() {
                append(output, n, &span.author);
            }
            self.pos += n;
            self.offset += n;
            if self.offset == span.len {
                self.rest = &self.rest[1..];
                self.offset = 0;
            }
        }
    }
}

pub(super) fn carry(
    old: &str,
    previous: &[AuthorSpan],
    new: &str,
    captured: &[AuthorSpan],
    hunks: &[Hunk],
    author: &Author,
) -> Result<Vec<AuthorSpan>> {
    validate(old, previous)?;
    validate(new, captured)?;
    let mut before = Cursor::new(previous);
    let mut after = Cursor::new(captured);
    let mut out = Vec::new();
    for hunk in hunks {
        before.advance(hunk.old.start, Some(&mut out));
        before.advance(hunk.old.end, None);
        after.advance(hunk.new.start, None);
        if !hunk.old.is_empty() {
            // A closed disk change may carry one synthetic run without a deletion marker.
            let marker = after.rest.first().filter(|s| s.len == 0);
            if marker.is_none() || hunk.new.is_empty() {
                append(&mut out, 0, marker.map_or(author, |s| &s.author));
            }
        }
        after.advance(hunk.new.end, Some(&mut out));
    }
    before.advance(old.len(), Some(&mut out));
    out.extend_from_slice(before.rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::live::text::diff;

    #[test]
    fn dictionary_round_trip_rejects_truncation_and_invalid_indices() {
        let writer = Author::Person(PersonId("Renée".into()));
        let runs = vec![
            AuthorSpan {
                len: 4096,
                author: writer.clone(),
            },
            AuthorSpan {
                len: 0,
                author: Author::Repository,
            },
            AuthorSpan {
                len: 3,
                author: writer,
            },
        ];
        let encoded = encode(&runs).unwrap();
        assert_eq!(decode(&encoded).unwrap(), runs);
        for end in 0..encoded.len() {
            assert!(decode(&encoded[..end]).is_err());
        }
        let mut bad = encoded.clone();
        *bad.last_mut().unwrap() = 2;
        assert!(decode(&bad).is_err());
        assert!(decode(&[0xff; 20]).is_err());
        assert!(decode(&[1, 0, 1, 0, 0]).is_err());
        assert!(decode(&[0, 0, 0]).unwrap().is_empty());
    }

    #[test]
    fn closed_edit_preserves_both_unchanged_runs() {
        let old = "α one β\n";
        let new = "α two β\n";
        let writer = Author::Person(PersonId("reader".into()));
        let previous = vec![AuthorSpan {
            len: old.len(),
            author: writer.clone(),
        }];
        let captured = vec![AuthorSpan {
            len: new.len(),
            author: Author::Repository,
        }];
        let runs = carry(
            old,
            &previous,
            new,
            &captured,
            &diff::hunks(old, new),
            &Author::Repository,
        )
        .unwrap();
        validate(new, &runs).unwrap();
        assert_eq!(last_writer(&runs, 0..2), writer);
        assert_eq!(last_writer(&runs, 3..6), Author::Repository);
        assert_eq!(last_writer(&runs, 7..9), writer);
    }
}
