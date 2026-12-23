use super::*;
use crate::quota::model::{QuotaWindow, WindowKind};
use crate::units::queue::{AttemptEnd, AttemptRecord, UnitState};

fn pv(count: usize, limit: Option<usize>, pressed: bool, used: Option<f64>) -> ProviderView {
    ProviderView {
        lane_available: true,
        count,
        ceiling: None,
        limit,
        under_pressure: pressed,
        used_percent: used,
    }
}
fn view(claude: ProviderView, codex: ProviderView, agy: ProviderView) -> PlaceView {
    PlaceView { claude, codex, agy }
}
fn input(lane: Lane, licensed: &Implementers) -> PlaceInput<'_> {
    PlaceInput {
        kind: UnitKind::Implement,
        lane,
        mechanical: false,
        first_attempt: true,
        licensed,
    }
}
fn stays(lane: Lane) -> Placement {
    Placement::Admit { lane, shift: None }
}
fn shifted(lane: Lane, reason: ShiftReason) -> Placement {
    Placement::Admit {
        lane,
        shift: Some(reason),
    }
}
fn waits() -> Placement {
    Placement::Wait(Some(WaitReason::WorkingLimit))
}
fn free() -> ProviderView {
    pv(0, None, false, Some(10.0))
}
fn room() -> ProviderView {
    pv(0, Some(6), false, Some(10.0))
}
fn full() -> ProviderView {
    pv(6, Some(6), false, Some(10.0))
}
fn at(used: f64) -> ProviderView {
    pv(0, None, false, Some(used))
}
fn down(mut view: ProviderView) -> ProviderView {
    view.lane_available = false;
    view
}
fn only(provider: Implementer) -> Implementers {
    Implementers::new(vec![provider])
}
fn all() -> Implementers {
    Implementers::new(vec![
        Implementer::Claude,
        Implementer::Codex,
        Implementer::Agy,
    ])
}

#[test]
fn twelve_entries_of_one_provider_are_admitted_in_one_pass() {
    let licensed = only(Implementer::Claude);
    let mut v = view(free(), free(), free());
    for _ in 0..12 {
        assert_eq!(
            place(&input(Lane::Sonnet, &licensed), &v),
            stays(Lane::Sonnet)
        );
        v.claude.count += 1;
    }
    assert_eq!(v.claude.count, 12);
}

#[test]
fn no_bound_keeps_every_entry_on_its_own_provider() {
    let licensed = all();
    let v = view(at(60.0), at(0.0), free());
    assert_eq!(
        place(&input(Lane::Haiku, &licensed), &v),
        stays(Lane::Haiku)
    );
}

#[test]
fn a_leading_signal_shifts_to_a_provider_with_headroom() {
    let licensed = all();
    let v = view(pv(3, None, true, Some(80.0)), at(5.0), free());
    for (own, entered) in [
        (Lane::Haiku, Lane::CodexTerra),
        (Lane::Sonnet, Lane::CodexSol),
    ] {
        assert_eq!(
            place(&input(own, &licensed), &v),
            shifted(entered, ShiftReason::LeadingSignal)
        );
    }
}

#[test]
fn a_pressed_provider_alone_still_admits() {
    let licensed = only(Implementer::Codex);
    let v = view(free(), pv(40, None, true, Some(90.0)), free());
    assert_eq!(
        place(&input(Lane::CodexTerra, &licensed), &v),
        stays(Lane::CodexTerra)
    );
}

#[test]
fn a_pressed_provider_admits_when_every_other_is_pressed() {
    let licensed = all();
    let pressed = || pv(1, None, true, Some(80.0));
    let v = view(pressed(), pressed(), pressed());
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        stays(Lane::Sonnet)
    );
}

#[test]
fn a_pressed_other_provider_is_not_entered() {
    let licensed = all();
    let v = view(full(), pv(0, None, true, Some(80.0)), at(50.0));
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
}

