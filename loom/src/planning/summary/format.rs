//! Summary file format: front matter and body parse and render.

mod body;
mod front;
#[cfg(test)]
mod front_tests;
#[cfg(test)]
mod id_tests;
mod levels;
#[cfg(test)]
mod levels_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_plan;

use std::fmt;
use std::path::{Path, PathBuf};

use super::store;
use crate::fs::docs_root::DocsRoot;
use crate::parser::frontmatter::{split_frontmatter_raw, FrontmatterError};
pub use body::{render_body, sentence_id};
pub use front::{FrontMatter, SummaryKind};
pub use levels::{cites_own, split_levels, Levels, MAX_OPENING_PARAGRAPH};

/// Most sentences a document summary may hold, and fewest the detail level of a plan summary
/// is capped at.
pub const MAX_DOCUMENT_SENTENCES: usize = 15;
/// Fewest opening sentences a plan summary may be capped at; a small plan gets this many.
const MIN_OPENING_SENTENCES: usize = 8;
/// Most opening sentences any plan summary may hold.
const MAX_OPENING_SENTENCES: usize = 12;
/// Most detail sentences any plan summary may hold.
const MAX_DETAIL_SENTENCES: usize = 60;
/// Source lines one detail sentence stands for: a sentence of about 150 characters over lines
/// of about 50 characters, compressed roughly eightfold.
const SOURCE_LINES_PER_DETAIL: usize = 24;
/// Most sentences a plan summary may hold: the ceiling the parser applies; the seal checks each
/// level against the caps its source's size gives (`PlanCaps`).
pub const MAX_PLAN_SENTENCES: usize = MAX_OPENING_SENTENCES + MAX_DETAIL_SENTENCES;

/// The sentence caps of a plan summary's two levels, scaled to the size of what it summarizes
/// so the detail level stays a short step above the opening level and far below the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanCaps {
    /// Most opening sentences.
    pub opening: usize,
    /// Most detail sentences.
    pub detail: usize,
}

impl PlanCaps {
    /// The caps for a plan and its briefs totalling `source_lines` lines: detail from
    /// `MAX_DOCUMENT_SENTENCES` to `MAX_DETAIL_SENTENCES`, opening a fifth of it from
    /// `MIN_OPENING_SENTENCES` to `MAX_OPENING_SENTENCES`.
    pub fn for_source_lines(source_lines: usize) -> Self {
        let detail = (source_lines / SOURCE_LINES_PER_DETAIL)
            .clamp(MAX_DOCUMENT_SENTENCES, MAX_DETAIL_SENTENCES);
        let opening = (detail / 5).clamp(MIN_OPENING_SENTENCES, MAX_OPENING_SENTENCES);
        Self { opening, detail }
    }
}
/// Most sentences an overview may hold.
pub const MAX_OVERVIEW_SENTENCES: usize = 30;
/// Most sentences a vision summary may hold.
pub const MAX_VISION_SENTENCES: usize = 8;

/// Most sentences the summary `id` may hold. A plan summary's cap covers both of its levels;
/// the seal checks each level against its own cap.
pub fn sentence_limit(id: &str) -> usize {
    if store::is_overview(id) {
        MAX_OVERVIEW_SENTENCES
    } else if store::is_vision(id) {
        MAX_VISION_SENTENCES
    } else if store::is_plan(id) {
        MAX_PLAN_SENTENCES
    } else {
        MAX_DOCUMENT_SENTENCES
    }
}

/// One problem in a summary or draft; `line` is 1-based.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError {
    /// 1-based line number in the text that was parsed.
    pub line: usize,
    /// What is wrong with that line.
    pub message: String,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.line, self.message)
    }
}

impl std::error::Error for FormatError {}

/// What a link points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// A passage of a source document; `anchor` is empty for the preamble.
    Source {
        /// Repository-relative path of the source document.
        path: PathBuf,
        /// Anchor within it, empty for the preamble.
        anchor: String,
    },
    /// A sentence of another summary in the store.
    Sentence {
        /// Id of that summary, for example `feature/product/section_01`.
        summary: String,
        /// Sentence id, `s-` and 8 hex digits.
        id: String,
    },
    /// A target that resolves to neither; carries the href as written.
    Unresolved(String),
}

/// A citation link at the end of a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// Text between the brackets.
    pub label: String,
    /// The target exactly as written.
    pub target: String,
    /// The target classified relative to the summary's own location.
    pub resolved: LinkTarget,
}

/// One sentence line of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    /// `s-` plus 8 hex digits of the text hash.
    pub id: String,
    /// Text with links removed and whitespace collapsed.
    pub text: String,
    /// The citation links, in order.
    pub links: Vec<Link>,
    /// 0-based line number in the parsed text.
    pub line: usize,
}

/// A body block after the title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A `# ` or `## ` heading; `line` is 0-based.
    Heading {
        /// 1 or 2.
        level: u8,
        /// Heading text.
        text: String,
        /// 0-based line number in the parsed text.
        line: usize,
    },
    /// Consecutive sentence lines.
    Paragraph(Vec<Sentence>),
}

