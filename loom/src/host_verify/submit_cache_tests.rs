//! Cache policy restrictions on reuse and coalescing.

use super::super::tests_submit::{joined, queued, request, state_root, subset, waiting, HEAD_A};
use super::{store, submit, CachePolicy, JobState, SubmitRequest};
use chrono::Utc;

#[test]
fn a_bypass_request_is_answered_only_by_a_bypass_job() {
    for cache in [CachePolicy::Refresh, CachePolicy::Use, CachePolicy::Bypass] {
        let (_tmp, work) = state_root();
        let now = Utc::now();
        let initial = SubmitRequest {
            cache,
            ..request("r1", HEAD_A, false)
        };
        let mut current = queued(submit(&work, &initial, now).unwrap());
        current.state = JobState::Running;
        store::save_current(&work, &current).unwrap();

        let bypass = SubmitRequest {
            cache: CachePolicy::Bypass,
            ..request("r2", HEAD_A, false)
        };
        let outcome = submit(&work, &bypass, now).unwrap();
        if cache == CachePolicy::Bypass {
            assert_eq!(joined(outcome).id, current.id);
        } else {
            let (pending, behind) = waiting(outcome);
            assert_eq!(behind, current.id);
            assert_eq!(pending.cache, CachePolicy::Bypass);
        }

        let job = joined(submit(&work, &request("r3", HEAD_A, false), now).unwrap());
        assert_eq!(job.id, current.id);
        assert_eq!(job.cache, cache);
    }
}

#[test]
fn widening_keeps_the_strongest_policy() {
    use CachePolicy::{Bypass, Refresh, Use};

    for (first, second, strongest) in [
        (Use, Bypass, Bypass),
        (Refresh, Bypass, Bypass),
        (Use, Refresh, Refresh),
        (Bypass, Refresh, Bypass),
    ] {
        let (_tmp, work) = state_root();
        let now = Utc::now();
        let current = queued(submit(&work, &subset("r1", &[1]), now).unwrap());
        let first = SubmitRequest {
            cache: first,
            ..subset("r2", &[2])
        };
        let second = SubmitRequest {
            cache: second,
            ..subset("r3", &[3])
        };
        let (original, behind) = waiting(submit(&work, &first, now).unwrap());
        let (widened, _) = waiting(submit(&work, &second, now).unwrap());
        assert_eq!(behind, current.id);
        assert_eq!(widened.id, original.id);
        assert_eq!(widened.cache, strongest);
        assert_eq!(widened.criteria, Some(vec![2, 3]));
    }
}
