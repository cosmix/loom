//! Frozen contract: once the stage has a well-formed unscoped review round, a codex start is
//! refused (fix work stays with Claude); a scoped round alone leaves the lane open.

use std::{fs, io::Write, path::PathBuf};

use super::native_args::StartArgs;
use super::native_start::{start_in, Site};
use crate::models::session::SessionType;
use crate::relay::emit::test_support::{context_for, RelayFixture};
use crate::relay::emit::{RelayMode, RelaySink};
use crate::verify::review::store::{write_round, ReviewRound, RECORD_VERSION};

#[derive(Default)]
struct VecSink {
    out: Vec<u8>,
    err: Vec<u8>,
}

impl RelaySink for VecSink {
    fn stdout(&mut self) -> &mut dyn Write {
        &mut self.out
    }
    fn stderr(&mut self) -> &mut dyn Write {
        &mut self.err
    }
}

struct Harness {
    fixture: RelayFixture,
    site: Site,
    err: Vec<u8>,
}

impl Harness {
    fn new() -> Self {
        let fixture = context_for(SessionType::Stage);
        let site = Site {
            mode: RelayMode::Relay(fixture.context.clone()),
            cwd: fixture.cwd.clone(),
        };
        fs::write(site.cwd.join("brief.md"), "task\n").unwrap();
        Self {
            fixture,
            site,
            err: Vec::new(),
        }
    }

    fn root(&self) -> PathBuf {
        self.fixture.context.work_dir.clone().unwrap()
    }

    fn start_args(&self, unit: &str) -> StartArgs {
        StartArgs {
            provider: "codex".into(),
            unit: unit.into(),
            brief: self.site.cwd.join("brief.md"),
            model: "gpt-6.2-sol".into(),
            effort: "high".into(),
            after: Vec::new(),
        }
    }

    fn start(&mut self, unit: &str) -> i32 {
        let args = self.start_args(unit);
        let mut sink = VecSink::default();
        start_in(args, &self.site, true, &mut self.err, &mut sink).unwrap()
    }

    fn tickets(&self) -> usize {
        fs::read_dir(&self.fixture.context.scratch_dir)
            .unwrap()
            .count()
    }

    fn record_round(&self, round: u32, scope: Option<Vec<String>>) {
        let round = ReviewRound {
            version: RECORD_VERSION,
            round,
            agent_id: "reviewer-1".to_string(),
            harvested_at: chrono::Utc::now(),
            fingerprint: "sha256:0000".to_string(),
            base: String::new(),
            behaviour: Default::default(),
            files: Default::default(),
            malformed: None,
            scope,
            findings: Vec::new(),
            resolved: Vec::new(),
            unresolved: Vec::new(),
            suggestion_memory_ids: Vec::new(),
        };
        write_round(&self.root(), "stage-a", &round).unwrap();
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.err).into_owned()
    }
}

#[test]
fn a_codex_start_after_a_full_round_is_refused() {
    let mut harness = Harness::new();
    harness.record_round(1, None);

    let code = harness.start("unit");

    assert_eq!(code, 3, "stderr: {}", harness.stderr());
    assert!(
        harness.stderr().contains("review round"),
        "the refusal names the review round: {}",
        harness.stderr()
    );
    assert_eq!(harness.tickets(), 0, "a refused start writes no ticket");
}

#[test]
fn a_codex_start_after_a_scoped_round_is_admitted() {
    let mut harness = Harness::new();
    harness.record_round(1, Some(vec!["src/a.rs".into()]));

    assert_eq!(harness.start("unit"), 0, "stderr: {}", harness.stderr());
    assert_eq!(harness.tickets(), 1, "an admitted start writes one ticket");

    harness.record_round(2, None);
    assert_eq!(harness.start("unit-2"), 3, "stderr: {}", harness.stderr());
    assert!(harness.stderr().contains("review round"));
    assert_eq!(harness.tickets(), 1, "the refused start adds no ticket");
}
