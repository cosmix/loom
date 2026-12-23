//! Path claims (P1) and path and brief resolution (P2).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

use crate::verify::contracts::harness_matches;

use super::symbol_refs::{cut_symbol, extensions};
use super::{ClaimFailure, ClaimKind, ClaimText, StageUnits, TreeView};

pub(super) fn path_claims(text: &str, top_level: &BTreeSet<String>) -> Vec<String> {
    let mut claims = BTreeSet::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            line_claims(line, top_level, &mut claims);
        }
    }
    claims.into_iter().map(str::to_owned).collect()
}

fn line_claims<'a>(line: &'a str, top_level: &BTreeSet<String>, claims: &mut BTreeSet<&'a str>) {
    let mut ticks = line.match_indices('`').map(|(index, _)| index).peekable();
    let mut span_start = None;
    while let Some(index) = ticks.next() {
        let mut end = index + 1;
        while ticks.next_if_eq(&end).is_some() {
            end += 1;
        }
        if end != index + 1 {
            continue;
        }
        if let Some(start) = span_start.take() {
            let token = cut(&line[start..index]);
            if keep(token, top_level) {
                claims.insert(token);
            }
        } else {
            span_start = Some(end);
        }
    }
}

/// The path inside a span: a `::name` and an `#anchor` are cut, then trailing punctuation,
/// `()` and `:line` suffixes until none is left, then a `:name` or `@name` after a file name.
fn cut(span: &str) -> &str {
    let span = span.split_once("::").map_or(span, |(path, _)| path);
    let mut span = span.split_once('#').map_or(span, |(path, _)| path);
    loop {
        let next = cut_tail(span);
        if next == span {
            break;
        }
        span = next;
    }
    let span = cut_symbol(span);
    span.strip_suffix('/').unwrap_or(span)
}

/// One trailing piece less: punctuation, a `()`, a `)` that closes nothing, or a line suffix.
fn cut_tail(span: &str) -> &str {
    let trimmed = span.trim_end_matches(['.', ',', ';', ':']);
    if let Some(rest) = trimmed.strip_suffix("()") {
        return rest;
    }
    if trimmed.matches(')').count() > trimmed.matches('(').count() {
        if let Some(rest) = trimmed.strip_suffix(')') {
            return rest;
        }
    }
    match trimmed.rsplit_once(':') {
        Some((path, suffix)) if line_suffix(suffix) => path,
        _ => trimmed,
    }
}

fn line_suffix(suffix: &str) -> bool {
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    match suffix.split_once('-') {
        Some((first, last)) => digits(first) && digits(last),
        None => digits(suffix),
    }
}

fn keep(token: &str, top_level: &BTreeSet<String>) -> bool {
    let Some((first, _)) = token.split_once('/') else {
        return false;
    };
    top_level.contains(first)
        && !token.starts_with(['/', '~'])
        && !token.starts_with("./")
        && !token.starts_with("../")
        && !token.contains(['<', '>', '*', '?', '{', '$'])
        && !token.contains(char::is_whitespace)
        && !token.split_once("://").is_some_and(|(scheme, _)| {
            !scheme.is_empty() && scheme.bytes().all(|byte| byte.is_ascii_alphabetic())
        })
}

/// Whether an entry of `owns` names `path`, a directory holding it or a path below it, or
/// matches it as a glob, with brackets read as a class or as part of a directory name.
pub(super) fn owned_by(path: &str, owns: &[String]) -> bool {
    owns.iter().any(|entry| {
        let directory = entry.strip_suffix("/**").unwrap_or(entry);
        entry == path
            || entry
                .strip_prefix(path)
                .is_some_and(|rest| rest.starts_with('/'))
            || path
                .strip_prefix(directory.trim_end_matches('/'))
                .is_some_and(|rest| rest.starts_with('/'))
    }) || harness_matches(path, owns)
}

