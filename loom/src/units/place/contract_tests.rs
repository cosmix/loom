//! Contracts of stage admission: where one waiting entry starts, or that it waits.

use super::*;
use crate::quota::{QuotaWindow, WindowKind};
use crate::units::queue::{AttemptEnd, AttemptRecord, UnitState};
use chrono::{TimeZone, Utc};
use Implementer::{Agy, Claude, Codex};

const NOW: i64 = 1_800_000_000;
const HOUR: i64 = 3600;
const LATER_KINDS: [UnitKind; 3] = [UnitKind::Review, UnitKind::Fix, UnitKind::Lead];

/// An available provider with no bound, no worker, no reading and no leading signal.
fn free() -> ProviderView {
    ProviderView {
        lane_available: true,
        count: 0,
        ceiling: None,
        limit: None,
        under_pressure: false,
        used_percent: None,
    }
}

fn used(percent: f64) -> ProviderView {
    ProviderView {
        used_percent: Some(percent),
        ..free()
    }
}

/// With room, and showing a leading signal.
fn pressed() -> ProviderView {
    ProviderView {
        under_pressure: true,
        ..used(80.0)
    }
}

/// At a working limit of four.
fn full() -> ProviderView {
    ProviderView {
        count: 4,
        limit: Some(4),
        ..used(10.0)
    }
}

/// With room, but its worker program cannot start.
fn unavailable() -> ProviderView {
    ProviderView {
        lane_available: false,
        ..used(0.0)
    }
}

fn view(claude: ProviderView, codex: ProviderView, agy: ProviderView) -> PlaceView {
    PlaceView { claude, codex, agy }
}

fn licensed(lanes: &[Implementer]) -> Implementers {
    Implementers::new(lanes.to_vec())
}

fn all_three() -> Implementers {
    licensed(&[Claude, Codex, Agy])
}

/// A first implement attempt, not mechanical.
fn unit(lane: Lane, licensed: &Implementers) -> PlaceInput<'_> {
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

/// Place twelve entries of `lane` in one pass, counting each admission as the tick does.
fn admit_twelve(lane: Lane, licensed: &Implementers, view: &mut PlaceView) {
    let before = view.of(lane.provider()).count;
    for ordinal in 1..=12 {
        let placed = place(&unit(lane, licensed), view);
        assert_eq!(placed, stays(lane), "entry {ordinal} on {lane:?}");
        view.of_mut(lane.provider()).count += 1;
    }
    assert_eq!(view.of(lane.provider()).count, before + 12);
}

#[test]
fn no_bound_admits_every_ready_entry() {
    let mut claude_only = view(used(10.0), free(), free());
    admit_twelve(Lane::Sonnet, &licensed(&[Claude]), &mut claude_only);

    let mut mixed = view(used(10.0), free(), free());
    admit_twelve(Lane::CodexTerra, &all_three(), &mut mixed);
    admit_twelve(Lane::AgyHelium, &all_three(), &mut mixed);
}

/// A reading observed `age` seconds before NOW whose window resets `reset` seconds after it.
fn reading(used_percent: f64, age: i64, reset: i64, error: Option<&str>) -> ProviderQuota {
    ProviderQuota {
        observed_at: NOW - age,
        windows: vec![QuotaWindow {
            kind: WindowKind::FiveHour,
            used_percent,
            resets_at: Some(NOW + reset),
        }],
        plan: None,
        error: error.map(str::to_owned),
    }
}

/// The view of an available provider with no bound, at a shift threshold of 75%.
fn seen(quota: &ProviderQuota) -> ProviderView {
    let state = ProviderAdmission::default();
    provider_view(Some(quota), NOW, 75.0, true, 0, &state)
}

