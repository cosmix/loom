use super::*;
use crate::cli::types::{Cli, Commands};
use crate::cli::types_stage::StageCommands;
use clap::Parser;

/// What `loom stage dispute-criteria <args>` files, or why it refuses.
fn parsed(args: &[&str]) -> Result<CriteriaDispute> {
    let argv = ["loom", "stage", "dispute-criteria", "s1", "--reason", "r"];
    let cli = Cli::try_parse_from(argv.iter().chain(args))?;
    let Commands::Stage {
        command: StageCommands::DisputeCriteria(args),
    } = cli.command
    else {
        panic!("dispute-criteria parsed as another command");
    };
    CriteriaDispute::try_from(args)
}

#[test]
fn impact_tests_file_a_plan_v2_dispute_naming_each_test() {
    let ids = ["IT-cargo-test:.", "IT-pytest:deps/kit-a"];
    let dispute = parsed(&["--field", "impact-tests", "--test", ids[0], ids[1]]).unwrap();

    let CriteriaDispute::ImpactTests(filing) = dispute else {
        panic!("expected an impact-test filing");
    };
    let tests = ids.map(str::to_string).to_vec();
    assert_eq!(filing.target, DisputeTarget::ImpactTests(tests));
    assert_eq!(filing.stage_id, "s1");
}

#[test]
fn a_list_entry_still_needs_its_index() {
    let entry = parsed(&["--field", "wiring", "--criterion-index", "2"]).unwrap();
    assert!(matches!(
        entry,
        CriteriaDispute::Entry {
            target: CriterionTarget {
                field: CriterionField::Wiring,
                ref criterion_indices,
                owner_stage: None,
                ref more_owners,
            },
            ..
        } if criterion_indices == &[2] && more_owners.is_empty()
    ));
    let missing = parsed(&["--field", "wiring"]).err().unwrap();
    assert!(missing.to_string().contains("needs --criterion-index"));
    assert!(missing.to_string().contains("--criterion <stage>:<n>"));
}

#[test]
fn owner_stage_names_another_stages_wiring_only() {
    let words = |line: &'static str| line.split_whitespace().collect::<Vec<_>>();
    let filed = parsed(&words(
        "--field wiring --owner-stage up --criterion-index 3",
    ));
    let CriteriaDispute::Entry { target, .. } = filed.unwrap() else {
        panic!("expected a criterion filing");
    };
    assert_eq!(target.owner_stage.as_deref(), Some("up"));
    assert_eq!(target.criterion_indices, vec![3]);

    for (line, expected) in [
        (
            "--field acceptance --owner-stage up --criterion-index 0",
            "use it with --field wiring",
        ),
        (
            "--field impact-tests --owner-stage up --test IT-cargo-test:.",
            "takes no --criterion-index, --owner-stage, --criterion or --failure-output",
        ),
        (
            "--field wiring --owner-stage ../up --criterion-index 0",
            "invalid characters",
        ),
    ] {
        let error = parsed(&words(line)).err().unwrap();
        assert!(error.to_string().contains(expected), "{line}: {error}");
    }
}

#[test]
fn reachable_list_takes_indexes_and_an_owner_stage() {
    let own = parsed(&["--field", "reachable", "--criterion-index", "1"]).unwrap();
    assert!(matches!(
        own,
        CriteriaDispute::Entry {
            target: CriterionTarget {
                field: CriterionField::Reachable,
                ref criterion_indices,
                owner_stage: None,
                ref more_owners,
            },
            ..
        } if criterion_indices == &[1] && more_owners.is_empty()
    ));

    let owned = parsed(&[
        "--field",
        "reachable",
        "--owner-stage",
        "up",
        "--criterion-index",
        "0",
    ])
    .unwrap();
    let CriteriaDispute::Entry { target, .. } = owned else {
        panic!("expected a criterion filing");
    };
    assert_eq!(target.field, CriterionField::Reachable);
    assert_eq!(target.owner_stage.as_deref(), Some("up"));
}

#[test]
fn several_indexes_file_one_sorted_deduplicated_dispute() {
    for args in [
        &["--criterion-index", "14", "--criterion-index", "13"][..],
        &["--criterion-index", "13", "14", "13"],
    ] {
        let CriteriaDispute::Entry { target, .. } = parsed(args).unwrap() else {
            panic!("expected a criterion filing for {args:?}");
        };
        assert_eq!(target.criterion_indices, vec![13, 14], "{args:?}");
    }
}

#[test]
fn tests_and_indexes_do_not_mix() {
    for (args, expected) in [
        (&["--field", "impact-tests"][..], "needs --test"),
        (
            &["--field", "impact-tests", "--test", "IT-cargo-test-."],
            "is not an impact-test id",
        ),
        (
            &["--field", "impact-tests", "--test", "IT-no-such-runner:."],
            "names no test runner",
        ),
        (
            &[
                "--field",
                "impact-tests",
                "--test",
                "IT-cargo-test:.",
                "--criterion-index",
                "0",
            ],
            "takes no --criterion-index",
        ),
        (
            &["--criterion-index", "0", "--test", "IT-cargo-test:."],
            "use it with --field impact-tests",
        ),
    ] {
        let error = parsed(args).err().unwrap();
        assert!(error.to_string().contains(expected), "{args:?}: {error}");
    }
}

#[test]
fn dispute_contract_parses_a_replacement_without_a_contract() {
    let cli = Cli::try_parse_from([
        "loom",
        "stage",
        "dispute-contract",
        "s1",
        "--replacement",
        "x=1",
        "--reason",
        "r",
    ])
    .unwrap();
    let Commands::Stage {
        command: StageCommands::DisputeContract(args),
    } = cli.command
    else {
        panic!("wrong command")
    };
    assert!(args.contract.is_empty());
}

#[test]
fn dispute_contract_without_a_contract_or_a_replacement_is_refused() {
    assert!(
        Cli::try_parse_from(["loom", "stage", "dispute-contract", "s1", "--reason", "r"]).is_err()
    );
}

#[test]
fn criteria_group_owners_and_match_the_single_owner_form() {
    let entry = |args: &[&str]| match parsed(args).unwrap() {
        CriteriaDispute::Entry { target, .. } => target,
        _ => panic!("expected criterion"),
    };
    let multi = entry(&[
        "--field",
        "wiring",
        "--criterion",
        "up:1",
        "--criterion",
        "b:0",
        "--criterion",
        "up:0",
    ]);
    assert_eq!(multi.owner_stage.as_deref(), Some("up"));
    assert_eq!(multi.criterion_indices, vec![0, 1]);
    assert_eq!(
        multi.more_owners,
        vec![OwnerEntries {
            stage: "b".into(),
            criterion_indices: vec![0]
        }]
    );
    assert_eq!(
        entry(&["--field", "wiring", "--criterion", "up:1"]),
        entry(&[
            "--field",
            "wiring",
            "--owner-stage",
            "up",
            "--criterion-index",
            "1"
        ])
    );
}

#[test]
fn criteria_reject_invalid_combinations_and_ids() {
    for args in [
        &["--field", "acceptance", "--criterion", "up:0"][..],
        &[
            "--field",
            "wiring",
            "--criterion",
            "up:0",
            "--criterion-index",
            "0",
        ][..],
        &["--field", "wiring", "--criterion", "../up:0"][..],
    ] {
        assert!(parsed(args).is_err());
    }
}
