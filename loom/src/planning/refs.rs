//! The documents that depend on a document or on one of its headings: links and path tokens,
//! `Covers:` and `Implements` lines, and the stub that declares the document.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::planning::findings::ledger_path;
use crate::planning::kinds::{feature_dir_name, DocKind};
use crate::planning::project::{Project, ProjectDoc};
use crate::planning::sections::Span;
use crate::planning::trace::tokens::{stage_lines, SectionRef};
use crate::planning::xref::{token_anchors, RefForm, Reference};

#[cfg(test)]
mod tests;

/// How a document depends on the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefKind {
    /// A Markdown link, a docs root path in text or a backticked plan filename.
    Link,
    /// A metaplan entry's `Covers:` line.
    Covers,
    /// A plan's `Implements:` or `Implements (stage:<id>):` line.
    Implements,
    /// The vision row of a section, or the metaplan entry of a plan.
    Stub,
}

impl RefKind {
    /// The name the kind serializes to.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Covers => "covers",
            Self::Implements => "implements",
            Self::Stub => "stub",
        }
    }
}

/// One line of a document that depends on the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Dependent {
    /// Repository-relative path of the depending document.
    pub path: PathBuf,
    /// One-based line of the dependency.
    pub line: usize,
    /// How the document depends on the target.
    pub kind: RefKind,
    /// The reference as written, the section token, the entry heading or the row name.
    pub text: String,
    /// The anchor the dependent names; `None` names the whole document.
    pub anchor: Option<String>,
    /// Whether the depending document is locked.
    pub locked: bool,
}

/// Why a target has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefsError {
    /// The path is not a document of the project.
    UnknownDocument { path: PathBuf, docs_root: String },
    /// The document has no heading with the anchor.
    UnknownHeading { path: PathBuf, anchor: String },
    /// The target is a plan whose slug has several copies, which share one document id, so
    /// references cannot be told apart.
    PlanCopies { slug: String, paths: Vec<PathBuf> },
    /// The target shares its document id with other documents, for the same reason.
    SharedId { id: String, paths: Vec<PathBuf> },
}

impl fmt::Display for RefsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownDocument { path, docs_root } => {
                let path = path.display();
                write!(f, "{path} is not a document under {docs_root}/")
            }
            Self::UnknownHeading { path, anchor } => {
                write!(f, "{} has no heading #{anchor}", path.display())
            }
            Self::PlanCopies { slug, paths } => {
                write!(f, "plan {slug} has more than one copy: {}", listed(paths))
            }
            Self::SharedId { id, paths } => {
                let paths = listed(paths);
                write!(f, "more than one document has the id {id}: {paths}")
            }
        }
    }
}

impl std::error::Error for RefsError {}

fn listed(paths: &[PathBuf]) -> String {
    let paths: Vec<_> = paths.iter().map(|p| p.display().to_string()).collect();
    paths.join(", ")
}

/// Every line of the project that depends on the document at `target`, or on its heading
/// `anchor`, sorted by path and line.
pub fn dependents(
    project: &Project,
    target: &Path,
    anchor: Option<&str>,
) -> Result<Vec<Dependent>, RefsError> {
    let query = Query::new(project, target, anchor)?;
    let mut found = query.links();
    let stubs = match &query.target.doc.kind {
        DocKind::ProductSection {
            feature: Some(feature),
            number,
        } => {
            found.extend(query.covers(feature, *number));
            found.extend(query.implements(feature, *number));
            query.section_stubs(feature, *number)
        }
        DocKind::Plan {
            slug,
            feature: Some(feature),
            ..
        } => query.plan_stubs(feature, slug),
        _ => Vec::new(),
    };
    found.extend(stubs);
    drop_declared_links(&mut found);
    found.sort_by(|a, b| {
        (&a.path, a.line, a.kind, &a.text, &a.anchor)
            .cmp(&(&b.path, b.line, b.kind, &b.text, &b.anchor))
    });
    found.dedup();
    Ok(found)
}

/// Drop each link on the line of a stub, `Covers` or `Implements` dependent: it is the same
/// dependency.
fn drop_declared_links(found: &mut Vec<Dependent>) {
    let declared: HashSet<(PathBuf, usize)> = found
        .iter()
        .filter(|d| d.kind != RefKind::Link)
        .map(|d| (d.path.clone(), d.line))
        .collect();
    found.retain(|d| d.kind != RefKind::Link || !declared.contains(&(d.path.clone(), d.line)));
}

