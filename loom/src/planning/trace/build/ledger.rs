//! The findings ledger, with plan resolutions and spec headings.

use std::collections::HashMap;
use std::path::Path;

use super::{count, Cx};
use crate::planning::findings::{self, Finding, FindingGroup, FindingStatus, Importance, Ledger};
use crate::planning::kinds::{classify, section_path, DocKind};
use crate::planning::project::{Feature, Project};
use crate::planning::sections::normalized_hash;
use crate::planning::slug::PlanState;
use crate::planning::trace::{
    FindingState, NodeRef, TraceEntry, TraceFinding, TraceFindingGroup, TraceHeading, TraceProblem,
};

/// What one read of the ledger text yields.
#[derive(Default)]
pub(super) struct LedgerRead {
    pub findings: Vec<TraceFinding>,
    pub groups: Vec<TraceFindingGroup>,
    /// The `normalized_hash` of the text the entries were parsed from, the hash the save routes
    /// compare; `None` when there is no ledger.
    pub hash: Option<String>,
}

/// Load the ledger, reporting parse problems and deriving state and heading for each entry.
pub(super) fn findings(cx: &Cx, problems: &mut Vec<TraceProblem>) -> LedgerRead {
    let path = findings::ledger_path(cx.name(), cx.root());
    let Some(text) = cx.text(&path) else {
        return LedgerRead::default();
    };
    let ledger = findings::parse(text);
    problems.extend(ledger.problems.into_iter().map(|problem| TraceProblem {
        code: problem.code,
        path: path.clone(),
        line: Some(problem.line),
        message: problem.message,
    }));
    let resolutions = resolutions(cx.project, cx.feature);
    let findings: Vec<_> = ledger
        .findings
        .into_iter()
        .map(|finding| {
            let (state, plan) = state_of(&finding, &resolutions);
            let heading = finding
                .where_
                .as_deref()
                .and_then(|where_| heading(cx, where_));
            TraceFinding {
                finding,
                state,
                plan: plan.map(str::to_owned),
                heading,
            }
        })
        .collect();
    let groups = groups(ledger.groups, &findings);
    LedgerRead {
        findings,
        groups,
        hash: Some(normalized_hash(text)),
    }
}

type Resolutions<'a> = HashMap<&'a str, (FindingState, &'a str)>;

/// Index resolving plans by finding id. The plans map iterates in slug order.
fn resolutions<'a>(project: &'a Project, feature: &'a Feature) -> Resolutions<'a> {
    let mut resolved = HashMap::new();
    for plan in project.tree.plans.values() {
        if plan.feature.as_deref() != Some(feature.name.as_str())
            || plan.state == PlanState::Retired
        {
            continue;
        }
        let state = match plan.state {
            PlanState::Done => FindingState::Done,
            _ => FindingState::Planned,
        };
        let ids = project.resolves.get(&plan.slug).into_iter().flatten();
        for id in ids {
            let previous = resolved
                .entry(id.as_str())
                .or_insert((state, plan.slug.as_str()));
            if state == FindingState::Done && previous.0 != FindingState::Done {
                *previous = (state, plan.slug.as_str());
            }
        }
    }
    for entry in feature.metaplans.iter().flat_map(|(_, entries)| entries) {
        let Some(slug) = entry.slug.as_deref() else {
            continue;
        };
        if project.tree.plan(slug).is_none() {
            for id in &entry.resolves {
                resolved
                    .entry(id.as_str())
                    .or_insert((FindingState::Planned, slug));
            }
        }
    }
    resolved
}

fn state_of<'a>(finding: &Finding, resolved: &Resolutions<'a>) -> (FindingState, Option<&'a str>) {
    let state = match finding.status {
        FindingStatus::Dropped(_) => FindingState::Dropped,
        FindingStatus::Closed(_) => FindingState::Closed,
        FindingStatus::Duplicate(_) => FindingState::Duplicate,
        FindingStatus::Open => {
            if let Some(&(state, slug)) = resolved.get(finding.id.as_str()) {
                return (state, Some(slug));
            }
            FindingState::Open
        }
    };
    (state, None)
}

