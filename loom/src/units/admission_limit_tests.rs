use super::*;
use crate::units::throttle::ThrottleSource;
use chrono::TimeZone;

const ALL: [Implementer; 3] = [Implementer::Claude, Implementer::Codex, Implementer::Agy];
fn t(secs: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(1_800_000_000 + secs, 0).unwrap()
}
fn cut(limit: usize, cut_from: usize, at: DateTime<Utc>) -> ProviderAdmission {
    ProviderAdmission {
        limit: Some(limit),
        cut_from: Some(cut_from),
        last_throttle_at: Some(at),
        ..Default::default()
    }
}
fn signal(provider: Implementer, secs: i64) -> ThrottleSignal {
    ThrottleSignal {
        provider,
        at: t(secs),
        source: ThrottleSource::CodexError,
    }
}
fn facts(count: usize) -> TickFacts {
    let tick = ProviderTick {
        count,
        ..Default::default()
    };
    TickFacts {
        now: t(3),
        ceilings: Ceilings::default(),
        throttles: vec![],
        claude: tick.clone(),
        codex: tick.clone(),
        agy: tick,
    }
}
#[test]
fn no_limit_stands_before_a_lagging_signal() {
    let mut state = AdmissionState::with_ceilings(&Ceilings::default());
    let mut f = facts(12);
    for p in ALL {
        f.of_mut(p).ended_starts.push(Some(t(1)));
        f.of_mut(p).waiting_for_room = true;
    }
    for _ in 0..10 {
        state = apply_tick(&state, &f);
    }
    for p in ALL {
        assert_eq!(state.of(p).bound(), None);
    }
}
#[test]
fn a_signal_sets_half_the_count() {
    for (count, limit, from) in [(12, 6, 12), (5, 2, 5), (1, 1, 1), (0, 1, 1)] {
        let s = on_throttle(&ProviderAdmission::default(), count, t(0));
        assert_eq!((s.limit, s.cut_from), (Some(limit), Some(from)));
    }
}
#[test]
fn a_standing_limit_halves_from_itself() {
    let s = on_throttle(&cut(6, 12, t(0)), 9, t(61));
    assert_eq!((s.limit, s.cut_from), (Some(3), Some(12)));
}
#[test]
fn a_restart_applies_no_signal_twice() {
    let mut f = facts(8);
    f.now = t(10);
    f.throttles.push(signal(Implementer::Claude, 10));
    let first = apply_tick(&AdmissionState::default(), &f);
    assert_eq!(first.claude.limit, Some(4));
    assert_eq!(apply_tick(&first, &f), first);
    assert_eq!(on_throttle(&first.claude, 8, t(5)), first.claude);
}
#[test]
fn a_throttle_lowers_only_its_provider_within_one_tick() {
    for provider in ALL {
        let before = AdmissionState::with_ceilings(&Ceilings::default());
        let mut f = facts(8);
        f.throttles.push(signal(provider, 1));
        let after = apply_tick(&before, &f);
        assert_eq!(after.of(provider).limit, Some(4));
        assert_eq!(after.of(provider).last_throttle_at, Some(t(1)));
        for p in ALL {
            if p != provider {
                assert_eq!(after.of(p), before.of(p));
            }
        }
    }
}
#[test]
fn many_signals_in_one_tick_cut_once() {
    let mut f = facts(12);
    f.throttles = vec![
        signal(Implementer::Claude, 3),
        signal(Implementer::Claude, 1),
        signal(Implementer::Claude, 2),
    ];
    let s = apply_tick(&AdmissionState::default(), &f);
    assert_eq!(s.claude.limit, Some(6));
    assert_eq!(s.claude.last_throttle_at, Some(t(3)));
}
#[test]
fn signals_inside_the_hold_cut_nothing() {
    let s = on_throttle(&cut(4, 8, t(0)), 8, t(30));
    let s = on_throttle(&s, 8, t(59));
    assert_eq!(s.limit, Some(4));
    assert_eq!(s.last_throttle_at, Some(t(59)));
    assert_eq!(on_throttle(&s, 8, t(119)).limit, Some(2));
}
#[test]
fn a_clean_end_with_a_waiter_raises_the_limit_by_one() {
    let s = on_clean_end(&cut(3, 12, t(0)), Some(t(5)), true);
    assert_eq!(s.limit, Some(4));
}
#[test]
fn a_clean_end_without_a_waiter_holds_the_limit() {
    let s = cut(3, 12, t(0));
    assert_eq!(on_clean_end(&s, Some(t(5)), false), s);
}
#[test]
fn an_end_that_started_before_the_last_signal_is_not_clean() {
    let s = cut(3, 12, t(0));
    for start in [t(-5), t(0)] {
        assert_eq!(on_clean_end(&s, Some(start), true), s);
    }
}
#[test]
fn an_end_with_no_start_time_is_not_clean() {
    let s = cut(3, 12, t(0));
    assert_eq!(on_clean_end(&s, None, true), s);
}
#[test]
fn the_limit_is_dropped_when_it_reaches_cut_from() {
    let s = on_clean_end(&cut(2, 4, t(0)), Some(t(5)), true);
    assert_eq!(s.limit, Some(3));
    let s = on_clean_end(&s, Some(t(5)), true);
    assert_eq!((s.limit, s.cut_from, s.bound()), (None, None, None));
}
#[test]
fn a_quiet_hold_period_doubles_the_limit() {
    let s = cut(1, 12, t(0));
    assert_eq!(on_quiet_time(&s, t(59)), s);
    let s = on_quiet_time(&s, t(60));
    assert_eq!((s.limit, s.grown_at), (Some(2), Some(t(60))));
    assert_eq!(on_quiet_time(&s, t(119)), s);
    let s = on_quiet_time(&s, t(125));
    assert_eq!((s.limit, s.grown_at), (Some(4), Some(t(120))));
}
#[test]
fn twelve_cut_to_one_recovers_in_four_hold_periods_with_no_end() {
    let mut s = AdmissionState::default();
    let mut f = facts(12);
    for at in [0, 60, 120] {
        f.now = t(at);
        f.throttles = vec![signal(Implementer::Claude, at)];
        s = apply_tick(&s, &f);
    }
    assert_eq!((s.claude.limit, s.claude.cut_from), (Some(1), Some(12)));
    f.throttles.clear();
    for at in (125..=420).step_by(5) {
        f.now = t(at);
        s = apply_tick(&s, &f);
        let expected = match at {
            ..180 => Some(1),
            180..240 => Some(2),
            240..300 => Some(4),
            300..360 => Some(8),
            _ => None,
        };
        assert_eq!(s.claude.bound(), expected, "at {at}");
    }
}
#[test]
fn the_limit_never_passes_the_ceiling() {
    for p in ALL {
        let mut s = AdmissionState::default();
        *s.of_mut(p) = cut(1, 12, t(0));
        let mut f = facts(8);
        f.now = t(5);
        match p {
            Implementer::Claude => f.ceilings.claude = Some(3),
            Implementer::Codex => f.ceilings.codex = Some(3),
            Implementer::Agy => f.ceilings.agy = Some(3),
        }
        f.of_mut(p).waiting_for_room = true;
        f.of_mut(p).ended_starts = vec![Some(t(1)); 3];
        for _ in 0..20 {
            s = apply_tick(&s, &f);
            assert!(s.of(p).limit.is_none_or(|limit| limit <= 3));
            assert!(s.of(p).bound().is_some_and(|bound| bound <= 3));
        }
        assert_eq!((s.of(p).limit, s.of(p).cut_from), (None, None));
    }
}
#[test]
fn a_lowered_ceiling_applies_at_once() {
    let mut f = facts(8);
    f.ceilings.codex = Some(2);
    let s = apply_tick(&AdmissionState::default(), &f);
    assert_eq!(s.codex.bound(), Some(2));
    assert_eq!(apply_ceiling(&cut(4, 12, t(0)), Some(3)).limit, Some(3));
}
#[test]
fn a_ceiling_of_zero_is_no_ceiling() {
    let s = apply_ceiling(&ProviderAdmission::default(), Some(0));
    assert_eq!((s.ceiling, s.bound()), (None, None));
}
#[test]
fn a_signal_restarts_the_quiet_period() {
    let s = on_throttle(&cut(2, 12, t(0)), 8, t(50));
    assert_eq!(on_quiet_time(&s, t(100)).limit, Some(2));
    assert_eq!(on_quiet_time(&s, t(110)).limit, Some(4));
}
#[test]
fn doubling_respects_the_ceiling_and_one_jump_covers_a_long_gap() {
    let state = AdmissionState {
        claude: cut(1, 12, t(0)),
        ..Default::default()
    };
    let mut f = facts(8);
    f.now = t(600);
    let free = apply_tick(&state, &f);
    assert_eq!(free.claude.bound(), None);
    f.ceilings.claude = Some(3);
    let capped = apply_tick(&state, &f);
    assert_eq!(
        (capped.claude.bound(), capped.claude.limit),
        (Some(3), None)
    );
}