fn view_of(reading: Option<&ProviderQuota>, now: i64, threshold: f64) -> ProviderView {
    let state = ProviderAdmission::default();
    provider_view(reading, now, threshold, true, 0, &state)
}

#[test]
fn provider_view_reads_the_leading_signal_at_the_users_threshold() {
    let now = 1_000_000;
    let mut reading = ProviderQuota {
        observed_at: now,
        windows: vec![QuotaWindow {
            kind: WindowKind::SevenDay,
            used_percent: 80.0,
            resets_at: None,
        }],
        plan: None,
        error: None,
    };
    assert!(view_of(Some(&reading), now, 75.0).under_pressure);
    assert!(!view_of(Some(&reading), now, 85.0).under_pressure);
    assert_eq!(view_of(Some(&reading), now, 75.0).used_percent, Some(80.0));
    reading.windows[0].resets_at = Some(now + 600);
    assert!(!view_of(Some(&reading), now, 75.0).under_pressure);
    reading.windows[0].resets_at = None;
    reading.observed_at = now - 900;
    assert!(!view_of(Some(&reading), now, 75.0).under_pressure);
    assert_eq!(view_of(Some(&reading), now, 75.0).used_percent, None);
    reading.observed_at = now;
    reading.error = Some("failed".into());
    assert!(!view_of(Some(&reading), now, 75.0).under_pressure);
    assert_eq!(view_of(Some(&reading), now, 75.0).used_percent, None);
    assert!(!view_of(None, now, 75.0).under_pressure);
    assert_eq!(view_of(None, now, 75.0).used_percent, None);
}

#[test]
fn one_provider_stage_waits_when_its_provider_is_full() {
    let licensed = only(Implementer::Claude);
    let v = view(full(), room(), room());
    assert_eq!(place(&input(Lane::Sonnet, &licensed), &v), waits());
}

#[test]
fn a_ceiling_wait_names_the_ceiling() {
    let licensed = only(Implementer::Claude);
    let mut v = view(pv(4, Some(2), false, Some(10.0)), room(), room());
    v.claude.ceiling = Some(4);
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        Placement::Wait(Some(WaitReason::Ceiling))
    );
    v.claude.ceiling = Some(8);
    assert_eq!(place(&input(Lane::Sonnet, &licensed), &v), waits());
}

#[test]
fn an_unlicensed_provider_is_never_entered() {
    let licensed = only(Implementer::Codex);
    let v = view(at(0.0), full(), at(0.0));
    assert_eq!(place(&input(Lane::CodexTerra, &licensed), &v), waits());
}

#[test]
fn a_full_provider_moves_the_entry_to_the_lowest_used_percent() {
    let licensed = all();
    let v = view(full(), at(30.0), at(10.0));
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
}

#[test]
fn own_provider_with_room_wins_over_a_lower_used_percent() {
    let licensed = all();
    let v = view(at(90.0), at(0.0), free());
    assert_eq!(
        place(&input(Lane::Haiku, &licensed), &v),
        stays(Lane::Haiku)
    );
}

#[test]
fn equal_used_percent_goes_to_the_lower_count() {
    let licensed = all();
    let v = view(
        full(),
        pv(3, None, false, Some(20.0)),
        pv(1, None, false, Some(20.0)),
    );
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
}

#[test]
fn a_full_tie_follows_claude_codex_agy() {
    let licensed = all();
    let expected = shifted(Lane::Haiku, ShiftReason::NoRoom);
    let v = view(free(), full(), free());
    assert_eq!(place(&input(Lane::CodexTerra, &licensed), &v), expected);
    let v = view(free(), free(), full());
    assert_eq!(place(&input(Lane::AgyHelium, &licensed), &v), expected);
}

#[test]
fn listed_order_means_nothing() {
    use Implementer::{Agy, Claude, Codex};
    let v = view(full(), at(30.0), at(10.0));
    for order in [
        [Agy, Codex, Claude],
        [Codex, Claude, Agy],
        [Claude, Codex, Agy],
    ] {
        let licensed = Implementers::new(order.to_vec());
        assert_eq!(
            place(&input(Lane::Sonnet, &licensed), &v),
            shifted(Lane::AgyNeon, ShiftReason::NoRoom)
        );
    }
}