/// A validated target.
struct Query<'a> {
    project: &'a Project,
    target: &'a ProjectDoc,
    anchor: Option<&'a str>,
}

impl<'a> Query<'a> {
    fn new(project: &'a Project, path: &Path, anchor: Option<&'a str>) -> Result<Self, RefsError> {
        let unknown = || RefsError::UnknownDocument {
            path: path.to_path_buf(),
            docs_root: project.tree.docs_root.name().to_string(),
        };
        let target = project.docs.get(path).ok_or_else(unknown)?;
        refuse_shared_id(project, target)?;
        let query = Query {
            project,
            target,
            anchor,
        };
        match anchor {
            Some(anchor) if query.span(anchor).is_none() => Err(RefsError::UnknownHeading {
                path: path.to_path_buf(),
                anchor: anchor.to_string(),
            }),
            _ => Ok(query),
        }
    }

    /// The span of the target's heading with exactly this anchor.
    fn span(&self, anchor: &str) -> Option<&'a Span> {
        let headings = &self.target.sections.headings;
        headings
            .iter()
            .find(|h| h.anchor == anchor)
            .map(|h| &h.span)
    }

    /// Whether a reference naming `named` depends on the queried heading: either side names
    /// the whole document, the anchors are equal, or one heading's span holds the other's.
    fn matches(&self, named: Option<&str>) -> bool {
        let (Some(query), Some(named)) = (self.anchor, named) else {
            return true;
        };
        if query == named {
            return true;
        }
        let holds = |outer: &Span, inner: &Span| {
            outer.start_line <= inner.start_line && inner.end_line <= outer.end_line
        };
        match (self.span(query), self.span(named)) {
            (Some(a), Some(b)) => holds(a, b) || holds(b, a),
            _ => false,
        }
    }

    /// A dependent at the zero-based `line` of `path`.
    fn dependent(
        &self,
        path: &Path,
        line: usize,
        kind: RefKind,
        text: String,
        anchor: Option<String>,
    ) -> Dependent {
        let doc = self.project.docs.get(path);
        Dependent {
            path: path.to_path_buf(),
            line: line + 1,
            kind,
            text,
            anchor,
            locked: doc.is_some_and(|doc| doc.lock.is_some()),
        }
    }

    fn links(&self) -> Vec<Dependent> {
        let docs = self.project.docs.iter();
        docs.filter(|(path, _)| **path != self.target.doc.path)
            .flat_map(|(path, doc)| doc.references.iter().map(move |r| (path, r)))
            .flat_map(|(path, reference)| self.link(path, reference))
            .collect()
    }

    fn link(&self, path: &Path, reference: &Reference) -> Vec<Dependent> {
        let Some((id, resolved)) = &reference.target else {
            return Vec::new();
        };
        if *id != self.target.doc.id {
            return Vec::new();
        }
        let text = self.project.text(path).unwrap_or_default();
        let line = text.lines().nth(reference.line).unwrap_or_default();
        if line.starts_with("About:") && self.is_ledger(path) {
            return Vec::new();
        }
        let token = reference.form == RefForm::PathToken;
        let anchors = if token {
            token_anchors(line, &reference.raw)
        } else {
            vec![resolved.clone()]
        };
        anchors
            .into_iter()
            .filter(|anchor| self.matches(anchor.as_deref()))
            .map(|anchor| {
                // A path token's `raw` stops before its anchor.
                let text = match &anchor {
                    Some(anchor) if token => format!("{}#{anchor}", reference.raw),
                    _ => reference.raw.clone(),
                };
                self.dependent(path, reference.line, RefKind::Link, text, anchor)
            })
            .collect()
    }

    /// Whether `path` is a feature's findings ledger.
    fn is_ledger(&self, path: &Path) -> bool {
        let root = &self.project.tree.docs_root;
        feature_dir_name(path, root).is_some_and(|f| ledger_path(f, root) == path)
    }

    /// The claims naming section `number` that match the query.
    fn claimed<'c>(
        &'c self,
        claims: &'c [SectionRef],
        number: u32,
    ) -> impl Iterator<Item = &'c SectionRef> {
        claims
            .iter()
            .filter(move |c| c.number == number && self.matches(c.anchor.as_deref()))
    }

    /// One dependent per metaplan entry whose `Covers:` line names the section.
    fn covers(&self, feature: &str, number: u32) -> Vec<Dependent> {
        let mut found = Vec::new();
        let metaplans = self.project.feature(feature).into_iter();
        for (path, entries) in metaplans.flat_map(|f| &f.metaplans) {
            for entry in entries {
                let Some(claim) = self.claimed(&entry.covers, number).next() else {
                    continue;
                };
                let (heading, anchor) = (entry.heading.clone(), claim.anchor.clone());
                found.push(self.dependent(path, entry.line, RefKind::Covers, heading, anchor));
            }
        }
        found
    }

    /// The `Implements` lines, bare and per stage, of the feature's plans.
    fn implements(&self, feature: &str, number: u32) -> Vec<Dependent> {
        let mut found = Vec::new();
        let plans = self.project.tree.plans.values();
        for plan in plans.filter(|p| p.feature.as_deref() == Some(feature)) {
            let bare = self.project.implements.get(&plan.slug);
            let bare = bare.map(|line| (line.line.unwrap_or(0), line.claims()));
            let text = self.project.text(&plan.path).unwrap_or_default();
            let stages = stage_lines(text).into_iter().map(|s| (s.line, s.refs));
            for (line, claims) in bare.into_iter().chain(stages) {
                for claim in self.claimed(&claims, number) {
                    let (token, anchor) = (section_token(claim), claim.anchor.clone());
                    let kind = RefKind::Implements;
                    found.push(self.dependent(&plan.path, line, kind, token, anchor));
                }
            }
        }
        found
    }

    /// The vision row of the section.
    fn section_stubs(&self, feature: &str, number: u32) -> Vec<Dependent> {
        let vision = self.project.docs.values().find(
            |doc| matches!(&doc.doc.kind, DocKind::Vision { feature: Some(f) } if f == feature),
        );
        let rows = self
            .project
            .feature(feature)
            .and_then(|f| f.vision_rows.as_ref().ok());
        let (Some(vision), Some(rows)) = (vision, rows) else {
            return Vec::new();
        };
        rows.iter()
            .filter(|row| row.number == number)
            .map(|row| {
                let path = &vision.doc.path;
                self.dependent(path, row.line, RefKind::Stub, row.name.clone(), None)
            })
            .collect()
    }

    /// The metaplan entry of the plan.
    fn plan_stubs(&self, feature: &str, slug: &str) -> Vec<Dependent> {
        let metaplans = self.project.feature(feature).into_iter();
        metaplans
            .flat_map(|f| &f.metaplans)
            .flat_map(|(path, entries)| entries.iter().map(move |entry| (path, entry)))
            .filter(|(_, entry)| entry.slug.as_deref() == Some(slug))
            .map(|(path, entry)| {
                let heading = entry.heading.clone();
                self.dependent(path, entry.line, RefKind::Stub, heading, None)
            })
            .collect()
    }
}

/// Fail for a target whose document id another document has too: references resolve to an id,
/// so they cannot be told apart.
fn refuse_shared_id(project: &Project, target: &ProjectDoc) -> Result<(), RefsError> {
    let id = &target.doc.id;
    let paths: Vec<PathBuf> = project
        .docs
        .iter()
        .filter(|(_, doc)| doc.doc.id == *id)
        .map(|(path, _)| path.clone())
        .collect();
    if paths.len() < 2 {
        return Ok(());
    }
    Err(match &target.doc.kind {
        DocKind::Plan { slug, .. } => RefsError::PlanCopies {
            slug: slug.clone(),
            paths,
        },
        _ => RefsError::SharedId {
            id: id.0.clone(),
            paths,
        },
    })
}

/// A claim as an `Implements` line writes it.
fn section_token(claim: &SectionRef) -> String {
    let number = claim.number;
    match &claim.anchor {
        Some(anchor) => format!("section_{number:02}#{anchor}"),
        None => format!("section_{number:02}"),
    }
}
