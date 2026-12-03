use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::PersonId;
use crate::plan_server::ids::BrowserId;

#[derive(Default)]
pub struct IdentityLeases {
    last_touch: Mutex<HashMap<(PersonId, BrowserId), Instant>>,
}

impl IdentityLeases {
    pub fn touch(&self, id: &PersonId, browser: &BrowserId, now: Instant) {
        self.last_touch
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry((id.clone(), browser.clone()))
            .and_modify(|last| *last = (*last).max(now))
            .or_insert(now);
    }

    pub fn expired(&self, now: Instant) -> Vec<(PersonId, BrowserId)> {
        let mut expired = Vec::new();
        self.for_each_expired(now, |person, browser| {
            expired.push((person.clone(), browser.clone()))
        });
        expired
    }

    /// Keep a fresh touch from racing the sign-out. Acquire the hub lock only inside this callback.
    pub(crate) fn for_each_expired(
        &self,
        now: Instant,
        mut close: impl FnMut(&PersonId, &BrowserId),
    ) {
        let mut leases = self
            .last_touch
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        leases.retain(|(person, browser), last| {
            if now.saturating_duration_since(*last) > Duration::from_secs(300) {
                close(person, browser);
                false
            } else {
                true
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holds_lease_lock_during_expiry_callback() {
        let leases = IdentityLeases::default();
        let now = Instant::now();
        leases.touch(
            &PersonId("ada".into()),
            &BrowserId::parse(&"1".repeat(32)).unwrap(),
            now,
        );
        let mut calls = 0;
        leases.for_each_expired(now + Duration::from_secs(301), |_, _| {
            assert!(matches!(
                leases.last_touch.try_lock(),
                Err(std::sync::TryLockError::WouldBlock)
            ));
            calls += 1;
        });
        assert_eq!(calls, 1);
    }

    #[test]
    fn test_expiry_per_person_and_browser() {
        let ada = PersonId("ada".into());
        let bo = PersonId("bo".into());
        let a = BrowserId::parse(&"1".repeat(32)).unwrap();
        let b = BrowserId::parse(&"2".repeat(32)).unwrap();
        let t = Instant::now();
        let leases = IdentityLeases::default();
        leases.touch(&ada, &a, t);
        leases.touch(&ada, &b, t);
        leases.touch(&ada, &b, t + Duration::from_secs(1));
        leases.touch(&ada, &b, t);
        leases.touch(&bo, &a, t + Duration::from_secs(2));
        assert!(leases.expired(t + Duration::from_secs(300)).is_empty());
        assert_eq!(
            leases.expired(t + Duration::from_secs(301)),
            [(ada.clone(), a.clone())]
        );
        assert_eq!(leases.expired(t + Duration::from_secs(302)), [(ada, b)]);
        assert_eq!(leases.expired(t + Duration::from_secs(303)), [(bo, a)]);
        assert!(leases.expired(t + Duration::from_secs(304)).is_empty());
    }
}