#[test]
fn a_count_above_the_bound_has_no_room() {
    let licensed = only(Implementer::Claude);
    let over = pv(5, Some(3), false, None);
    assert!(!over.has_room());
    let v = view(over, free(), free());
    assert_eq!(place(&input(Lane::Sonnet, &licensed), &v), waits());
    assert!(pv(500, None, false, None).has_room());
}

#[test]
fn an_unavailable_lane_is_never_entered() {
    let licensed = all();
    let mut v = view(full(), down(at(0.0)), at(50.0));
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
    v.agy.lane_available = false;
    assert_eq!(place(&input(Lane::Sonnet, &licensed), &v), waits());
    v.claude = free();
    assert_eq!(
        place(&input(Lane::CodexTerra, &licensed), &v),
        shifted(Lane::Haiku, ShiftReason::LaneUnavailable)
    );
}

#[test]
fn an_unavailable_lane_with_no_other_provider_runs_on_claude() {
    let codex = only(Implementer::Codex);
    let mut v = view(free(), down(free()), down(free()));
    for (own, first_attempt, entered) in [
        (Lane::CodexTerra, true, Lane::Haiku),
        (Lane::CodexSol, true, Lane::Sonnet),
        (Lane::CodexSol, false, Lane::Sonnet),
    ] {
        let mut e = input(own, &codex);
        e.first_attempt = first_attempt;
        assert_eq!(
            place(&e, &v),
            shifted(entered, ShiftReason::LaneUnavailable)
        );
    }
    let agy = only(Implementer::Agy);
    assert_eq!(
        place(&input(Lane::AgyHelium, &agy), &v),
        shifted(Lane::Haiku, ShiftReason::LaneUnavailable)
    );
    v.claude = full();
    assert_eq!(place(&input(Lane::CodexTerra, &codex), &v), waits());
}

#[test]
fn a_provider_without_a_fresh_reading_sorts_after_every_reading() {
    let licensed = all();
    let v = view(full(), pv(0, None, false, None), at(95.0));
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
}

#[test]
fn no_reading_does_not_hold_the_own_provider() {
    let licensed = all();
    let v = view(free(), pv(0, None, false, None), free());
    assert_eq!(
        place(&input(Lane::CodexTerra, &licensed), &v),
        stays(Lane::CodexTerra)
    );
}

/// A stage whose only other provider is Codex, with Claude as given.
fn entering_codex(lane: Lane, mechanical: bool, claude: ProviderView) -> Placement {
    let licensed = Implementers::new(vec![Implementer::Claude, Implementer::Codex]);
    let mut e = input(lane, &licensed);
    e.mechanical = mechanical;
    place(&e, &view(claude, free(), free()))
}

#[test]
fn a_floor_entry_enters_codex_at_terra() {
    assert_eq!(
        entering_codex(Lane::Haiku, false, full()),
        shifted(Lane::CodexTerra, ShiftReason::NoRoom)
    );
}

#[test]
fn a_mechanical_floor_entry_enters_codex_at_luna() {
    assert_eq!(
        entering_codex(Lane::Haiku, true, full()),
        shifted(Lane::CodexLuna, ShiftReason::NoRoom)
    );
}

#[test]
fn a_top_entry_enters_codex_at_sol() {
    for mechanical in [false, true] {
        assert_eq!(
            entering_codex(Lane::Opus, mechanical, full()),
            shifted(Lane::CodexSol, ShiftReason::NoRoom)
        );
    }
    assert_eq!(
        entering_codex(Lane::Opus, false, pv(0, None, true, Some(80.0))),
        shifted(Lane::CodexSol, ShiftReason::LeadingSignal)
    );
}