#[test]
fn a_signal_in_the_same_tick_makes_earlier_starts_unclean() {
    let mut f = facts(8);
    f.now = t(10);
    f.throttles.push(signal(Implementer::Claude, 10));
    f.claude.ended_starts.push(Some(t(5)));
    f.claude.waiting_for_room = true;
    assert_eq!(
        apply_tick(&AdmissionState::default(), &f).claude.limit,
        Some(4)
    );
}

#[test]
fn apply_ceilings_touches_every_provider() {
    let ceilings = Ceilings {
        claude: Some(1),
        codex: Some(2),
        agy: Some(3),
    };
    let s = apply_ceilings(&AdmissionState::default(), &ceilings);
    for p in ALL {
        assert_eq!(s.of(p).ceiling, ceilings.of(p));
    }
}

#[test]
fn a_tick_with_no_facts_changes_nothing() {
    let mut s = AdmissionState {
        claude: cut(2, 6, t(0)),
        ..Default::default()
    };
    s.agy.ceiling = Some(5);
    let mut f = facts(0);
    f.now = t(59);
    f.ceilings.agy = Some(5);
    assert_eq!(apply_tick(&s, &f), s);
}

#[test]
fn without_a_ceiling_the_limit_recovers_to_no_bound() {
    let mut s = AdmissionState {
        claude: cut(1, 12, t(0)),
        ..Default::default()
    };
    let mut f = facts(8);
    f.now = t(5);
    f.claude.waiting_for_room = true;
    f.claude.ended_starts = vec![Some(t(1)); 3];
    for expected in [Some(4), Some(7), Some(10), None, None] {
        s = apply_tick(&s, &f);
        assert_eq!(s.claude.bound(), expected);
    }
    assert_eq!(s.claude.cut_from, None);
}
