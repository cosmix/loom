//! The pure apply rules of a sort result (common.md D12). The sorter is never trusted: each
//! decision is checked against the ledger as it stands and applied whole or refused whole.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::Result;

mod citation;
mod result;

use citation::cite;
pub(in crate::planning::findings) use citation::plain_relative;
pub use result::{
    Citation, GoneCitation, PathCitation, PlanCitation, SortClosure, SortDecision, SortGroup,
    SortResult,
};

use super::{
    id_number, next_group_id, parse, reason, set_group, set_importance, set_note, set_sorted,
    set_status, sorted_hash, title, upsert_group, Finding, FindingGroup, FindingStatus, Ledger,
    MAX_GROUP_MEMBERS,
};
use crate::utils::text::single_line;

/// Who the ledger records for what the sort settles.
const DECIDED_BY: &str = "claude";
/// The prefix of a group the sort proposes and the ledger does not hold yet.
const NEW_GROUP: &str = "new-";
const PINNED: &str = "pinned";
const UNKNOWN_GROUP_ID: &str = "unknown group";

/// The entries a sort was given: id to the `Sorted:` hash of the text it read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubmittedBatch {
    pub entries: BTreeMap<String, String>,
    /// Entries to record nothing about while they stay open: a recheck read them unsorted.
    held: BTreeSet<String>,
}

impl SubmittedBatch {
    /// The batch of the entries of `ledger_text` named by `ids`.
    pub fn of(ledger_text: &str, ids: &[String]) -> Self {
        let mut batch = Self::default();
        for finding in named(ledger_text, ids) {
            let hash = sorted_hash(&finding.text);
            batch.entries.insert(finding.id, hash);
        }
        batch
    }

    /// The batch of a recheck, which groups and grades nothing: an entry not sorted in its
    /// current text and left open is not marked sorted, so the next sort still reads it.
    pub fn for_recheck(ledger_text: &str, ids: &[String]) -> Self {
        let mut batch = Self::of(ledger_text, ids);
        batch.held = named(ledger_text, ids)
            .into_iter()
            .filter(|finding| finding.sorted != Some(sorted_hash(&finding.text)))
            .map(|finding| finding.id)
            .collect();
        batch
    }
}

/// The entries of `ledger_text` that `ids` names.
fn named(ledger_text: &str, ids: &[String]) -> Vec<Finding> {
    let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut findings = parse(ledger_text).findings;
    findings.retain(|finding| wanted.contains(finding.id.as_str()));
    findings
}

type PathCheck<'a> = Box<dyn Fn(&str, Option<u64>) -> bool + 'a>;
type PlanCheck<'a> = Box<dyn Fn(&str, Option<&str>) -> bool + 'a>;

/// What the rules need to know beyond the ledger.
pub struct ApplyContext<'a> {
    batch: SubmittedBatch,
    path_exists: PathCheck<'a>,
    plan_exists: PlanCheck<'a>,
    blocked: Box<dyn Fn(&str) -> bool + 'a>,
}

impl<'a> ApplyContext<'a> {
    /// `path_exists(path, line)` answers for a repository path that goes through no symlink;
    /// `plan_exists(slug, stage)` for a plan of the ledger's feature.
    pub fn new(
        batch: SubmittedBatch,
        path_exists: impl Fn(&str, Option<u64>) -> bool + 'a,
        plan_exists: impl Fn(&str, Option<&str>) -> bool + 'a,
    ) -> Self {
        Self {
            batch,
            path_exists: Box::new(path_exists),
            plan_exists: Box::new(plan_exists),
            blocked: Box::new(|_| false),
        }
    }

