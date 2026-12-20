//! Contract: the tokens pane joins an agent row to a job of its own provider.

use chrono::{TimeZone, Utc};

use crate::commands::status::ui::tui::ledger::tokens_jobs::job_of;
use crate::native_worker::model::{Phase, Provider};
use crate::status::data::CodexJob;
use crate::tokens::{AgentFlow, AgentKind, TokenUsage};

const THREAD: &str = "37c1f8fb-0000-4000-8000-000000000001";

fn job(provider: Provider, unit: &str) -> CodexJob {
    CodexJob {
        provider,
        unit_id: unit.into(),
        invocation_id: format!("inv-{unit}"),
        model: "model".into(),
        effort: "high".into(),
        phase: Phase::Running,
        outcome: None,
        outcome_reason: None,
        thread_id: Some(THREAD.into()),
        started_at: Utc.timestamp_opt(1_700_000_000, 0).unwrap(),
        ended_at: None,
        deadline_secs: 1500,
    }
}

fn agent(kind: AgentKind, id: &str) -> AgentFlow {
    AgentFlow {
        id: id.into(),
        kind,
        agent_type: None,
        parent: None,
        model: Some("model".into()),
        effort: Some("high".into()),
        unit_id: None,
        active: true,
        total: TokenUsage {
            input: 1_200,
            ..TokenUsage::default()
        },
        rate: TokenUsage::default(),
        series: vec![5; 4],
    }
}

#[test]
fn tui_job_joins_by_provider() {
    let codex_first = [
        job(Provider::Codex, "codex-unit"),
        job(Provider::Agy, "agy-unit"),
    ];
    let agy_first = [
        job(Provider::Agy, "agy-unit"),
        job(Provider::Codex, "codex-unit"),
    ];

    for jobs in [codex_first, agy_first] {
        let agy = job_of(&agent(AgentKind::Agy, "agy-37c1f8fb"), &jobs).expect("agy job");
        let codex = job_of(&agent(AgentKind::Codex, "codex-37c1f8fb"), &jobs).expect("codex job");

        assert_eq!(agy.provider, Provider::Agy);
        assert_eq!(agy.unit_id, "agy-unit");
        assert_eq!(codex.provider, Provider::Codex);
        assert_eq!(codex.unit_id, "codex-unit");
    }
}
