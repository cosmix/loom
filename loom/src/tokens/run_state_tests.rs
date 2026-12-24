use super::*;
use crate::tokens::accumulate::StageAgents;
use crate::tokens::flow_build::build_flow;
use crate::tokens::model::STAGE_SERIES_LEN;
use crate::tokens::tests_fixture::usage;

/// A bucket index; its first second is `secs(BASE)`.
const BASE: i64 = 59_617_440;

fn secs(bucket: i64) -> i64 {
    bucket * BUCKET_SECS
}

/// An agent that used fresh tokens in each of the `used` buckets.
fn agent(kind: AgentKind, used: &[i64]) -> AgentState {
    let mut agent = AgentState::new(kind, "/t/agent.jsonl");
    for bucket in used {
        agent.buckets.insert(*bucket, usage(0, 10, 0, 0));
    }
    agent
}

fn ended(since: Option<i64>, at: Option<i64>) -> RunEvidence {
    RunEvidence::Ended { since, at }
}

fn running(since: i64) -> RunEvidence {
    RunEvidence::Running { since }
}

#[test]
fn an_agent_of_unknown_state_counts_through_the_whole_bucket_after_its_tokens() {
    let agent = agent(AgentKind::Main, &[BASE]);

    let works: Vec<bool> = (-1..4).map(|n| agent.works_now(BASE + n)).collect();

    assert_eq!(works, [false, true, true, false, false]);
}

#[test]
fn an_end_cuts_the_tail_and_leaves_the_bucket_it_fell_in() {
    for (end, last) in [(BASE, BASE), (BASE + 1, BASE + 1), (BASE + 5, BASE + 1)] {
        let mut agent = agent(AgentKind::Main, &[BASE]);
        agent
            .runs
            .observe(ended(None, Some(secs(end) + 9)), secs(end) + 12);

        assert_eq!(agent.worked(BASE - 5, BASE + 9), [(BASE, last)], "{end}");
        assert!(!agent.works_now(end), "{end}");
    }
}

#[test]
fn an_end_before_the_last_tokens_does_not_hide_them() {
    let mut agent = agent(AgentKind::Main, &[BASE + 1]);
    agent
        .runs
        .observe(ended(None, Some(secs(BASE))), secs(BASE + 1));

    assert!(agent.works_now(BASE + 1));
    assert_eq!(agent.worked(BASE, BASE + 9), [(BASE + 1, BASE + 2)]);
}

#[test]
fn an_end_without_a_time_is_dated_by_the_first_pass_that_sees_it() {
    let mut runs = RunState::default();
    runs.observe(running(secs(BASE)), secs(BASE + 2));
    runs.observe(ended(Some(secs(BASE)), None), secs(BASE + 3));
    let first = runs.clone();

    runs.observe(ended(Some(secs(BASE)), None), secs(BASE + 40));
    runs.observe(ended(None, None), secs(BASE + 41));
    assert_eq!(runs, first);
    assert_eq!(runs.spans, [(BASE, BASE + 2)]);

    // A run that began after that end has an end of its own.
    runs.observe(ended(Some(secs(BASE + 50)), None), secs(BASE + 60));
    assert_eq!(runs.ends, [BASE + 3, BASE + 60]);
}

#[test]
fn a_run_no_pass_saw_is_covered_from_its_start_to_its_end() {
    let mut runs = RunState::default();
    let evidence = ended(Some(secs(BASE)), Some(secs(BASE + 4)));

    runs.observe(evidence, secs(BASE + 9));
    let once = runs.clone();
    runs.observe(evidence, secs(BASE + 10));

    assert_eq!(runs, once, "the same end again changes nothing");
    assert_eq!(runs.spans, [(BASE, BASE + 4)]);
}

#[test]
fn a_woken_agent_gets_a_second_run_and_the_pause_stays_empty() {
    let mut runs = RunState::default();
    runs.observe(running(secs(BASE)), secs(BASE + 1));
    runs.observe(
        ended(Some(secs(BASE)), Some(secs(BASE + 2))),
        secs(BASE + 3),
    );
    runs.observe(running(secs(BASE + 6)), secs(BASE + 6));
    runs.observe(running(secs(BASE + 6)), secs(BASE + 8));

    assert_eq!(runs.spans, [(BASE, BASE + 2), (BASE + 6, BASE + 8)]);
    assert!(runs.running);
}

/// A session that ends says nothing about when its subagents did.
#[test]
fn a_woken_agent_whose_session_ends_gets_that_end() {
    let mut agent = agent(AgentKind::Subagent, &[BASE + 7]);
    let stop = ended(Some(secs(BASE)), Some(secs(BASE + 2)));
    agent.runs.observe(stop, secs(BASE + 3));
    agent.runs.observe(running(secs(BASE + 6)), secs(BASE + 7));
    assert!(agent.works_now(BASE + 7));

    agent.runs.running = false;
    agent.runs.observe(ended(None, None), secs(BASE + 7) + 5);

    assert!(!agent.works_now(BASE + 7));
    assert_eq!(agent.runs.ends, [BASE + 2, BASE + 7]);
}

#[test]
fn times_ahead_of_the_clock_count_as_now() {
    let mut runs = RunState::default();
    runs.observe(running(secs(BASE + 500)), secs(BASE));
    for pass in 1..4 {
        runs.observe(
            ended(Some(secs(BASE + 500)), Some(secs(BASE + 600))),
            secs(BASE + pass),
        );
    }

    assert_eq!(runs.spans, [(BASE, BASE)]);
    assert_eq!(runs.ends, [BASE + 1]);
}

#[test]
fn pruning_drops_old_runs_and_cuts_one_that_reaches_into_the_window() {
    let mut runs = RunState {
        spans: vec![(BASE, BASE + 3), (BASE + 5, BASE + 20)],
        ends: vec![BASE + 3, BASE + 20],
        ..RunState::default()
    };

    runs.prune(BASE + 10);

    assert_eq!(runs.spans, [(BASE + 10, BASE + 20)]);
    assert_eq!(runs.ends, [BASE + 20]);
    assert_eq!(runs.range(), Some((BASE + 10, BASE + 20)));
}

#[test]
fn reading_the_file_from_the_start_again_keeps_the_runs() {
    let mut agent = agent(AgentKind::Subagent, &[BASE]);
    agent.runs.observe(running(secs(BASE)), secs(BASE + 3));
    let runs = agent.runs.clone();

    agent.restart("/t/other.jsonl", 7);

    assert_eq!(agent.runs, runs);
    assert!(agent.buckets.is_empty());
}

#[test]
fn a_stages_live_series_counts_its_active_agents_last() {
    let mut worker = agent(AgentKind::Subagent, &[BASE - 9]);
    worker
        .runs
        .observe(running(secs(BASE - 10)), secs(BASE) + 5);
    let agents: StageAgents = [
        ("main-a", agent(AgentKind::Main, &[BASE - 3])),
        ("codex-b", agent(AgentKind::Codex, &[BASE - 1])),
        ("worker", worker),
    ]
    .map(|(key, agent)| (key.to_owned(), agent))
    .into();

    let flow = build_flow(
        &BTreeMap::from([("alpha".to_owned(), agents)]),
        secs(BASE) + 5,
    );

    let stage = &flow.stages[0];
    let live = &stage.live_series;
    assert_eq!(live.len(), STAGE_SERIES_LEN);
    assert_eq!(live.len(), stage.series.len());
    assert_eq!(live[live.len() - 6..], [1, 1, 2, 2, 2, 2]);
    assert_eq!(stage.agents.iter().filter(|agent| agent.active).count(), 2);
}