    /// Paths `path_exists` refuses to follow. They are never read as gone.
    pub fn with_blocked(mut self, blocked: impl Fn(&str) -> bool + 'a) -> Self {
        self.blocked = Box::new(blocked);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    pub text: String,
    /// Entry decisions and group revisions accepted. An entry decision on an entry a recheck
    /// holds may write nothing.
    pub applied: usize,
    pub refused: Vec<Refusal>,
}

/// Apply `result` to `ledger_text`, entry by entry: a refused decision changes nothing and never
/// fails the others.
pub fn apply_sort(ledger_text: &str, result: &SortResult, ctx: &ApplyContext<'_>) -> ApplyOutcome {
    let mut sorting = Sorting {
        ctx,
        groups: result.groups.iter().map(|g| (g.id.as_str(), g)).collect(),
        created: HashMap::new(),
        decided: HashSet::new(),
        outcome: ApplyOutcome {
            text: ledger_text.to_owned(),
            applied: 0,
            refused: Vec::new(),
        },
    };
    for group in result.groups.iter() {
        sorting.regroup(group);
    }
    for decision in &result.entries {
        sorting.decide(decision);
    }
    sorting.outcome
}

/// Where an entry moves.
enum Target<'a> {
    Existing(String),
    New(&'a SortGroup),
}

/// A decision that passed every rule.
struct Change<'a> {
    target: Option<Target<'a>>,
    status: Option<FindingStatus>,
    /// The `Sorted:` hash to record; `None` for a held entry left open.
    hash: Option<String>,
}

struct Sorting<'a, 'c> {
    ctx: &'a ApplyContext<'c>,
    groups: HashMap<&'a str, &'a SortGroup>,
    /// Proposed group id to the ledger id it was written under.
    created: HashMap<String, String>,
    decided: HashSet<String>,
    outcome: ApplyOutcome,
}

