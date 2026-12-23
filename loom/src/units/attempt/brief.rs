use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};

use crate::fs::safe_read::read_bounded;
use crate::native_worker::model::MAX_BRIEF_BYTES;
use crate::units::queue::{self, AttemptEnd, AttemptRecord, QueueEntry};

use super::{load_evidence, tail, unit_file_path, write_file, ReviewBrief, MAX_EXCERPT_BYTES};

const MAX_BYTES: usize = MAX_BRIEF_BYTES as usize;
const CUT_EXCERPT: &str = "(cut to keep the brief under 256 KiB)\n";
const CUT_BASE: &str = "\n(brief cut at 256 KiB)\n";

pub fn write_fix_brief(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
    bytes: &[u8],
) -> Result<PathBuf> {
    let path = unit_file_path(stage_id, unit_id, "attempts", "-fix.md")?;
    write_file(work_dir, &path, bytes)
}

pub fn write_review_brief(work_dir: &Path, stage_id: &str, brief: &ReviewBrief) -> Result<PathBuf> {
    let path = unit_file_path(stage_id, &brief.review_id, "attempts", "-review.md")?;
    let mut text = format!("# Review {} of stage {stage_id}\n", brief.review_id);
    if let Some(unit) = &brief.unit_id {
        ensure!(queue::is_unit_id(unit), "invalid unit id {unit:?}");
        list(
            &mut text,
            &format!("Review the files of unit {unit}:"),
            brief.scope.as_deref().unwrap_or_default(),
        );
    } else {
        text.push_str("\nReview the stage's whole change.\n");
    }
    if let Some(description) = &brief.description {
        let _ = write!(text, "\nThe stage's purpose:\n{description}\n");
    }
    if !brief.acceptance.is_empty() {
        list(&mut text, "Acceptance:", &brief.acceptance);
    }
    if !brief.open_findings.is_empty() {
        list(
            &mut text,
            "Open findings (list each id under resolved or unresolved in your loom-review block):",
            &brief.open_findings,
        );
    }
    if let Some(family) = &brief.family {
        let _ = write!(text, "\n{family}\n");
    }
    if !brief.stray.is_empty() {
        list(
            &mut text,
            "Changed paths no unit of the stage owns (review and report each):",
            &brief.stray,
        );
    }
    write_file(work_dir, &path, text.as_bytes())
}

fn list(text: &mut String, heading: &str, items: &[String]) {
    let _ = write!(text, "\n{heading}\n");
    for item in items {
        let _ = writeln!(text, "- {item}");
    }
}

pub fn write_attempt_brief(
    work_dir: &Path,
    worktree: &Path,
    stage_id: &str,
    entry: &QueueEntry,
) -> Result<PathBuf> {
    let path = unit_file_path(
        stage_id,
        &entry.id,
        "attempts",
        &format!("-{}.md", entry.attempt),
    )?;
    let (bytes, source) = read_brief(work_dir, worktree, &entry.plan_brief)?;
    let mut base = String::from_utf8(bytes)
        .with_context(|| format!("brief {} is not valid UTF-8", source.display()))?;
    let preface = format!(
        "\n\n# Earlier attempts of unit {}\n\nThe tree holds what these attempts wrote. Continue from it: nothing was reset.\n",
        entry.id
    );
    let mut sections = entry
        .attempts
        .iter()
        .map(|record| attempt_section(work_dir, record))
        .collect::<Result<Vec<_>>>()?;
    let history_bytes = trim_excerpts(base.len(), preface.len(), &mut sections);
    if base.len() + history_bytes > MAX_BYTES {
        ensure!(
            history_bytes + CUT_BASE.len() <= MAX_BYTES,
            "attempt history of unit {} exceeds the brief limit",
            entry.id
        );
        base.truncate(base.floor_char_boundary(MAX_BYTES - history_bytes - CUT_BASE.len()));
        base.push_str(CUT_BASE);
    }
    base.push_str(&preface);
    for section in sections {
        base.push_str(&section.heading);
        base.push_str("Report:\n");
        base.push_str(section.report.as_deref().unwrap_or("none\n"));
        base.push_str("Failing output:\n");
        base.push_str(section.output.as_deref().unwrap_or("none\n"));
    }
    write_file(work_dir, &path, base.as_bytes())
}

fn trim_excerpts(base_len: usize, preface_len: usize, sections: &mut [Section]) -> usize {
    let mut history_bytes = preface_len + sections.iter().map(Section::len).sum::<usize>();
    for excerpt in sections
        .iter_mut()
        .flat_map(|section| [&mut section.report, &mut section.output])
    {
        if base_len + history_bytes <= MAX_BYTES {
            break;
        }
        if let Some(text) = excerpt {
            history_bytes = history_bytes - text.len() + CUT_EXCERPT.len();
            *text = CUT_EXCERPT.to_owned();
        }
    }
    history_bytes
}

/// The bytes a native start reads and the absolute path it is shown under.
pub fn start_brief(
    work_dir: &Path,
    worktree: &Path,
    entry: &QueueEntry,
) -> Result<(Vec<u8>, PathBuf)> {
    read_brief(work_dir, worktree, &entry.brief)
}

fn read_brief(work_dir: &Path, worktree: &Path, path: &str) -> Result<(Vec<u8>, PathBuf)> {
    let path = Path::new(path);
    if !path.is_absolute() {
        let bytes = read_bounded(worktree, path, MAX_BYTES)?;
        return Ok((bytes, worktree.canonicalize()?.join(path)));
    }

    let root = work_dir.canonicalize()?;
    let relative = path
        .strip_prefix(&root)
        .with_context(|| format!("brief {} is outside the work directory", path.display()))?;
    let bytes = read_bounded(&root, relative, MAX_BYTES)
        .with_context(|| format!("cannot read brief {}", path.display()))?;
    Ok((bytes, path.to_path_buf()))
}

struct Section {
    heading: String,
    report: Option<String>,
    output: Option<String>,
}

impl Section {
    fn len(&self) -> usize {
        self.heading.len()
            + "Report:\n".len()
            + self.report.as_deref().unwrap_or("none\n").len()
            + "Failing output:\n".len()
            + self.output.as_deref().unwrap_or("none\n").len()
    }
}

fn attempt_section(work_dir: &Path, record: &AttemptRecord) -> Result<Section> {
    let how = match record.end {
        AttemptEnd::Passed => "passed",
        AttemptEnd::OwnFailure => "own failure",
        AttemptEnd::Throttled => "ended by a throttle",
        AttemptEnd::Lost => "lost",
    };
    let mut heading = format!("\n## Attempt {} on {}: {how}", record.attempt, record.lane);
    let evidence = match &record.evidence {
        Some(relative) => load_evidence(work_dir, relative)?,
        None => None,
    };
    let (mut report, mut output) = (None, None);
    if let Some(evidence) = evidence {
        let _ = write!(heading, ": {}", evidence.summary);
        report = evidence.report_tail.as_deref().map(fenced_excerpt);
        output = evidence.output_tail.as_deref().map(fenced_excerpt);
    }
    heading.push_str("\n\n");
    Ok(Section {
        heading,
        report,
        output,
    })
}

fn fenced_excerpt(text: &str) -> String {
    let text = tail(text, MAX_EXCERPT_BYTES);
    let mut run = 0;
    let mut longest = 2;
    for byte in text.bytes() {
        if byte == b'`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat(longest + 1);
    format!("{fence}text\n{text}\n{fence}\n")
}