#[test]
fn a_leading_signal_shifts_and_never_stalls() {
    let all = all_three();
    let claude_only = licensed(&[Claude]);
    let signal = reading(80.0, 0, 2 * HOUR, None);
    let no_signals = [
        reading(80.0, 0, 1200, None),
        reading(80.0, 900, 2 * HOUR, None),
        reading(80.0, 0, 2 * HOUR, Some("the poll failed")),
    ];
    let seen_beside = |claude: &ProviderQuota| {
        let codex = reading(10.0, 0, 2 * HOUR, None);
        let agy = reading(50.0, 0, 2 * HOUR, None);
        view(seen(claude), seen(&codex), seen(&agy))
    };

    assert_eq!(
        place(&unit(Lane::Sonnet, &all), &seen_beside(&signal)),
        shifted(Lane::CodexSol, ShiftReason::LeadingSignal)
    );
    for quota in &no_signals {
        let placed = place(&unit(Lane::Sonnet, &all), &seen_beside(quota));
        assert_eq!(placed, stays(Lane::Sonnet), "{quota:?}");
    }
    for quota in no_signals.iter().chain([&signal]) {
        let beside = seen_beside(quota);
        let placed = place(&unit(Lane::Sonnet, &claude_only), &beside);
        assert_eq!(placed, stays(Lane::Sonnet), "Claude only, {quota:?}");
        let review = PlaceInput {
            kind: UnitKind::Review,
            ..unit(Lane::Sonnet, &all)
        };
        let placed = place(&review, &beside);
        assert_eq!(placed, stays(Lane::Sonnet), "a review, {quota:?}");
    }
}

#[test]
fn no_room_shifts_to_lowest_used_percent_or_waits() {
    let to_agy = shifted(Lane::AgyNeon, ShiftReason::NoRoom);
    let claude_full = view(full(), used(30.0), used(10.0));
    for order in [
        [Claude, Codex, Agy],
        [Codex, Claude, Agy],
        [Agy, Codex, Claude],
    ] {
        let listed = licensed(&order);
        let placed = place(&unit(Lane::Sonnet, &listed), &claude_full);
        assert_eq!(placed, to_agy, "implementers {order:?}");
    }

    let resets_soon = seen(&reading(95.0, 0, 1200, None));
    assert_eq!(resets_soon.used_percent, Some(95.0));
    assert_eq!(
        place(
            &unit(Lane::Sonnet, &all_three()),
            &view(full(), free(), resets_soon)
        ),
        to_agy,
        "no reading sorts after every reading"
    );

    assert_eq!(
        place(
            &unit(Lane::Sonnet, &licensed(&[Claude, Codex])),
            &claude_full
        ),
        shifted(Lane::CodexSol, ShiftReason::NoRoom),
        "agy is not licensed"
    );
    assert_eq!(
        place(&unit(Lane::Sonnet, &licensed(&[Claude])), &claude_full),
        Placement::Wait(Some(WaitReason::WorkingLimit))
    );
    assert_eq!(
        place(
            &unit(Lane::Sonnet, &all_three()),
            &view(used(60.0), used(30.0), used(10.0))
        ),
        stays(Lane::Sonnet),
        "a lower used percent alone moves nothing"
    );
}

#[test]
fn entering_codex_never_at_astra_luna_only_mechanical() {
    let all = all_three();
    let only_codex = view(full(), used(10.0), full());
    for (lane, mechanical, entered) in [
        (Lane::Haiku, false, Lane::CodexTerra),
        (Lane::Haiku, true, Lane::CodexLuna),
        (Lane::Opus, false, Lane::CodexSol),
        (Lane::Opus, true, Lane::CodexSol),
    ] {
        let input = PlaceInput {
            mechanical,
            ..unit(lane, &all)
        };
        assert_eq!(
            place(&input, &only_codex),
            shifted(entered, ShiftReason::NoRoom),
            "{lane:?}, mechanical: {mechanical}"
        );
    }
}

/// A queue entry on `Lane::CodexSol` with one record per end in `ends`.
fn entry(ends: &[AttemptEnd]) -> QueueEntry {
    let record = |end: &AttemptEnd| AttemptRecord {
        attempt: 1,
        lane: Lane::CodexSol.as_str().to_owned(),
        started_at: None,
        ended_at: Utc.timestamp_opt(NOW, 0).unwrap(),
        end: *end,
        evidence: None,
    };
    QueueEntry {
        id: "orders-api".to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::CodexSol,
        agent_type: None,
        model: None,
        effort: None,
        brief: "docs/briefs/orders-api.md".to_owned(),
        plan_brief: "docs/briefs/orders-api.md".to_owned(),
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
        attempts: ends.iter().map(record).collect(),
    }
}