/// A body without front matter, as a draft holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryBody {
    /// Text of the `# ` title line.
    pub title: String,
    /// Headings and paragraphs after the title.
    pub blocks: Vec<Block>,
}

/// A sealed summary: front matter plus body.
#[derive(Debug, Clone, PartialEq)]
pub struct SummaryFile {
    /// The front matter.
    pub front: FrontMatter,
    /// Text of the `# ` title line.
    pub title: String,
    /// Headings and paragraphs after the title.
    pub blocks: Vec<Block>,
}

fn classify_href(summary_id: &str, href: &str, root: &DocsRoot) -> LinkTarget {
    let scheme = href
        .split('/')
        .next()
        .is_some_and(|first| first.contains(':'));
    let unresolved = || LinkTarget::Unresolved(href.to_string());
    if scheme {
        return unresolved();
    }
    let Some((path, fragment)) = store::resolve_link(summary_id, href, root) else {
        return unresolved();
    };
    let Ok(inside) = path.strip_prefix(root.summaries()) else {
        return LinkTarget::Source {
            path,
            anchor: fragment.unwrap_or_default(),
        };
    };
    let summary = inside.to_str().and_then(|s| s.strip_suffix(".md"));
    match (summary, fragment) {
        (Some(summary), Some(id))
            if store::validate_id(summary).is_ok() && id.starts_with("s-") =>
        {
            LinkTarget::Sentence {
                summary: summary.to_string(),
                id,
            }
        }
        _ => unresolved(),
    }
}

fn conflict_errors(text: &str) -> Vec<FormatError> {
    let marks = ["<<<<<<< ", "=======", ">>>>>>> "];
    let hits = text.lines().enumerate();
    let hits = hits.filter(|(_, l)| marks.iter().any(|m| l.starts_with(m)));
    hits.map(|(i, _)| FormatError {
        line: i + 1,
        message: "merge conflict marker".into(),
    })
    .collect()
}

fn one_error(line: usize, message: &str) -> Vec<FormatError> {
    vec![FormatError {
        line,
        message: message.to_string(),
    }]
}

/// The docs root and valid summary id of a path such as
/// `<root>/loom/summaries/overview/feature/product.md`.
fn id_of(summary_rel: &Path) -> Option<(DocsRoot, String)> {
    let (root, inside) = store::below_store(summary_rel)?;
    let id = inside.to_str()?.strip_suffix(".md")?;
    store::validate_id(id).ok()?;
    Some((root, id.to_string()))
}

/// Splits `text` into the front matter lines and the number of lines before the body.
fn front_matter_and_offset(text: &str) -> Result<(String, usize), Vec<FormatError>> {
    let (yaml, body) = split_frontmatter_raw(text).map_err(|error| {
        let message = if matches!(
            error.downcast_ref::<FrontmatterError>(),
            Some(FrontmatterError::NoOpening)
        ) {
            "missing front matter"
        } else {
            "front matter is not closed by `---`"
        };
        one_error(1, message)
    })?;
    let body_offset = text[..text.len() - body.len()].matches('\n').count();
    Ok((yaml.to_string(), body_offset))
}

/// Parses a sealed summary at repository-relative `summary_rel` (under the
/// store). Links are classified, not validated against their sources.
pub fn parse(summary_rel: &Path, text: &str) -> Result<SummaryFile, Vec<FormatError>> {
    let conflicts = conflict_errors(text);
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    let Some((root, id)) = id_of(summary_rel) else {
        return Err(one_error(1, "path is not a file of the summary store"));
    };
    let (yaml, body_offset) = front_matter_and_offset(text)?;
    let front = front::parse_front(&yaml, 2, &id)?;
    let limit = sentence_limit(&id);
    let body_text = text
        .lines()
        .skip(body_offset)
        .collect::<Vec<_>>()
        .join("\n");
    let resolve = |href: &str| classify_href(&id, href, &root);
    let body = body::parse_body(&body_text, body_offset, limit, &resolve)?;
    Ok(SummaryFile {
        front,
        title: body.title,
        blocks: body.blocks,
    })
}

/// Parses the draft of summary `id`: a body with no front matter.
pub fn parse_draft(id: &str, text: &str, root: &DocsRoot) -> Result<SummaryBody, Vec<FormatError>> {
    store::validate_id(id).map_err(|error| one_error(1, &error.to_string()))?;
    let conflicts = conflict_errors(text);
    if !conflicts.is_empty() {
        return Err(conflicts);
    }
    if text.lines().next().map(str::trim_end) == Some("---") {
        return Err(one_error(
            1,
            "a draft is the body only, without front matter",
        ));
    }
    let resolve = |href: &str| classify_href(id, href, root);
    body::parse_body(text, 0, sentence_limit(id), &resolve)
}

/// Renders a summary file deterministically: front matter, one blank line,
/// canonical body (see [`render_body`]).
pub fn render(file: &SummaryFile, root: &DocsRoot) -> String {
    let front = front::render_front(&file.front, root);
    format!(
        "{}\n\n{}",
        front.trim_end(),
        render_body(&file.title, &file.blocks)
    )
}
