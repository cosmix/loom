use super::*;

fn assert_row(
    lane: Lane,
    starts: Starts,
    effort: &str,
    place: Place,
    position: u8,
    up: Option<Lane>,
) {
    let row = spec(lane);
    assert_eq!(row.starts, starts);
    assert_eq!(row.effort, effort);
    assert_eq!(row.place, place);
    assert_eq!(rung(lane), position);
    assert_eq!(rung_up(lane), up);
}

fn agent(agent_type: &'static str, model: &'static str) -> Starts {
    Starts::Agent { agent_type, model }
}

fn model(id: &'static str) -> Starts {
    Starts::Model { id }
}

#[test]
fn lane_haiku_row() {
    let starts = agent("loom-software-developer", "haiku");
    let up = Some(Lane::Sonnet);
    assert_row(Lane::Haiku, starts, "high", Place::Floor, 0, up);
}

#[test]
fn lane_sonnet_row() {
    let starts = agent("loom-software-engineer", "sonnet");
    let up = Some(Lane::Opus);
    assert_row(Lane::Sonnet, starts, "medium", Place::Middle, 1, up);
}

#[test]
fn lane_opus_row() {
    let starts = agent("loom-senior-software-engineer", "opus");
    assert_row(Lane::Opus, starts, "medium", Place::Top, 2, None);
}

#[test]
fn lane_codex_luna_row() {
    let starts = model(CODEX_IMPLEMENTER_MODEL_LUNA);
    let up = Some(Lane::CodexTerra);
    assert_row(Lane::CodexLuna, starts, "medium", Place::Floor, 0, up);
}

#[test]
fn lane_codex_terra_row() {
    let starts = model(CODEX_IMPLEMENTER_MODEL_TERRA);
    let up = Some(Lane::CodexSol);
    assert_row(Lane::CodexTerra, starts, "high", Place::Floor, 1, up);
}

#[test]
fn lane_codex_sol_row() {
    let starts = model(CODEX_IMPLEMENTER_MODEL_SOL);
    let up = Some(Lane::CodexAstra);
    assert_row(Lane::CodexSol, starts, "high", Place::Middle, 2, up);
}

#[test]
fn lane_codex_astra_row() {
    let starts = model(CODEX_IMPLEMENTER_MODEL_ASTRA);
    assert_row(Lane::CodexAstra, starts, "high", Place::Top, 3, None);
}

#[test]
fn lane_agy_helium_row() {
    let starts = model(AGY_MODEL_HELIUM);
    let up = Some(Lane::AgyNeon);
    assert_row(Lane::AgyHelium, starts, "high", Place::Floor, 0, up);
}

#[test]
fn lane_agy_neon_row() {
    let starts = model(AGY_MODEL_NEON);
    let up = Some(Lane::AgyCarbon);
    assert_row(Lane::AgyNeon, starts, "medium", Place::Middle, 1, up);
}

#[test]
fn lane_agy_carbon_row() {
    let starts = model(AGY_MODEL_CARBON);
    assert_row(Lane::AgyCarbon, starts, "high", Place::Top, 2, None);
}

#[test]
fn every_lane_has_one_row_on_its_own_ladder() {
    for lane in Lane::ALL {
        assert_eq!(ROWS.iter().filter(|(row, _)| *row == lane).count(), 1);
        for p in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
            assert_eq!(
                ladder(p).iter().filter(|v| **v == lane).count(),
                usize::from(p == lane.provider())
            );
        }
    }
}

#[test]
fn is_floor_agrees_with_place_floor() {
    for lane in Lane::ALL {
        assert_eq!(lane.is_floor(), spec(lane).place == Place::Floor);
    }
}

/// One lane of each place, with the expected entry lane for each flag.
fn assert_entries(to: Implementer, plain: [Lane; 3], mechanical: [Lane; 3]) {
    let from = [Lane::Haiku, Lane::Sonnet, Lane::Opus];
    for (index, from) in from.into_iter().enumerate() {
        assert_eq!(entry_lane(from, to, false), plain[index], "{from:?}");
        assert_eq!(entry_lane(from, to, true), mechanical[index], "{from:?}");
    }
}

#[test]
fn entry_lane_into_claude() {
    let lanes = [Lane::Haiku, Lane::Sonnet, Lane::Opus];
    assert_entries(Implementer::Claude, lanes, lanes);
}

#[test]
fn entry_lane_into_codex() {
    assert_entries(
        Implementer::Codex,
        [Lane::CodexTerra, Lane::CodexSol, Lane::CodexSol],
        [Lane::CodexLuna, Lane::CodexSol, Lane::CodexSol],
    );
}

#[test]
fn entry_lane_into_agy() {
    let lanes = [Lane::AgyHelium, Lane::AgyNeon, Lane::AgyCarbon];
    assert_entries(Implementer::Agy, lanes, lanes);
}

/// Every `from` lane, target provider and flag, with the lane entered.
fn every_entry() -> impl Iterator<Item = (Lane, bool, Lane)> {
    Lane::ALL.into_iter().flat_map(|from| {
        [Implementer::Claude, Implementer::Codex, Implementer::Agy]
            .into_iter()
            .flat_map(move |to| [false, true].map(|flag| (from, flag, entry_lane(from, to, flag))))
    })
}

#[test]
fn entry_lane_never_gives_codex_astra() {
    for (from, mechanical, entered) in every_entry() {
        assert_ne!(entered, Lane::CodexAstra, "{from:?} {mechanical}");
    }
}

#[test]
fn entry_lane_gives_codex_luna_only_when_mechanical() {
    for (from, mechanical, entered) in every_entry() {
        assert!(mechanical || entered != Lane::CodexLuna, "{from:?}");
    }
    for from in Lane::ALL {
        let entered = entry_lane(from, Implementer::Codex, true);
        assert_eq!(entered == Lane::CodexLuna, from.is_floor(), "{from:?}");
    }
}

#[test]
fn effort_is_lowered_only_on_the_three_floor_lanes() {
    for lane in Lane::ALL {
        assert_eq!(effort(lane, false), spec(lane).effort, "{lane:?}");
        let lowered = matches!(lane, Lane::Haiku | Lane::CodexTerra | Lane::AgyHelium);
        let expected = if lowered { "medium" } else { spec(lane).effort };
        assert_eq!(effort(lane, true), expected, "{lane:?}");
    }
}

#[test]
fn effort_is_never_xhigh() {
    for lane in Lane::ALL {
        for mechanical in [false, true] {
            assert_ne!(effort(lane, mechanical), "xhigh", "{lane:?}");
        }
    }
}
