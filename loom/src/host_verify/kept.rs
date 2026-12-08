//! Which acceptance passes of a stage's latest completion run the next one may
//! keep unrun while another criterion still fails.
//!
//! A kept pass never certifies a tree: no field of the binding proves that a
//! criterion's inputs are unchanged, so the completion runs every kept
//! criterion once the others pass ([`confirm_kept`]).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{CriterionOutcome, JobKind};
use crate::models::stage::{Stage, StageType};
use crate::verify::criteria::CachePolicy;

/// What a set of kept passes is valid for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBinding {
    pub session_id: String,
    pub policy: String,
    pub base: String,
}

/// The acceptance criteria that passed in a stage's latest completion run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPasses {
    pub binding: KeptBinding,
    /// Criterion index to contract digest.
    pub passes: BTreeMap<usize, String>,
}

/// Whether `stage` is of the kind whose completions keep passes at all: a
/// version 2 standard stage, which has the review gate and the impact-selected
/// tests behind it.
pub(super) fn keeps_passes(stage: &Stage) -> bool {
    stage.stage_type == StageType::Standard && stage.plan_version == 2
}

/// Whether a job may keep passes: a completion of a stage that
/// `keeps_passes`, under the cache policy `Use`.
pub fn eligible(stage: &Stage, kind: JobKind, cache: CachePolicy) -> bool {
    keeps_passes(stage) && kind == JobKind::Complete && cache == CachePolicy::Use
}

/// The criterion indexes whose stored pass still holds. Empty when `stored` is
/// `None` or its binding differs from `binding` in any field.
pub fn kept_indices(
    stored: Option<&KeptPasses>,
    binding: &KeptBinding,
    digests: &[Option<String>],
) -> BTreeSet<usize> {
    let Some(stored) = stored.filter(|stored| stored.binding == *binding) else {
        return BTreeSet::new();
    };
    stored
        .passes
        .iter()
        .filter(|(index, digest)| digests.get(**index).and_then(Option::as_ref) == Some(*digest))
        .map(|(index, _)| *index)
        .collect()
}

/// The passes a finished acceptance phase leaves behind: every passed
/// `acceptance-<n>` outcome whose `digests[n]` is `Some`, kept ones included.
pub fn passes_of(
    binding: KeptBinding,
    digests: &[Option<String>],
    outcomes: &[CriterionOutcome],
) -> KeptPasses {
    let passes = outcomes
        .iter()
        .filter(|outcome| outcome.passed)
        .filter_map(|outcome| {
            let index = acceptance_index(&outcome.label)?;
            let digest = digests.get(index)?.clone()?;
            Some((index, digest))
        })
        .collect();
    KeptPasses { binding, passes }
}

/// Whether the kept criteria must run now: every `acceptance-<n>` outcome in
/// `outcomes` passed, or there is none. Other labels are ignored.
pub fn confirm_kept(outcomes: &[CriterionOutcome]) -> bool {
    outcomes
        .iter()
        .filter(|outcome| acceptance_index(&outcome.label).is_some())
        .all(|outcome| outcome.passed)
}

/// The inverse of `child_progress::acceptance_label`.
fn acceptance_index(label: &str) -> Option<usize> {
    label.strip_prefix("acceptance-")?.parse().ok()
}