impl<'a> Sorting<'a, '_> {
    fn refuse(&mut self, id: &str, reason: impl Into<String>) {
        self.outcome.refused.push(Refusal {
            id: id.to_owned(),
            reason: reason.into(),
        });
    }

    /// Retitle or regrade a group the ledger already holds, unless a person pinned it.
    fn regroup(&mut self, group: &SortGroup) {
        if group.id.starts_with(NEW_GROUP) {
            return;
        }
        let ledger = parse(&self.outcome.text);
        let Some(old) = ledger.groups.iter().find(|g| g.id == group.id) else {
            return self.refuse(&group.id, UNKNOWN_GROUP_ID);
        };
        let new = revised(old, group);
        if new == *old {
            return;
        }
        if old.pinned {
            return self.refuse(&group.id, PINNED);
        }
        match upsert_group(&self.outcome.text, new) {
            Ok(text) => {
                self.outcome.text = text;
                self.outcome.applied += 1;
            }
            Err(error) => self.refuse(&group.id, error.to_string()),
        }
    }

    fn decide(&mut self, decision: &SortDecision) {
        let written = self.check(decision).map_err(str::to_owned);
        let written = written.and_then(|change| {
            self.write(decision, change)
                .map_err(|error| error.to_string())
        });
        match written {
            Ok(()) => self.outcome.applied += 1,
            Err(reason) => self.refuse(&decision.id, reason),
        }
    }

    fn check(&mut self, decision: &SortDecision) -> Result<Change<'a>, &'static str> {
        if !self.decided.insert(decision.id.clone()) {
            return Err("decided twice");
        }
        let batch = &self.ctx.batch.entries;
        let hash = batch.get(&decision.id).ok_or("not in batch")?.clone();
        let ledger = parse(&self.outcome.text);
        let finding = ledger.findings.iter().find(|f| f.id == decision.id);
        let finding = finding.ok_or("unknown id")?;
        if sorted_hash(&finding.text) != hash {
            return Err("changed since the sort read it");
        }
        if !finding.status.is_open() {
            return Err("not open");
        }
        if finding.pinned && changes_pinned_field(finding, decision) {
            return Err(PINNED);
        }
        let status = self.status(&ledger, finding, decision)?;
        let held = status.is_none() && self.ctx.batch.held.contains(&decision.id);
        let target = match held {
            true => None,
            false => self.target(&ledger, finding, decision)?,
        };
        Ok(Change {
            status,
            target,
            hash: (!held).then_some(hash),
        })
    }

    fn status(
        &self,
        ledger: &Ledger,
        finding: &Finding,
        decision: &SortDecision,
    ) -> Result<Option<FindingStatus>, &'static str> {
        match (&decision.close, &decision.duplicate_of) {
            (Some(_), Some(_)) => Err("both a closure and a duplicate"),
            (Some(closure), None) => {
                let why = reason(&closure.reason).ok_or("a closure needs a reason")?;
                let citation = cite(finding, &closure.citation, self.ctx)?;
                Ok(Some(FindingStatus::Closed(format!("{why} ({citation})"))))
            }
            (None, Some(of)) => {
                let earlier = id_number(of, "F-") < id_number(&finding.id, "F-");
                if !earlier || !ledger.findings.iter().any(|f| f.id == *of) {
                    return Err("missing duplicate target");
                }
                Ok(Some(FindingStatus::Duplicate(of.clone())))
            }
            (None, None) => Ok(None),
        }
    }

    fn target(
        &self,
        ledger: &Ledger,
        finding: &Finding,
        decision: &SortDecision,
    ) -> Result<Option<Target<'a>>, &'static str> {
        let Some(wanted) = decision.group.as_deref() else {
            return Ok(None);
        };
        let proposed = wanted.starts_with(NEW_GROUP);
        let existing = match self.created.get(wanted) {
            Some(id) => id.as_str(),
            None if proposed => {
                let group = self.groups.get(wanted).copied();
                let group = group.filter(|g| !single_line(&g.title).is_empty());
                return Ok(Some(Target::New(group.ok_or("new group needs a title")?)));
            }
            None => wanted,
        };
        if finding.group.as_deref() == Some(existing) {
            return Ok(None);
        }
        if !ledger.groups.iter().any(|g| g.id == existing) {
            return Err(UNKNOWN_GROUP_ID);
        }
        let members = ledger.findings.iter();
        let members = members.filter(|f| f.group.as_deref() == Some(existing));
        if members.count() >= MAX_GROUP_MEMBERS {
            return Err("group full");
        }
        Ok(Some(Target::Existing(existing.to_owned())))
    }

    /// Write a checked decision. The ledger takes all of it or none.
    fn write(&mut self, decision: &SortDecision, change: Change<'a>) -> Result<()> {
        let id = &decision.id;
        let ids = std::slice::from_ref(id);
        let mut text = self.outcome.text.clone();
        let mut created = None;
        match change.target {
            Some(Target::Existing(group)) => text = set_group(&text, ids, Some(&group))?,
            Some(Target::New(proposed)) => {
                let group = new_group(&text, proposed);
                let group_id = group.id.clone();
                text = set_group(&upsert_group(&text, group)?, ids, Some(&group_id))?;
                created = Some((proposed.id.clone(), group_id));
            }
            None => {}
        }
        let grade = decision.importance.filter(|_| change.hash.is_some());
        if let Some(importance) = grade {
            text = set_importance(&text, id, importance)?;
        }
        let note = match &change.status {
            Some(status) => {
                text = set_status(&text, id, status, Some(DECIDED_BY))?;
                None
            }
            None => decision.note.as_deref(),
        };
        text = set_note(&text, id, note)?;
        if let Some(hash) = &change.hash {
            text = set_sorted(&text, id, hash)?;
        }
        self.outcome.text = text;
        self.created.extend(created);
        Ok(())
    }
}

/// `old` with what the sort says about it; an empty field keeps the old value.
fn revised(old: &FindingGroup, group: &SortGroup) -> FindingGroup {
    let heading = single_line(&group.title);
    let summary = single_line(&group.summary);
    FindingGroup {
        id: old.id.clone(),
        title: if heading.is_empty() {
            old.title.clone()
        } else {
            title(&heading)
        },
        summary: if summary.is_empty() {
            old.summary.clone()
        } else {
            summary
        },
        importance: group.importance.unwrap_or(old.importance),
        pinned: old.pinned,
    }
}

fn new_group(text: &str, proposed: &SortGroup) -> FindingGroup {
    FindingGroup {
        id: next_group_id(&parse(text)),
        title: proposed.title.clone(),
        summary: proposed.summary.clone(),
        importance: proposed.importance.unwrap_or_default(),
        pinned: false,
    }
}

fn changes_pinned_field(finding: &Finding, decision: &SortDecision) -> bool {
    let group = decision.group.as_ref();
    group.is_some_and(|group| finding.group.as_ref() != Some(group))
        || decision
            .importance
            .is_some_and(|importance| importance != finding.importance)
        || decision.close.is_some()
        || decision.duplicate_of.is_some()
}
