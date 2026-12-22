use super::{halve_max, working_counts, WorkingHistory, MAX_HISTORY_LEN, MAX_UNIT};
use crate::tokens::accumulate::{AgentState, StageAgents};
use crate::tokens::flow_build::build_flow;
use crate::tokens::model::{AgentKind, BUCKET_SECS, PLAN_SERIES_LEN};
use crate::tokens::tests_fixture::usage;
use std::collections::BTreeMap;

/// An agent of `kind` that used fresh tokens in each of the `used` buckets.
fn agent(kind: AgentKind, used: &[i64]) -> AgentState {
    let mut agent = AgentState::new(kind, "/t/agent.jsonl");
    for bucket in used {
        agent.buckets.insert(*bucket, usage(0, 10, 0, 0));
    }
    agent
}

/// One stage `alpha` holding `agents` under their list position as key.
fn stages(agents: Vec<AgentState>) -> BTreeMap<String, StageAgents> {
    let keyed = agents
        .into_iter()
        .enumerate()
        .map(|(n, agent)| (format!("agent-{n}"), agent))
        .collect();
    BTreeMap::from([("alpha".to_owned(), keyed)])
}

/// A line of the agent `key` of `alpha` that falls in `bucket`.
fn add_usage(stages: &mut BTreeMap<String, StageAgents>, key: &str, bucket: i64) {
    let agent = stages
        .get_mut("alpha")
        .and_then(|agents| agents.get_mut(key))
        .expect("the fixture agent");
    agent.buckets.insert(bucket, usage(0, 9, 0, 0));
}

fn history_of(stages: &BTreeMap<String, StageAgents>, now_bucket: i64) -> WorkingHistory {
    let mut history = WorkingHistory::default();
    history.record(stages, now_bucket);
    history
}

