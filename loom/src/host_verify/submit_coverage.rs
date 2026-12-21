//! How a request compares with a live job of its stage: whether the job answers
//! it, whether it waits behind the job, and how a record takes it in.

use std::collections::BTreeSet;

use crate::host_verify::{JobKind, JobRecord};
use crate::verify::criteria::CachePolicy;

use super::SubmitRequest;

/// Relay request ids a record keeps; the oldest goes first.
const MAX_REQUESTS: usize = 16;

/// Whether the non-terminal `current` job answers `request` as well: the same tree, a cache
/// policy at least as strong as the requested one, and every criterion the request selects. The
/// kinds match, except that a completion, which verifies every criterion, also answers a check
/// of any selection; a completion joins only its own session's. A check under the policy `Use`
/// accepts a held result, so a `Use` completion that held a passed check answers it; a
/// `--no-cache` or `--rerun` check asks for every check to run, and only a job at least as strong,
/// which holds nothing, answers it. A contracts check or a check at the base (`own`, or the
/// current job's) answers nothing else and is answered by nothing: a trial's replacement bytes
/// are its own selection.
pub(super) fn covers(current: &JobRecord, request: &SubmitRequest<'_>, own: bool) -> bool {
    !own && !current.contracts
        && !current.at_base
        && current.head == request.head
        && current.tree_digest == request.tree_digest
        && strength(current.cache) >= strength(request.cache)
        && runs_selection(current.criteria.as_deref(), request.criteria.as_deref())
        && match (current.kind, request.kind) {
            (JobKind::Complete, JobKind::Complete) => current.session_id == request.session_id,
            (JobKind::Complete, JobKind::Check) => true,
            (current_kind, request_kind) => current_kind == request_kind,
        }
}

/// Whether a job running `job`'s criteria runs all of `request`'s: a job
/// without a selection runs every criterion, and only such a job answers a
/// request for every criterion.
fn runs_selection(job: Option<&[usize]>, request: Option<&[usize]>) -> bool {
    match (job, request) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(job), Some(request)) => request.iter().all(|index| job.contains(index)),
    }
}

/// Same session only: the cache policy follows the job's session.
pub(super) fn waits_behind(current: &JobRecord, request: &SubmitRequest<'_>) -> bool {
    request.kind == JobKind::Check
        && current.kind == JobKind::Check
        && current.head == request.head
        && current.tree_digest == request.tree_digest
        && current.session_id == request.session_id
}

fn strength(policy: CachePolicy) -> u8 {
    match policy {
        CachePolicy::Use => 0,
        CachePolicy::Refresh => 1,
        CachePolicy::Bypass => 2,
    }
}

/// Widen a waiting job so that it also answers `request`.
pub(super) fn widen(record: &mut JobRecord, request: &SubmitRequest<'_>) {
    record.criteria = union(record.criteria.as_deref(), request.criteria.as_deref());
    record.cache = std::cmp::max_by_key(record.cache, request.cache, |policy| strength(*policy));
    add_request(record, request.request_id);
}

/// The criteria of both selections; `None`, every criterion, absorbs the other.
fn union(a: Option<&[usize]>, b: Option<&[usize]>) -> Option<Vec<usize>> {
    Some(
        a?.iter()
            .chain(b?)
            .copied()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    )
}

pub(super) fn add_request(record: &mut JobRecord, request_id: &str) {
    if !record.requests.iter().any(|id| id == request_id) {
        record.requests.push(request_id.to_string());
    }
    let excess = record.requests.len().saturating_sub(MAX_REQUESTS);
    record.requests = record.requests.split_off(excess);
}