#[test]
fn a_middle_entry_enters_agy_at_neon() {
    let licensed = Implementers::new(vec![Implementer::Claude, Implementer::Agy]);
    let v = view(full(), free(), free());
    assert_eq!(
        place(&input(Lane::Sonnet, &licensed), &v),
        shifted(Lane::AgyNeon, ShiftReason::NoRoom)
    );
}

#[test]
fn an_own_astra_lane_is_kept() {
    let licensed = all();
    let v = view(free(), free(), free());
    for lane in [Lane::CodexAstra, Lane::CodexLuna] {
        assert_eq!(place(&input(lane, &licensed), &v), stays(lane));
    }
}

#[test]
fn review_fix_and_lead_entries_stay_on_claude() {
    let licensed = all();
    let mut e = input(Lane::Sonnet, &licensed);
    for kind in [UnitKind::Review, UnitKind::Fix, UnitKind::Lead] {
        e.kind = kind;
        assert_eq!(place(&e, &view(full(), free(), free())), waits());
        let pressed = pv(0, None, true, Some(80.0));
        assert_eq!(
            place(&e, &view(pressed, free(), free())),
            stays(Lane::Sonnet)
        );
    }
}

#[test]
fn a_claude_only_kind_off_claude_waits() {
    let licensed = all();
    let mut e = input(Lane::CodexTerra, &licensed);
    e.kind = UnitKind::Fix;
    assert_eq!(
        place(&e, &view(free(), free(), free())),
        Placement::Wait(None)
    );
}

#[test]
fn a_later_attempt_never_leaves_its_provider() {
    let licensed = all();
    let mut e = input(Lane::Sonnet, &licensed);
    e.first_attempt = false;
    let mut v = view(pv(1, None, true, Some(90.0)), free(), free());
    assert_eq!(place(&e, &v), stays(Lane::Sonnet));
    v.claude = full();
    assert_eq!(place(&e, &v), waits());
    e.lane = Lane::CodexSol;
    v = view(free(), full(), free());
    assert_eq!(place(&e, &v), waits());
    v.codex = pv(1, None, true, Some(90.0));
    assert_eq!(place(&e, &v), stays(Lane::CodexSol));
}

fn entry(lane: Lane, attempts: Vec<AttemptRecord>) -> QueueEntry {
    QueueEntry {
        id: "u1".to_owned(),
        kind: UnitKind::Implement,
        lane,
        agent_type: None,
        model: None,
        effort: None,
        brief: "briefs/u1.md".to_owned(),
        plan_brief: "briefs/u1.md".to_owned(),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: true,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts,
    }
}

#[test]
fn from_entry_marks_a_first_attempt() {
    let licensed = all();
    let fresh = entry(Lane::Sonnet, Vec::new());
    let expected = PlaceInput {
        kind: UnitKind::Implement,
        lane: Lane::Sonnet,
        mechanical: true,
        first_attempt: true,
        licensed: &licensed,
    };
    assert_eq!(PlaceInput::from_entry(&fresh, &licensed), expected);
    for end in [AttemptEnd::OwnFailure, AttemptEnd::Throttled] {
        let record = AttemptRecord {
            attempt: 1,
            lane: "sonnet".to_owned(),
            started_at: None,
            ended_at: Default::default(),
            end,
            evidence: None,
        };
        let tried = entry(Lane::Sonnet, vec![record]);
        assert!(!PlaceInput::from_entry(&tried, &licensed).first_attempt);
    }
}

#[test]
fn reading_of_picks_the_provider_reading() {
    let reading = |observed_at| ProviderQuota {
        observed_at,
        windows: vec![],
        plan: None,
        error: None,
    };
    let snapshot = QuotaSnapshot {
        claude: Some(reading(1)),
        codex: Some(reading(2)),
        agy: Some(reading(3)),
    };
    for (provider, expected) in [
        (Implementer::Claude, 1),
        (Implementer::Codex, 2),
        (Implementer::Agy, 3),
    ] {
        assert_eq!(
            reading_of(&snapshot, provider).unwrap().observed_at,
            expected
        );
    }
}