/// Review, fix and lead entries, first attempt or not.
fn later_kinds_stay_on_claude() {
    let all = all_three();
    for kind in LATER_KINDS {
        for first_attempt in [true, false] {
            let input = PlaceInput {
                kind,
                first_attempt,
                ..unit(Lane::Sonnet, &all)
            };
            assert_eq!(
                place(&input, &view(full(), used(10.0), used(10.0))),
                Placement::Wait(Some(WaitReason::WorkingLimit)),
                "{kind:?} with Claude at its bound"
            );
            assert_eq!(
                place(&input, &view(pressed(), used(10.0), used(10.0))),
                stays(Lane::Sonnet),
                "{kind:?} with Claude pressed"
            );
        }
    }
}

fn from_entry_reads_the_attempts() {
    let all = all_three();
    let first = PlaceInput {
        mechanical: true,
        ..unit(Lane::CodexSol, &all)
    };
    assert_eq!(PlaceInput::from_entry(&entry(&[]), &all), first);
    for end in [
        AttemptEnd::Passed,
        AttemptEnd::OwnFailure,
        AttemptEnd::Throttled,
        AttemptEnd::Lost,
    ] {
        let queued = entry(&[end]);
        let input = PlaceInput::from_entry(&queued, &all);
        assert!(!input.first_attempt, "after an attempt that ended {end:?}");
    }
}

#[test]
fn only_a_first_implement_attempt_leaves_its_provider() {
    later_kinds_stay_on_claude();
    from_entry_reads_the_attempts();

    let all = all_three();
    let again = |lane| PlaceInput {
        first_attempt: false,
        ..unit(lane, &all)
    };
    let waits = Placement::Wait(Some(WaitReason::WorkingLimit));
    let readings = [free(), used(0.0), used(60.0), pressed()];
    for codex in &readings {
        for agy in &readings {
            let beside = |claude| view(claude, codex.clone(), agy.clone());
            let sonnet = again(Lane::Sonnet);
            assert_eq!(place(&sonnet, &beside(pressed())), stays(Lane::Sonnet));
            assert_eq!(place(&sonnet, &beside(full())), waits, "{codex:?} {agy:?}");
        }
    }

    let sol = again(Lane::CodexSol);
    let codex_is = |codex| view(used(10.0), codex, used(10.0));
    assert_eq!(place(&sol, &codex_is(full())), waits);
    assert_eq!(place(&sol, &codex_is(pressed())), stays(Lane::CodexSol));
    assert_eq!(
        place(&sol, &codex_is(unavailable())),
        shifted(Lane::Sonnet, ShiftReason::LaneUnavailable)
    );
}

#[test]
fn an_unavailable_lane_runs_on_claude_at_its_place_class() {
    let codex_only = licensed(&[Codex]);
    let agy_only = licensed(&[Agy]);
    let with_agy = licensed(&[Codex, Agy]);
    let at_ceiling = ProviderView {
        count: 4,
        ceiling: Some(4),
        ..used(10.0)
    };
    let moved = |lane| shifted(lane, ShiftReason::LaneUnavailable);
    for (lane, stage, on_claude) in [
        (Lane::CodexTerra, &codex_only, Lane::Haiku),
        (Lane::CodexSol, &codex_only, Lane::Sonnet),
        (Lane::CodexAstra, &codex_only, Lane::Opus),
        (Lane::AgyHelium, &agy_only, Lane::Haiku),
    ] {
        let input = unit(lane, stage);
        let claude_is = |claude| view(claude, unavailable(), unavailable());
        assert_eq!(place(&input, &claude_is(used(10.0))), moved(on_claude));
        assert_eq!(
            place(&input, &claude_is(full())),
            Placement::Wait(Some(WaitReason::WorkingLimit)),
            "{lane:?}"
        );
        assert_eq!(
            place(&input, &claude_is(at_ceiling.clone())),
            Placement::Wait(Some(WaitReason::Ceiling)),
            "{lane:?}"
        );
    }

    let agy_ready = view(used(0.0), unavailable(), used(60.0));
    for (lane, on_agy) in [
        (Lane::CodexTerra, Lane::AgyHelium),
        (Lane::CodexSol, Lane::AgyNeon),
        (Lane::CodexAstra, Lane::AgyCarbon),
    ] {
        assert_eq!(place(&unit(lane, &with_agy), &agy_ready), moved(on_agy));
    }
}
