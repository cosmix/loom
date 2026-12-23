//! Contracts of stage admission: the working limit of a provider, from the
//! lagging signals, clean ends, ceilings and clock values of daemon ticks.

use super::*;
use crate::quota::{ProviderQuota, QuotaWindow, WindowKind};
use crate::units::place::provider_view;
use crate::units::throttle::ThrottleSource;
use crate::units::waits::WaitReason;
use chrono::TimeZone;

const ALL: [Implementer; 3] = [Implementer::Claude, Implementer::Codex, Implementer::Agy];
const BASE_SECS: i64 = 1_800_000_000;

/// The fake clock: `secs` seconds after a fixed base.
fn t(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(BASE_SECS + secs, 0).unwrap()
}

fn no_ceilings() -> AdmissionState {
    AdmissionState::with_ceilings(&Ceilings::default())
}

/// A tick at `now` that saw `count` workers of every provider and nothing else.
fn tick(now: i64, count: usize) -> TickFacts {
    let provider = ProviderTick {
        count,
        ..ProviderTick::default()
    };
    TickFacts {
        now: t(now),
        ceilings: Ceilings::default(),
        throttles: Vec::new(),
        claude: provider.clone(),
        codex: provider.clone(),
        agy: provider,
    }
}

/// A tick at `now` whose only signal is one of `provider` at `at`.
fn signalled(now: i64, count: usize, provider: Implementer, at: i64) -> TickFacts {
    let mut facts = tick(now, count);
    facts.throttles.push(ThrottleSignal {
        provider,
        at: t(at),
        source: ThrottleSource::CodexError,
    });
    facts
}

/// A tick at `now` with one clean end of `provider`, started at `started`, and a waiter.
fn clean_end(now: i64, provider: Implementer, started: i64) -> TickFacts {
    let mut facts = tick(now, 2);
    let ended = facts.of_mut(provider);
    ended.ended_starts.push(Some(t(started)));
    ended.waiting_for_room = true;
    facts
}

/// The standing limit and the count it was cut from.
fn cut(state: &AdmissionState, provider: Implementer) -> (Option<usize>, Option<usize>) {
    let provider = state.of(provider);
    (provider.limit, provider.cut_from)
}

#[test]
fn a_restart_applies_no_signal_twice() {
    let facts = signalled(10, 8, Implementer::Claude, 10);
    let first = apply_tick(&no_ceilings(), &facts);
    assert_eq!(cut(&first, Implementer::Claude), (Some(4), Some(8)));
    assert_eq!(first.claude.last_throttle_at, Some(t(10)));

    assert_eq!(
        apply_tick(&first, &facts),
        first,
        "the same rows read again"
    );

    let older = signalled(10, 8, Implementer::Claude, 5);
    assert_eq!(apply_tick(&first, &older), first, "an older signal");
}

#[test]
fn throttle_lowers_only_its_provider() {
    for provider in ALL {
        let before = no_ceilings();
        let after = apply_tick(&before, &signalled(10, 8, provider, 10));
        assert_eq!(after.of(provider).limit, Some(4), "{provider:?}");
        for other in ALL.into_iter().filter(|other| *other != provider) {
            assert_eq!(
                after.of(other),
                before.of(other),
                "a signal of {provider:?} changed {other:?}"
            );
        }
    }
}

/// A Claude reading at `used_percent`, observed at the clock's base, resetting in two hours.
fn reading(used_percent: f64) -> ProviderQuota {
    ProviderQuota {
        observed_at: BASE_SECS,
        windows: vec![QuotaWindow {
            kind: WindowKind::FiveHour,
            used_percent,
            resets_at: Some(BASE_SECS + 7200),
        }],
        plan: None,
        error: None,
    }
}

/// What holds Claude at `count` workers while its quota reads `used_percent`.
fn claude_blocked_by(
    state: &AdmissionState,
    used_percent: f64,
    count: usize,
) -> Option<WaitReason> {
    let quota = reading(used_percent);
    let view = provider_view(Some(&quota), BASE_SECS, 75.0, true, count, &state.claude);
    assert_eq!(view.under_pressure, used_percent >= 75.0, "{used_percent}%");
    view.blocked_by()
}