fn heading(cx: &Cx, where_: &str) -> Option<NodeRef> {
    let (path, anchor) = where_.split_once('#')?;
    let path = Path::new(path);
    let DocKind::ProductSection { feature, .. } = classify(path, cx.root()) else {
        return None;
    };
    if feature.as_deref() != Some(cx.name()) {
        return None;
    }
    cx.project.docs.get(path)?.sections.find(anchor)?;
    Some(NodeRef {
        path: path.to_path_buf(),
        anchor: Some(anchor.to_owned()),
    })
}

fn groups(groups: Vec<FindingGroup>, findings: &[TraceFinding]) -> Vec<TraceFindingGroup> {
    let mut members = HashMap::<&str, Vec<&TraceFinding>>::new();
    for finding in findings {
        if let Some(group) = &finding.finding.group {
            members.entry(group.as_str()).or_default().push(finding);
        }
    }
    groups
        .into_iter()
        .map(|mut group| {
            let members = members.remove(group.id.as_str()).unwrap_or_default();
            let open = members
                .iter()
                .filter(|found| found.state == FindingState::Open);
            let open_count = count(open.clone().count());
            group.importance = shown(&group, open.map(|found| found.finding.importance));
            TraceFindingGroup {
                group,
                members: members
                    .iter()
                    .map(|found| found.finding.id.clone())
                    .collect(),
                open_count,
            }
        })
        .collect()
}

/// A group's shown importance: its own when pinned, else the highest of its members in trace
/// state open, else its own.
fn shown(group: &FindingGroup, open: impl Iterator<Item = Importance>) -> Importance {
    let highest = open.max().filter(|_| !group.pinned);
    highest.unwrap_or(group.importance)
}

/// The importance the trace shows for `group`, from a `ledger` read apart from the loaded
/// project, for a writer that stores what the reader saw.
pub fn shown_importance(
    project: &Project,
    feature: &Feature,
    ledger: &Ledger,
    group: &FindingGroup,
) -> Importance {
    let resolved = resolutions(project, feature);
    let members = ledger.findings.iter();
    let open = members.filter(|found| {
        found.group.as_ref() == Some(&group.id)
            && state_of(found, &resolved).0 == FindingState::Open
    });
    shown(group, open.map(|found| found.importance))
}

/// Attach open finding ids to the Coverage headings they name.
pub(super) fn attach(headings: &mut [TraceHeading], findings: &[TraceFinding]) {
    for finding in findings
        .iter()
        .filter(|found| found.state == FindingState::Open)
    {
        let Some(node) = &finding.heading else {
            continue;
        };
        let heading = headings.iter_mut().find(|heading| {
            heading.path == node.path && Some(heading.anchor.as_str()) == node.anchor.as_deref()
        });
        if let Some(heading) = heading {
            heading.findings.push(finding.finding.id.clone());
        }
    }
}

/// The metaplan entries in document order.
pub(super) fn entries(cx: &Cx) -> Vec<TraceEntry> {
    let mut out = Vec::new();
    for (_, entries) in &cx.feature.metaplans {
        for entry in entries {
            let plan = entry
                .slug
                .as_deref()
                .and_then(|slug| cx.project.tree.plan(slug));
            let covers = entry.covers.iter().map(|section| NodeRef {
                path: section_path(cx.name(), section.number, cx.root()),
                anchor: section.anchor.clone(),
            });
            out.push(TraceEntry {
                anchor: entry.anchor.clone(),
                title: entry.heading.clone(),
                slug: entry.slug.clone(),
                plan: plan.map(|plan| plan.path.clone()),
                covers: covers.collect(),
            });
        }
    }
    out
}
