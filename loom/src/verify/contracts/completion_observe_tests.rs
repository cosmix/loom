//! Each failure of a contract check reaches the observer before the next
//! contract runs.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use anyhow::Result;

use super::super::findings_with;
use super::super::tests::{fixture_with, Fixture, ONE_PASS};
use super::{observing_failures, ContractFailure};
use crate::plan::schema::ContractSpec;
use crate::verify::contracts::test_support::{CONTRACT_FILE, CONTRACT_ID};
use crate::verify::criteria::{ProbeRun, ProbeRunner};

type Events = Rc<RefCell<Vec<String>>>;

/// Fails its first run and passes every later one, noting each.
struct FirstFails(Events);

impl ProbeRunner for FirstFails {
    fn run(&self, _command: &str, _package_dir: &Path) -> Result<ProbeRun> {
        let mut events = self.0.borrow_mut();
        let again = events.iter().any(|event| event == "ran");
        events.push("ran".to_string());
        Ok(if again {
            ProbeRun::finished(ONE_PASS, "", Some(0))
        } else {
            ProbeRun::finished("", "boom", Some(1))
        })
    }
}

fn check(fx: &Fixture, events: &Events) {
    let place = (fx.worktree.as_path(), fx.worktree.as_path());
    let runner = FirstFails(Rc::clone(events));
    findings_with(&fx.stage, &fx.work_dir, place, &runner, &[]).unwrap();
}

fn observed(fx: &Fixture, events: &Events) {
    let seen = Rc::clone(events);
    let observer = move |failure: &ContractFailure| {
        seen.borrow_mut().push(match failure {
            ContractFailure::Drift => "drift".to_string(),
            ContractFailure::Contract(id) => format!("failed {id}"),
        });
    };
    observing_failures(observer, || check(fx, events));
}

#[test]
fn a_failure_is_reported_before_the_next_contract_runs() {
    let mut fx = fixture_with(Vec::new());
    let second = ContractSpec {
        id: "second".to_string(),
        ..fx.stage.contracts[0].clone()
    };
    fx.stage.contracts.push(second);
    let events = Events::default();

    observed(&fx, &events);

    let failed = format!("failed {CONTRACT_ID}");
    assert_eq!(*events.borrow(), ["ran", failed.as_str(), "ran"]);
    events.borrow_mut().clear();
    check(&fx, &events);
    assert_eq!(*events.borrow(), ["ran", "ran"], "the observer is gone");
}

#[test]
fn drift_is_reported_before_the_first_contract_runs() {
    let fx = fixture_with(Vec::new());
    let changed = "#[test]\nfn rejects_x() {}\n";
    fs::write(fx.worktree.join(CONTRACT_FILE), changed).unwrap();
    let events = Events::default();

    observed(&fx, &events);

    assert_eq!(events.borrow()[..2], ["drift", "ran"]);
}