#[test]
fn limit_recovers_to_no_bound() {
    let claude = Implementer::Claude;
    for used_percent in [90.0, 20.0] {
        let limited = apply_tick(&no_ceilings(), &signalled(0, 4, claude, 0));
        assert_eq!(cut(&limited, claude), (Some(2), Some(4)));
        assert_eq!(
            claude_blocked_by(&limited, used_percent, 2),
            Some(WaitReason::WorkingLimit)
        );

        let risen = apply_tick(&limited, &clean_end(10, claude, 1));
        assert_eq!(cut(&risen, claude), (Some(3), Some(4)));
        let free = apply_tick(&risen, &clean_end(20, claude, 2));
        assert_eq!(cut(&free, claude), (None, None));
        assert_eq!(free.claude.bound(), None);
        assert_eq!(claude_blocked_by(&free, used_percent, 100), None);
    }

    // The error lines of one overload episode are one cut.
    let limited = apply_tick(&no_ceilings(), &signalled(0, 4, claude, 0));
    let mut expected = limited.clone();
    for at in [30, 59] {
        let held = apply_tick(&expected, &signalled(at, 4, claude, at));
        expected.claude.last_throttle_at = Some(t(at));
        assert_eq!(held, expected, "a signal at {at} s, inside the hold");
    }
}

/// `provider` cut to one from twelve at the clock's base under a ceiling of three.
fn cut_under_a_ceiling(provider: Implementer) -> AdmissionState {
    let mut state = AdmissionState::default();
    *state.of_mut(provider) = ProviderAdmission {
        ceiling: Some(3),
        limit: Some(1),
        cut_from: Some(12),
        last_throttle_at: Some(t(0)),
        grown_at: None,
    };
    state
}

fn every_ceiling(ceiling: usize) -> Ceilings {
    Ceilings {
        claude: Some(ceiling),
        codex: Some(ceiling),
        agy: Some(ceiling),
    }
}

#[test]
fn ceiling_caps_the_limit() {
    for provider in ALL {
        let mut state = cut_under_a_ceiling(provider);
        for second in 1..=20 {
            // Every clock value is inside the first hold period: only clean ends raise the limit.
            let mut facts = clean_end(second + 5, provider, second);
            facts.ceilings = every_ceiling(3);
            state = apply_tick(&state, &facts);
            let now = state.of(provider);
            assert!(now.bound().is_some_and(|bound| bound <= 3), "{now:?}");
            assert!(now.limit.is_none_or(|limit| limit <= 3), "{now:?}");
            if second == 1 {
                assert_eq!(cut(&state, provider), (Some(2), Some(12)));
            }
        }
        assert_eq!(cut(&state, provider), (None, None), "{provider:?}");
        assert_eq!(state.of(provider).bound(), Some(3), "{provider:?}");

        let lowered = apply_ceilings(&no_ceilings(), &every_ceiling(2));
        assert_eq!(lowered.of(provider).bound(), Some(2), "{provider:?}");

        let zero = apply_ceilings(&lowered, &every_ceiling(0));
        assert_eq!(zero.of(provider).ceiling, None, "{provider:?}");
        assert_eq!(zero.of(provider).bound(), None, "{provider:?}");
        let fresh = AdmissionState::with_ceilings(&every_ceiling(0));
        assert_eq!(fresh.of(provider).bound(), None, "{provider:?}");
    }
}

/// Claude with twelve workers and signals at 0, 60 and 120 seconds.
fn twelve_cut_to_one() -> AdmissionState {
    let claude = Implementer::Claude;
    let mut state = no_ceilings();
    for (at, limit) in [(0, 6), (60, 3), (120, 1)] {
        state = apply_tick(&state, &signalled(at, 12, claude, at));
        assert_eq!(cut(&state, claude), (Some(limit), Some(12)), "at {at} s");
    }
    state
}

#[test]
fn a_quiet_provider_recovers_by_time() {
    let mut state = twelve_cut_to_one();
    for now in (125..=400).step_by(5) {
        state = apply_tick(&state, &tick(now, 12));
        let limit = match now {
            ..180 => Some(1),
            180..240 => Some(2),
            240..300 => Some(4),
            300..360 => Some(8),
            _ => None,
        };
        assert_eq!(state.claude.limit, limit, "at {now} s");
        assert_eq!(state.claude.bound(), limit, "at {now} s");
    }
    assert_eq!(state.claude.cut_from, None);

    let mut state = twelve_cut_to_one();
    for now in (125..=210).step_by(5) {
        let facts = if now == 150 {
            signalled(now, 12, Implementer::Claude, now)
        } else {
            tick(now, 12)
        };
        state = apply_tick(&state, &facts);
        let limit = if now < 210 { 1 } else { 2 };
        assert_eq!(
            state.claude.limit,
            Some(limit),
            "signal at 150 s, at {now} s"
        );
    }
}