/// What a path claim is resolved against: the files at the base and what the plan writes.
pub(super) struct Known {
    pub(super) files: Vec<String>,
    pub(super) owns: Vec<String>,
    /// First components of `files` and of `owns`.
    top_level: BTreeSet<String>,
    /// Extensions of `files` and of `owns`.
    pub(super) extensions: BTreeSet<String>,
}

impl Known {
    fn new(tree: &dyn TreeView, plan: &[StageUnits<'_>]) -> Result<Self> {
        let files = tree.tracked_files()?;
        let owns: Vec<String> = plan
            .iter()
            .flat_map(|stage| {
                stage
                    .units
                    .iter()
                    .flat_map(|unit| &unit.owns)
                    .chain(stage.exempt_paths)
            })
            .cloned()
            .collect();
        let top_level = files
            .iter()
            .chain(&owns)
            .map(|path| path.split('/').next().unwrap_or_default())
            .filter(|first| !first.contains(['*', '?', '[', '{']))
            .map(str::to_owned)
            .collect();
        let extensions = extensions(files.iter().chain(&owns));
        Ok(Self {
            files,
            owns,
            top_level,
            extensions,
        })
    }

    /// Whether `dir` holds a tracked file or an owned path; a tracked file is no directory.
    pub(super) fn is_directory(&self, dir: &str) -> bool {
        self.files.iter().chain(&self.owns).any(|path| {
            path.strip_prefix(dir)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// Whether `claim` is a path claim that neither the base nor the plan answers.
    fn is_missing(&self, tree: &dyn TreeView, claim: &str) -> Result<bool> {
        let Some((parent, _)) = claim.rsplit_once('/') else {
            return Ok(false);
        };
        Ok(self.is_directory(parent)
            && !tree.exists(claim)?
            && !owned_by(claim, &self.owns)
            && !self.names_symbol(tree, claim)?)
    }
}

pub(super) fn resolve_paths(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    texts: &[ClaimText],
) -> Result<Vec<ClaimFailure>> {
    let known = Known::new(tree, plan)?;
    let brief_owners = brief_owners(plan);
    let mut failures = missing_briefs(plan, only_stage, texts);
    for text in texts {
        let owner = brief_owners.get(text.source.as_str()).copied();
        if only_stage.is_some() && only_stage != owner.map(|(stage_id, _)| stage_id) {
            continue;
        }
        let (stage_id, unit_id) = owner.unwrap_or_default();
        for claim in path_claims(&text.text, &known.top_level) {
            if known.is_missing(tree, &claim)? {
                failures.push(ClaimFailure {
                    kind: ClaimKind::Path,
                    stage_id: stage_id.to_owned(),
                    unit_id: unit_id.to_owned(),
                    claim,
                    reason: "does not exist at the base and no unit owns it".to_owned(),
                });
            }
        }
    }
    Ok(failures)
}

fn brief_owners<'a>(plan: &[StageUnits<'a>]) -> BTreeMap<&'a str, (&'a str, &'a str)> {
    let mut owners = BTreeMap::new();
    for stage in plan {
        for unit in stage.units {
            owners
                .entry(unit.brief.as_str())
                .or_insert((stage.stage_id, unit.id.as_str()));
        }
    }
    owners
}

fn missing_briefs(
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    texts: &[ClaimText],
) -> Vec<ClaimFailure> {
    let inputs: BTreeSet<_> = texts.iter().map(|text| text.source.as_str()).collect();
    let mut failures = Vec::new();
    for stage in plan
        .iter()
        .filter(|stage| only_stage.is_none_or(|id| id == stage.stage_id))
    {
        for unit in stage.units {
            if !inputs.contains(unit.brief.as_str()) {
                failures.push(ClaimFailure {
                    kind: ClaimKind::Brief,
                    stage_id: stage.stage_id.to_owned(),
                    unit_id: unit.id.clone(),
                    claim: unit.brief.clone(),
                    reason: "is not a plan input".to_owned(),
                });
            }
        }
    }
    failures
}
