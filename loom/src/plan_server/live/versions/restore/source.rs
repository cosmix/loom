//! The restored side of a restore and its mapping onto the current text.

use std::ops::Range;

use anyhow::Result;

use super::super::Comparison;
use super::{keep_settled, Replacement, RestoreRefusal};
use crate::plan_server::live::text::position::{map_range, MappedRange};

/// The restored side of a restore, read before the disk lock.
pub(super) enum Source {
    Whole(String),
    Block {
        compared_after: String,
        after: Range<usize>,
        text: String,
        expected: Option<String>,
    },
}

impl Source {
    pub(super) fn replacement(&self, current: &str) -> Result<Replacement> {
        let (compared_after, after, text, expected) = match self {
            Source::Whole(old) => {
                return Ok(Replacement {
                    range: 0..current.len(),
                    text: keep_settled(old, current),
                })
            }
            Source::Block {
                compared_after,
                after,
                text,
                expected,
            } => (compared_after, after, text, expected),
        };
        let range = match map_range(compared_after, current, after.clone()) {
            MappedRange::Kept(range) | MappedRange::Moved(range) => range,
            MappedRange::Removed => return Err(RestoreRefusal::PassageChanged.into()),
        };
        if expected
            .as_ref()
            .is_some_and(|s| current.get(range.clone()) != Some(s.as_str()))
        {
            return Err(RestoreRefusal::PassageChanged.into());
        }
        Ok(Replacement {
            range,
            text: text.clone(),
        })
    }
}

pub(super) fn passage_range(
    compared: &Comparison,
    before: &Range<usize>,
    after: &Range<usize>,
    expected: Option<&str>,
) -> Result<Range<usize>> {
    Ok(compared
        .passages
        .iter()
        .find(|passage| {
            passage.before == *before
                && match expected {
                    Some(text) => compared.after.get(passage.after.clone()) == Some(text),
                    None => passage.after == *after,
                }
        })
        .ok_or(if expected.is_some() {
            RestoreRefusal::PassageChanged
        } else {
            RestoreRefusal::NoBlock
        })?
        .after
        .clone())
}