#[test]
fn an_agent_works_in_the_bucket_it_used_tokens_in_and_the_three_after() {
    let stages = stages(vec![agent(AgentKind::Main, &[100])]);

    let counts = working_counts(&stages, 98, 108);

    assert_eq!(counts.main, [0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
    assert_eq!(counts.subagent, [0; 10]);
    assert_eq!(counts.codex, [0; 10]);
}

#[test]
fn buckets_that_reach_the_same_bucket_count_the_agent_once() {
    let stages = stages(vec![agent(AgentKind::Subagent, &[100, 101, 102, 110])]);

    let counts = working_counts(&stages, 100, 115);

    assert_eq!(
        counts.subagent,
        [1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 0]
    );
}

#[test]
fn kinds_agents_and_stages_are_counted_apart() {
    let mut stages = stages(vec![
        agent(AgentKind::Main, &[10]),
        agent(AgentKind::Subagent, &[10]),
        agent(AgentKind::Subagent, &[11]),
        agent(AgentKind::Codex, &[12]),
    ]);
    stages.insert(
        "beta".to_owned(),
        BTreeMap::from([("main-b".to_owned(), agent(AgentKind::Main, &[10]))]),
    );

    let counts = working_counts(&stages, 10, 16);

    assert_eq!(counts.main, [2, 2, 2, 2, 0, 0]);
    assert_eq!(counts.subagent, [1, 2, 2, 2, 1, 0]);
    assert_eq!(counts.codex, [0, 0, 1, 1, 1, 1]);
}

#[test]
fn cached_reads_alone_do_not_make_an_agent_work() {
    let mut cached = AgentState::new(AgentKind::Main, "/t/agent.jsonl");
    cached.buckets.insert(5, usage(0, 0, 900, 0));
    let stages = stages(vec![cached]);

    assert_eq!(working_counts(&stages, 5, 9).main, [0; 4]);
}

#[test]
fn an_empty_or_inverted_window_has_no_counts() {
    let stages = stages(vec![agent(AgentKind::Main, &[5])]);

    assert!(working_counts(&stages, 9, 9).main.is_empty());
    assert!(working_counts(&stages, 9, 5).codex.is_empty());
}

#[test]
fn the_flow_working_arrays_match_the_series_and_the_active_agents() {
    let now_bucket = 10_000;
    let stages = stages(vec![
        agent(AgentKind::Main, &[now_bucket - 3]),
        agent(AgentKind::Main, &[now_bucket - 4]),
        agent(AgentKind::Subagent, &[now_bucket, now_bucket - 40]),
        agent(AgentKind::Subagent, &[now_bucket - 200]),
        agent(AgentKind::Codex, &[now_bucket - 1]),
    ]);

    for shift in 0..8 {
        let now = (now_bucket + shift) * BUCKET_SECS + 7;
        let flow = build_flow(&stages, now);
        let working = &flow.plan.working;
        assert_eq!(flow.plan.series.len(), PLAN_SERIES_LEN);
        for column in [&working.main, &working.subagent, &working.codex] {
            assert_eq!(column.len(), flow.plan.series.len(), "shift {shift}");
        }
        for (kind, column) in [
            (AgentKind::Main, &working.main),
            (AgentKind::Subagent, &working.subagent),
            (AgentKind::Codex, &working.codex),
        ] {
            let active = flow.stages[0]
                .agents
                .iter()
                .filter(|agent| agent.kind == kind && agent.active)
                .count();
            assert_eq!(
                column.last().copied(),
                Some(active as u32),
                "{kind:?} {shift}"
            );
        }
    }
}

#[test]
fn the_flow_window_starts_with_the_tail_of_an_agent_that_began_before_it() {
    let now_bucket = 10_000;
    let first = now_bucket - (PLAN_SERIES_LEN as i64 - 1);
    let stages = stages(vec![agent(AgentKind::Main, &[first - 3])]);

    let flow = build_flow(&stages, now_bucket * BUCKET_SECS);

    assert_eq!(&flow.plan.working.main[..3], [1, 0, 0]);
}

#[test]
fn history_starts_at_the_first_working_bucket_and_ends_at_the_last() {
    let stages = stages(vec![
        agent(AgentKind::Main, &[200, 201]),
        agent(AgentKind::Codex, &[203]),
    ]);

    let history = history_of(&stages, 300);

    assert_eq!(history.start, 200);
    assert_eq!(history.unit, 1);
    assert_eq!(
        history.counts.main,
        [1, 1, 1, 1, 1, 0, 0],
        "all kinds are as long"
    );
    assert_eq!(history.counts.codex, [0, 0, 0, 1, 1, 1, 1]);
    assert_eq!(history.counts.subagent, [0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn only_buckets_before_the_current_one_are_settled() {
    let stages = stages(vec![agent(AgentKind::Main, &[200])]);

    let history = history_of(&stages, 202);

    assert_eq!(history.counts.main, [1, 1]);
}

#[test]
fn two_passes_in_one_bucket_do_not_double_count() {
    let stages = stages(vec![agent(AgentKind::Main, &[200, 201])]);
    let mut history = history_of(&stages, 205);
    let once = history.clone();

    history.record(&stages, 205);
    history.record(&stages, 205);

    assert_eq!(history, once);
}

#[test]
fn a_line_read_late_raises_a_bucket_already_settled() {
    let mut stages = stages(vec![
        agent(AgentKind::Main, &[200]),
        agent(AgentKind::Main, &[]),
    ]);
    let mut history = history_of(&stages, 210);
    assert_eq!(history.counts.main, [1, 1, 1, 1]);

    add_usage(&mut stages, "agent-1", 201);
    history.record(&stages, 210);

    assert_eq!(history.counts.main, [1, 2, 2, 2, 1]);
}

#[test]
fn repeated_passes_leave_every_value_unchanged() {
    let stages = stages(vec![
        agent(AgentKind::Main, &[200, 201]),
        agent(AgentKind::Codex, &[203]),
    ]);
    let mut history = history_of(&stages, 210);
    let counts = history.counts.clone();

    for now in [210, 211, 230, 300] {
        history.record(&stages, now);
        assert_eq!(history.counts, counts, "pass at {now}");
        assert_eq!(history.start, 200);
    }
}

#[test]
fn an_agent_first_read_at_the_final_scan_reaches_the_closed_history() {
    let mut stages = stages(vec![agent(AgentKind::Main, &[200])]);
    let history = history_of(&stages, 500);
    stages
        .get_mut("alpha")
        .expect("alpha")
        .insert("late".to_owned(), agent(AgentKind::Codex, &[210]));

    let closed = history.closed(&stages, 500);

    assert_eq!(closed.counts.codex[10..14], [1, 1, 1, 1]);
    assert_eq!(closed.counts.codex.iter().sum::<u32>(), 4);
    assert_eq!(closed.counts.main[..5], [1, 1, 1, 1, 0]);
}

#[test]
fn an_agent_closed_into_an_empty_history_starts_it_at_its_first_bucket() {
    let stages = stages(vec![agent(AgentKind::Codex, &[100])]);
    let history = WorkingHistory::default();

    let closed = history.closed(&stages, 500);

    assert_eq!(closed.start, 100);
    assert_eq!(closed.counts.codex, [1, 1, 1, 1]);
}

#[test]
fn a_gap_without_passes_settles_from_the_transcripts_and_zeros_elsewhere() {
    let mut stages = stages(vec![agent(AgentKind::Main, &[200])]);
    let mut history = history_of(&stages, 202);

    add_usage(&mut stages, "agent-0", 230);
    history.record(&stages, 260);

    let mut expected = vec![0; 34];
    expected[..4].fill(1);
    expected[30..].fill(1);
    assert_eq!(history.counts.main, expected);
}

#[test]
fn a_history_without_working_agents_stays_empty_and_unmoved() {
    let history = history_of(&stages(vec![agent(AgentKind::Main, &[])]), 500);

    assert!(history.is_empty());
    assert_eq!(history, WorkingHistory::default());
}

#[test]
fn idle_passes_leave_the_serialized_history_byte_identical() {
    let stages = stages(vec![agent(AgentKind::Main, &[200])]);
    let mut history = history_of(&stages, 210);
    let before = serde_json::to_string(&history).expect("json");

    for now in 211..260 {
        history.record(&stages, now);
    }

    assert_eq!(serde_json::to_string(&history).expect("json"), before);
}

#[test]
fn activity_after_an_idle_stretch_lands_in_its_bucket_with_zeros_between() {
    let mut stages = stages(vec![
        agent(AgentKind::Main, &[200]),
        agent(AgentKind::Main, &[]),
    ]);
    let mut history = history_of(&stages, 210);
    for now in 211..300 {
        history.record(&stages, now);
    }

    add_usage(&mut stages, "agent-1", 300);
    history.record(&stages, 302);

    let mut expected = vec![0; 102];
    expected[..4].fill(1);
    expected[100..].fill(1);
    assert_eq!(history.counts.main, expected);
}

#[test]
fn a_closed_history_keeps_the_two_minute_tail_and_leaves_the_original() {
    let stages = stages(vec![agent(AgentKind::Subagent, &[200, 205])]);
    let history = history_of(&stages, 206);
    assert_eq!(
        history.counts.subagent.len(),
        6,
        "bucket 205's tail is open"
    );

    let closed = history.closed(&stages, 500);

    assert_eq!(closed.counts.subagent, [1, 1, 1, 1, 0, 1, 1, 1, 1]);
    assert_eq!(history.counts.subagent.len(), 6);
}

#[test]
fn a_full_history_doubles_its_unit_and_keeps_the_maximum_of_merged_buckets() {
    let end = 2 * MAX_HISTORY_LEN as i64;
    let steady: Vec<i64> = (0..end).collect();
    let stages = stages(vec![
        agent(AgentKind::Main, &steady),
        agent(AgentKind::Main, &[7]),
        agent(AgentKind::Main, &[7]),
    ]);
    let mut history = WorkingHistory::default();
    history.record(&stages, MAX_HISTORY_LEN as i64);
    history.record(&stages, end);

    assert_eq!(history.unit, 2);
    assert_eq!(history.counts.main.len(), MAX_HISTORY_LEN);
    assert_eq!(history.counts.subagent.len(), MAX_HISTORY_LEN);
    assert_eq!(
        history.counts.main[3], 3,
        "buckets 6 and 7 merge by maximum"
    );
    assert_eq!(history.counts.main[MAX_HISTORY_LEN - 1], 1);
}

/// A history whose elements all hold `1` (main) from bucket 1000, `unit`
/// buckets per element, with `len` elements.
fn planted(unit: i64, len: usize) -> WorkingHistory {
    let mut history = WorkingHistory {
        start: 1000,
        unit,
        counts: Default::default(),
    };
    history.counts.main = vec![1; len];
    history.counts.subagent = vec![0; len];
    history.counts.codex = vec![0; len];
    history.counts.agy = vec![0; len];
    history
}

#[test]
fn an_agent_first_read_late_before_the_start_extends_the_history_backwards() {
    let mut stages = stages(vec![agent(AgentKind::Main, &[1000])]);
    let mut history = history_of(&stages, 1010);
    assert_eq!(history.start, 1000);
    stages
        .get_mut("alpha")
        .expect("alpha")
        .insert("late".to_owned(), agent(AgentKind::Codex, &[950]));

    history.record(&stages, 1010);

    assert_eq!(history.start, 950);
    assert_eq!(history.unit, 1);
    assert_eq!(history.counts.codex[..5], [1, 1, 1, 1, 0]);
    assert_eq!(history.counts.main[..50], [0; 50]);
    assert_eq!(
        history.counts.main[50..54],
        [1, 1, 1, 1],
        "bucket 1000 stays"
    );
    for column in [
        &history.counts.main,
        &history.counts.subagent,
        &history.counts.codex,
    ] {
        assert_eq!(column.len(), 54);
    }
    assert_eq!(history.counts.codex.iter().sum::<u32>(), 4);
}

#[test]
fn a_late_prepend_keeps_old_elements_aligned_when_the_unit_is_above_one() {
    for unit in [2, 4] {
        let stages = stages(vec![agent(AgentKind::Codex, &[950])]);
        let mut history = planted(unit, 3);

        history.record(&stages, 1010);

        assert_eq!(history.unit, unit);
        assert!(history.start <= 950, "unit {unit}");
        assert_eq!((1000 - history.start) % unit, 0, "unit {unit}");
        let old = ((1000 - history.start) / unit) as usize;
        assert_eq!(history.counts.main[old..], [1, 1, 1], "unit {unit}");
        assert_eq!(history.counts.main[..old], vec![0; old][..], "unit {unit}");
        let bucket_950 = ((950 - history.start) / unit) as usize;
        assert_eq!(history.counts.codex[bucket_950], 1, "unit {unit}");
        let bucket_953 = ((953 - history.start) / unit) as usize;
        assert_eq!(history.counts.codex[bucket_953], 1, "unit {unit}");
        assert_eq!(
            history.counts.codex.iter().filter(|c| **c > 0).count(),
            bucket_953 - bucket_950 + 1,
            "unit {unit}"
        );
        assert_eq!(history.counts.codex.len(), history.counts.main.len());
        assert_eq!(history.counts.subagent.len(), history.counts.main.len());
    }
}

#[test]
fn a_prepend_past_the_bound_coarsens_by_maximum_and_stays_within_it() {
    let mut history = planted(1, MAX_HISTORY_LEN - 10);
    history.counts.main[2] = 3;
    let before = history.counts.main.clone();
    let mut merged = before.clone();
    halve_max(&mut merged);

    history.set(900, [0, 0, 2, 0]);

    assert_eq!(history.unit, 2);
    assert_eq!(history.start, 900);
    assert_eq!(history.counts.main.len(), 50 + merged.len());
    assert!(history.counts.main.len() <= MAX_HISTORY_LEN);
    assert_eq!(history.counts.subagent.len(), history.counts.main.len());
    assert_eq!(history.counts.codex.len(), history.counts.main.len());
    assert_eq!(history.counts.main[50..], merged[..]);
    assert_eq!(history.counts.main[51], 3, "bucket 1002 keeps its maximum");
    assert_eq!(history.counts.codex[0], 2);
}

#[test]
fn a_zero_before_the_start_changes_nothing() {
    let mut history = planted(1, 6);
    let before = serde_json::to_string(&history).expect("json");

    history.set(900, [0, 0, 0, 0]);

    assert_eq!(serde_json::to_string(&history).expect("json"), before);
}

#[test]
fn halving_takes_the_maximum_of_each_pair() {
    let mut values = vec![1, 3, 2, 0, 5];

    halve_max(&mut values);

    assert_eq!(values, [3, 2, 5]);
}

#[test]
fn a_planted_history_cannot_divide_by_zero_or_allocate_without_bound() {
    let stages = stages(vec![agent(AgentKind::Main, &[1_000_000])]);
    let mut history = WorkingHistory {
        start: i64::MIN / 2,
        unit: 0,
        counts: Default::default(),
    };
    history.counts.main.push(1);
    history.counts.subagent.push(0);
    history.counts.codex.push(0);

    history.record(&stages, 1_000_010);

    assert!(history.counts.main.len() <= MAX_HISTORY_LEN);
    assert!(history.unit > 1);
}

#[test]
fn late_usage_reaches_a_history_that_spans_more_than_the_bound_at_unit_two() {
    let end = 1000 + 2 * MAX_HISTORY_LEN as i64 - 50;
    let stages = stages(vec![
        agent(AgentKind::Codex, &[1010]),
        // Its tail crosses the boundary between two counted chunks.
        agent(AgentKind::Codex, &[1010 + MAX_HISTORY_LEN as i64 - 2]),
    ]);
    let mut history = planted(2, MAX_HISTORY_LEN);

    history.record(&stages, end);

    assert_eq!(history.unit, 2);
    assert_eq!(history.start, 1000);
    let second = (1010 + MAX_HISTORY_LEN as i64 - 2 - 1000) as usize / 2;
    let touched: Vec<usize> = (0..history.counts.codex.len())
        .filter(|index| history.counts.codex[*index] > 0)
        .collect();
    assert_eq!(touched, [5, 6, second, second + 1]);
}

#[test]
fn a_held_bucket_far_before_the_window_leaves_the_history_alone() {
    let stages = stages(vec![agent(AgentKind::Codex, &[33_000_000])]);
    let mut history = WorkingHistory {
        start: 59_600_000,
        ..planted(1, 6)
    };
    let before = history.clone();

    history.record(&stages, 59_600_010);

    assert_eq!(history, before, "the clamp keeps the window at one history");
}

#[test]
fn late_usage_reaches_the_newest_bucket_of_a_window_that_fills_the_history_at_unit_one() {
    // No chunk boundary falls inside a window at unit 1 (the clamp keeps it to
    // one chunk), so the last bucket of the window is what a short chunk loses.
    let end = 1000 + MAX_HISTORY_LEN as i64;
    let stages = stages(vec![
        agent(AgentKind::Codex, &[1000]),
        agent(AgentKind::Codex, &[end - 4]),
    ]);
    let mut history = planted(1, 4);

    history.record(&stages, end);

    assert_eq!(history.unit, 1);
    assert_eq!(history.start, 1000);
    let last = MAX_HISTORY_LEN - 1;
    let touched: Vec<usize> = (0..history.counts.codex.len())
        .filter(|index| history.counts.codex[*index] > 0)
        .collect();
    assert_eq!(touched, [0, 1, 2, 3, last - 3, last - 2, last - 1, last]);
}

#[test]
fn a_bucket_dated_in_the_future_does_not_stretch_the_closed_history() {
    let now_bucket = 300;
    let two_years = 2 * 365 * 24 * 120;
    let mut stages = stages(vec![
        agent(AgentKind::Main, &[200]),
        agent(AgentKind::Main, &[now_bucket]),
    ]);
    let history = history_of(&stages, now_bucket);
    stages.get_mut("alpha").expect("alpha").insert(
        "skewed".to_owned(),
        agent(AgentKind::Codex, &[now_bucket + two_years]),
    );

    let closed = history.closed(&stages, now_bucket);

    assert_eq!(closed.unit, 1);
    assert_eq!(closed.start, 200);
    assert_eq!(closed.counts.main.len(), 104, "now plus the tail");
    assert_eq!(closed.counts.main[..4], [1, 1, 1, 1]);
    assert_eq!(closed.counts.main[100..], [1, 1, 1, 1]);
    assert_eq!(closed.counts.codex.iter().sum::<u32>(), 0);
}

#[test]
fn a_refused_extension_leaves_the_unit_alone() {
    let mut history = planted(1, MAX_HISTORY_LEN);
    history.start = 1;
    let before = serde_json::to_string(&history).expect("json");

    history.set(0, [0, 0, 1, 0]);

    assert_eq!(history.unit, 1, "no halving before the refusal");
    assert_eq!(serde_json::to_string(&history).expect("json"), before);
}

#[test]
fn a_history_must_be_sound_to_be_used() {
    let sound = planted(MAX_UNIT, 3);
    assert!(sound.is_sound());
    assert!(WorkingHistory::default().is_sound());

    let unit = WorkingHistory {
        unit: MAX_UNIT + 1,
        ..planted(1, 3)
    };
    let overflow = WorkingHistory {
        start: i64::MAX - 1,
        ..planted(1, 3)
    };
    let before_epoch = WorkingHistory {
        start: -1,
        ..planted(1, 3)
    };
    for (shape, history) in [
        ("unit", unit),
        ("overflow", overflow),
        ("epoch", before_epoch),
    ] {
        assert!(!history.is_sound(), "{shape}");
    }
}

#[test]
fn an_agy_agent_counts_in_the_agy_column_only() {
    let stages = stages(vec![agent(AgentKind::Agy, &[100])]);

    let counts = working_counts(&stages, 98, 108);

    assert_eq!(counts.agy, [0, 0, 1, 1, 1, 1, 0, 0, 0, 0]);
    assert_eq!(counts.main, [0; 10]);
    assert_eq!(counts.subagent, [0; 10]);
    assert_eq!(counts.codex, [0; 10]);
}

#[test]
fn a_history_whose_agy_column_is_shorter_than_main_is_unsound() {
    let mut history = planted(1, 3);
    assert!(history.is_sound());
    history.counts.agy.pop();
    assert!(!history.is_sound());
}

#[test]
fn recording_keeps_the_agy_column_as_long_as_main() {
    let stages = stages(vec![agent(AgentKind::Agy, &[1000, 1010])]);

    let history = history_of(&stages, 1020);

    assert_eq!(history.counts.agy.len(), history.counts.main.len());
    assert!(history.counts.agy.iter().any(|count| *count > 0));
    assert!(history.is_sound());
}

#[test]
fn halving_and_extending_back_keep_the_agy_column_aligned() {
    let end = 2 * MAX_HISTORY_LEN as i64;
    let steady: Vec<i64> = (0..end).collect();
    let stages = stages(vec![
        agent(AgentKind::Agy, &steady),
        agent(AgentKind::Agy, &[7]),
    ]);
    let mut history = WorkingHistory::default();
    history.record(&stages, MAX_HISTORY_LEN as i64);
    history.record(&stages, end);

    assert_eq!(history.unit, 2, "a full history doubles its unit");
    assert_eq!(history.counts.agy.len(), MAX_HISTORY_LEN);
    assert_eq!(history.counts.agy[3], 2, "buckets 6 and 7 merge by maximum");
    assert!(history.is_sound());

    let mut late = planted(1, 2);
    late.counts.agy = vec![0, 0];
    late.set(990, [0, 0, 0, 3]);
    assert_eq!(late.counts.agy.len(), late.counts.main.len());
    assert_eq!(late.counts.agy[0], 3, "the new element holds the agy count");
    assert!(late.is_sound());
}

#[test]
fn live_concurrency_counts_the_open_bucket_and_keeps_peaks_outside_the_chart() {
    let stages = stages(vec![
        agent(AgentKind::Main, &[100, 200]),
        agent(AgentKind::Subagent, &[100]),
        agent(AgentKind::Codex, &[100]),
        agent(AgentKind::Agy, &[100]),
    ]);
    let history = history_of(&stages, 200);
    let live = build_flow(&stages, 200 * BUCKET_SECS).plan.working;
    let summary = history.concurrency(200, &live).unwrap();
    assert_eq!(summary.peak, 4);
    assert_eq!(summary.mean_while_working, 17.0 / 5.0);
    assert_eq!(history.counts.main.len(), 4);
}

#[test]
fn live_concurrency_merges_the_open_bucket_into_the_last_coarsened_cell() {
    let mut history = WorkingHistory {
        unit: 2,
        ..Default::default()
    };
    history.set(100, [1, 0, 0, 0]);
    history.set(102, [2, 1, 0, 0]);
    let live = working_counts(&stages(vec![agent(AgentKind::Agy, &[103])]), 103, 104);
    let summary = history.concurrency(103, &live).unwrap();
    assert_eq!(summary.peak, 4);
    assert_eq!(summary.mean_while_working, 2.5);
}
