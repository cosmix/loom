//! `loom stage dispute-contract --replacement <frozen-file>=<path>`: what the
//! CLI accepts as a replacement before any ticket or request is built.

use std::path::{Path, PathBuf};
use tempfile::TempDir;

use super::*;
use crate::commands::stage::dispute_refile::dispute_contract_command;
use crate::fs::stage_store::save_stage;
use crate::fs::work_dir::WorkDir;
use crate::models::stage::Stage;
use crate::verify::contracts::test_support::{contract_worktree, CONTRACT_FILE};

/// A repository with stage `s1`'s worktree and a scratch directory beside it:
/// `(temp dir, state directory, worktree, scratch)`.
fn site() -> (TempDir, PathBuf, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    let worktree = contract_worktree(&repo, "s1");
    let workspace = WorkDir::new(&repo).unwrap();
    workspace.adopt_existing().unwrap();
    let work = workspace.root().to_path_buf();
    let stage = Stage {
        id: "s1".to_string(),
        name: "s1".to_string(),
        plan_version: 2,
        worktree: Some("s1".to_string()),
        ..Stage::default()
    };
    save_stage(&stage, &work).unwrap();
    let scratch = tmp.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    (tmp, work, worktree, scratch)
}

fn read(work: &Path, path: &Path) -> Result<String> {
    read_replacement(&stage_worktree_root(work, "s1")?, path)
}

fn contract_dispute(content: String) -> DisputeKind {
    DisputeKind::Contract {
        contract_ids: vec!["rejects-x".to_string()],
        replacements: vec![FileReplacement {
            file: CONTRACT_FILE.to_string(),
            content,
            base_sha256: None,
        }],
    }
}

fn read_all(work: &Path, values: &[String]) -> Result<Vec<FileReplacement>> {
    read_replacements(work, "s1", &parse_replacements(values)?)
}

#[test]
fn each_replacement_is_keyed_by_its_normalized_frozen_file() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("x_contract.rs");
    std::fs::write(&path, "new\n").unwrap();
    let value = format!("./{CONTRACT_FILE}={}", path.display());

    let replacements = read_all(&work, &[value]).unwrap();

    assert_eq!(
        replacements,
        [FileReplacement {
            file: CONTRACT_FILE.to_string(),
            content: "new\n".to_string(),
            base_sha256: None,
        }]
    );
}

#[test]
fn a_replacement_value_not_of_the_form_file_eq_path_is_refused() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("x_contract.rs").display().to_string();
    for value in [
        path.clone(),
        format!("={path}"),
        format!("{CONTRACT_FILE}="),
    ] {
        let error = format!(
            "{:#}",
            read_all(&work, std::slice::from_ref(&value)).unwrap_err()
        );
        assert!(error.contains("<frozen-file>=<path>"), "{value}: {error}");
    }
}

#[test]
fn a_frozen_file_replaced_twice_is_refused() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("x_contract.rs");
    std::fs::write(&path, "new\n").unwrap();
    let value = format!("{CONTRACT_FILE}={}", path.display());

    let error = format!(
        "{:#}",
        read_all(&work, &[value.clone(), value]).unwrap_err()
    );

    assert!(error.contains("twice"), "{error}");
}

#[test]
fn a_replacement_outside_the_worktree_is_read_as_written() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("x_contract.rs");
    std::fs::write(&path, "line\r\n---\n  tail  ").unwrap();

    assert_eq!(read(&work, &path).unwrap(), "line\r\n---\n  tail  ");
}

#[test]
fn a_40_kib_replacement_is_refused_by_the_byte_bound() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("big.rs");
    std::fs::write(&path, "x".repeat(40 * 1024)).unwrap();

    let error = format!("{:#}", read(&work, &path).unwrap_err());

    assert!(error.contains("32768"), "{error}");
}

#[test]
fn a_replacement_that_is_not_utf8_is_refused() {
    let (_tmp, work, _worktree, scratch) = site();
    let path = scratch.join("binary.rs");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();

    let error = format!("{:#}", read(&work, &path).unwrap_err());

    assert!(error.contains("not valid UTF-8"), "{error}");
}

#[test]
fn a_path_inside_the_worktree_is_refused_however_it_is_spelled() {
    let (_tmp, work, worktree, scratch) = site();
    let frozen = worktree.join(CONTRACT_FILE);
    let dotted = worktree.join("tests/./../tests/x_contract.rs");
    let link = scratch.join("link.rs");
    std::os::unix::fs::symlink(&frozen, &link).unwrap();

    for path in [&frozen, &dotted, &link] {
        let error = format!("{:#}", read(&work, path).unwrap_err());
        assert!(error.contains("inside the stage worktree"), "{error}");
    }
}

#[test]
fn a_symlinked_replacement_is_refused_even_outside_the_worktree() {
    let (tmp, work, _worktree, scratch) = site();
    let real = tmp.path().join("real.rs");
    std::fs::write(&real, "outside\n").unwrap();
    let link = scratch.join("link.rs");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    let error = format!("{:#}", read(&work, &link).unwrap_err());

    assert!(error.contains("a symlink is refused"), "{error}");
}

#[test]
fn a_replacement_within_the_byte_bound_can_still_exceed_the_ticket_bound() {
    // U+0001 is one byte and six when JSON-escaped: 31 KiB passes the byte
    // bound and encodes to about 186 KiB.
    let (_tmp, work, _worktree, _scratch) = site();
    let text = "\u{1}".repeat(31 * 1024);
    assert!(text.len() <= MAX_REPLACEMENT_BYTES);

    let error =
        ensure_fits_ticket(&work, "s1", &contract_dispute(text), &[], "why", None).unwrap_err();

    let message = format!("{error:#}");
    assert!(message.contains("32768"), "{message}");
    assert!(message.contains(&MAX_TICKET_BYTES.to_string()), "{message}");
    assert!(
        message.contains("separate filings, one file each"),
        "{message}"
    );
}

#[test]
fn a_plain_30_kib_replacement_fits_the_ticket() {
    let (_tmp, work, _worktree, _scratch) = site();
    let text = "let x = 1;\n".repeat(30 * 1024 / 11);

    ensure_fits_ticket(&work, "s1", &contract_dispute(text), &[], "why", None).unwrap();
}

#[test]
fn a_dispute_without_a_replacement_is_never_measured() {
    let (_tmp, work, _worktree, _scratch) = site();
    let kind = DisputeKind::Contract {
        contract_ids: vec!["rejects-x".to_string()],
        replacements: Vec::new(),
    };

    ensure_fits_ticket(&work, "s1", &kind, &[], &"r".repeat(10 * 1024 * 1024), None).unwrap();
}

/// Two scratch files and the `<frozen-file>=<path>` values that replace the
/// frozen files `tests/a_contract.rs` and `tests/b_contract.rs` with them.
fn two_replacements(scratch: &Path, a: &str, b: &str) -> Vec<String> {
    let (path_a, path_b) = (scratch.join("a.rs"), scratch.join("b.rs"));
    std::fs::write(&path_a, a).unwrap();
    std::fs::write(&path_b, b).unwrap();
    vec![
        format!("tests/a_contract.rs={}", path_a.display()),
        format!("tests/b_contract.rs={}", path_b.display()),
    ]
}

fn contract_target(replacements: Vec<String>) -> DisputeTarget {
    DisputeTarget::Contract {
        contract_ids: vec!["rejects-a".to_string(), "rejects-b".to_string()],
        replacements,
    }
}

#[test]
fn several_contracts_and_replacements_all_reach_the_ticket_payload() {
    let (_tmp, work, _worktree, scratch) = site();
    let values = two_replacements(&scratch, "fn a() {}\n", "fn b() {}\n");

    let kind = snapshot(&work, "s1", contract_target(values), "why", None).unwrap();
    ensure_fits_ticket(&work, "s1", &kind, &[], "why", None).unwrap();
    let dispute = Dispute::of_kind("s1".to_string(), kind, "why".to_string(), None);
    let payload = serde_json::to_value(dispute.queued()).unwrap();

    let recorded = &payload["kind"]["contract_ids"];
    assert_eq!(recorded, &serde_json::json!(["rejects-a", "rejects-b"]));
    let files: Vec<(&str, &str)> = payload["kind"]["replacements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["file"].as_str().unwrap(), r["content"].as_str().unwrap()))
        .collect();
    assert_eq!(
        files,
        [
            ("tests/a_contract.rs", "fn a() {}\n"),
            ("tests/b_contract.rs", "fn b() {}\n")
        ]
    );
}

#[test]
fn replacements_that_fit_alone_but_not_together_are_refused_and_split_by_file() {
    let (_tmp, work, _worktree, scratch) = site();
    let full = "x".repeat(MAX_REPLACEMENT_BYTES);
    let values = two_replacements(&scratch, &full, &full);

    let one_file = snapshot(
        &work,
        "s1",
        contract_target(values[..1].to_vec()),
        "why",
        None,
    )
    .unwrap();
    ensure_fits_ticket(&work, "s1", &one_file, &values[..1], "why", None).unwrap();

    let both = snapshot(&work, "s1", contract_target(values.clone()), "why", None).unwrap();
    let error = format!(
        "{:#}",
        ensure_fits_ticket(&work, "s1", &both, &values, "why", None).unwrap_err()
    );
    assert!(error.contains(&MAX_TICKET_BYTES.to_string()), "{error}");
    assert!(error.contains("separate filings, one file each"), "{error}");
}

/// Freeze `s1` with two contracts in the one frozen file.
fn freeze_two_contracts(work: &Path) {
    use crate::plan::schema::ContractSpec;
    use crate::verify::contracts::store::{
        write_freeze, FreezeRecord, FrozenContract, FREEZE_RECORD_VERSION,
    };
    use crate::verify::contracts::test_support::contract;
    let first = contract();
    let second = ContractSpec {
        id: "rejects-y".to_string(),
        ..contract()
    };
    let contracts = vec![first.clone(), second.clone()];
    crate::fs::stage_store::update_stage("s1", work, |stage| {
        stage.contracts = contracts;
        Ok(())
    })
    .unwrap();
    let frozen = |spec: &ContractSpec| FrozenContract {
        id: spec.id.clone(),
        adapter: None,
        outcome: "failed".to_string(),
        exit_code: Some(1),
        file: Some(spec.file.clone()),
        cwd: None,
        test: None,
    };
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: "s1".to_string(),
        session_id: "session".to_string(),
        frozen_at: chrono::Utc::now(),
        base: "main".to_string(),
        files: Vec::new(),
        contracts: vec![frozen(&first), frozen(&second)],
    };
    write_freeze(work, &record, &[]).unwrap();
}

fn filing(work: &Path, scratch: &Path, ids: &[&str]) -> Result<DisputeKind> {
    let path = scratch.join("x_contract.rs");
    std::fs::write(&path, "new\n").unwrap();
    snapshot(
        work,
        "s1",
        DisputeTarget::Contract {
            contract_ids: ids.iter().map(|id| id.to_string()).collect(),
            replacements: vec![format!("{CONTRACT_FILE}={}", path.display())],
        },
        "why",
        None,
    )
}

#[test]
fn a_filing_naming_one_contract_files_every_contract_of_the_replaced_file() {
    let (_tmp, work, _worktree, scratch) = site();
    freeze_two_contracts(&work);
    let DisputeKind::Contract { contract_ids, .. } =
        filing(&work, &scratch, &["rejects-x"]).unwrap()
    else {
        panic!("wrong kind")
    };
    assert_eq!(contract_ids, ["rejects-x", "rejects-y"]);
}

#[test]
fn a_filing_without_contracts_files_every_contract_of_the_replaced_file() {
    let (_tmp, work, _worktree, scratch) = site();
    freeze_two_contracts(&work);
    let DisputeKind::Contract { contract_ids, .. } = filing(&work, &scratch, &[]).unwrap() else {
        panic!("wrong kind")
    };
    assert_eq!(contract_ids, ["rejects-x", "rejects-y"]);
}

#[test]
fn a_filing_without_a_freeze_record_keeps_the_named_contracts() {
    let (_tmp, work, _worktree, scratch) = site();
    let DisputeKind::Contract { contract_ids, .. } =
        filing(&work, &scratch, &["rejects-x"]).unwrap()
    else {
        panic!("wrong kind")
    };
    assert_eq!(contract_ids, ["rejects-x"]);
}

#[test]
fn dispute_contract_command_quotes_a_reason_with_spaces_and_quotes() {
    let filed = Filed {
        stage_id: "s1",
        reason: "it's wrong",
        evidence_commit: None,
    };
    let command = dispute_contract_command(&filed, &["c".into()], &["a=b".into()]);
    assert_eq!(
        shell_words::split(&command).unwrap(),
        [
            "loom",
            "stage",
            "dispute-contract",
            "s1",
            "--contract",
            "c",
            "--replacement",
            "a=b",
            "--reason",
            "it's wrong"
        ]
    );
}

#[test]
fn a_ticket_size_refusal_ends_with_one_command_per_file() {
    let (_tmp, work, _worktree, scratch) = site();
    let full = "x".repeat(MAX_REPLACEMENT_BYTES);
    let values = two_replacements(&scratch, &full, &full);
    let kind = snapshot(&work, "s1", contract_target(values.clone()), "why", None).unwrap();
    let error = ensure_fits_ticket(&work, "s1", &kind, &values, "why", None)
        .unwrap_err()
        .to_string();
    let lines: Vec<_> = error.lines().rev().take(2).collect();
    // The daemon admits a filing only when the stage's one trial receipt covers
    // exactly its replacement set, so each file's filing follows its own trial.
    assert!(lines.iter().all(|line| {
        line.starts_with("loom check s1 --contracts --replacement ")
            && line.contains(" && loom stage dispute-contract s1 ")
            && line.matches("--replacement").count() == 2
    }));
}

#[test]
fn a_ticket_size_refusal_keeps_the_evidence_commit() {
    let (_tmp, work, _worktree, scratch) = site();
    let full = "x".repeat(MAX_REPLACEMENT_BYTES);
    let values = two_replacements(&scratch, &full, &full);
    let kind = snapshot(&work, "s1", contract_target(values.clone()), "why", None).unwrap();
    let commit = "abc1234".to_string();
    let error = ensure_fits_ticket(&work, "s1", &kind, &values, "why", Some(&commit))
        .unwrap_err()
        .to_string();
    for line in error.lines().rev().take(2) {
        assert!(line.ends_with("--evidence-commit abc1234"), "{line}");
    }
}

/// Two replacements inside the worktree that share a basename, then one
/// outside it: `(raw values, parsed files, outside path)`.
fn copy_out_replacements(
    worktree: &Path,
    scratch: &Path,
) -> (Vec<String>, Vec<(String, PathBuf)>, PathBuf) {
    for dir in ["one", "two"] {
        std::fs::create_dir_all(worktree.join(dir)).unwrap();
        std::fs::write(worktree.join(dir).join("same.rs"), "text").unwrap();
    }
    let outside = scratch.join("outside.rs");
    std::fs::write(&outside, "text").unwrap();
    let raw = vec![
        format!(
            "tests/a_contract.rs={}",
            worktree.join("one/same.rs").display()
        ),
        format!(
            "tests/b_contract.rs={}",
            worktree.join("two/same.rs").display()
        ),
        format!("tests/c_contract.rs={}", outside.display()),
    ];
    let files = parse_replacements(&raw).unwrap();
    (raw, files, outside)
}

/// Two replacements inside the worktree that share a basename, one outside.
#[test]
fn copy_out_rewrites_every_worktree_replacement_under_a_distinct_name() {
    let (_tmp, work, worktree, scratch) = site();
    let (raw, files, outside) = copy_out_replacements(&worktree, &scratch);
    let commit = "abc1234".to_string();
    let filed = Filed {
        stage_id: "s1",
        reason: "why",
        evidence_commit: Some(&commit),
    };

    let command =
        copy_out_correction(&work, &filed, &["c".to_string()], &raw, &files, &scratch).unwrap();

    let steps: Vec<_> = command.split(" && ").collect();
    assert_eq!(steps.len(), 4, "{command}");
    assert!(
        steps[0].starts_with("cp ") && steps[0].ends_with("0-same.rs"),
        "{command}"
    );
    assert!(
        steps[1].starts_with("cp ") && steps[1].ends_with("1-same.rs"),
        "{command}"
    );
    assert!(
        steps[2].starts_with("loom check s1 --contracts"),
        "{command}"
    );
    assert!(
        !steps[2].contains(&worktree.display().to_string()),
        "{command}"
    );
    assert!(
        steps[2].contains(&outside.display().to_string()),
        "{command}"
    );
    assert!(steps[3].ends_with("--evidence-commit abc1234"), "{command}");
}

#[test]
fn copy_out_has_nothing_to_say_when_no_replacement_is_in_the_worktree() {
    let (_tmp, work, _worktree, scratch) = site();
    let raw = two_replacements(&scratch, "a", "b");
    let files = parse_replacements(&raw).unwrap();
    let filed = Filed {
        stage_id: "s1",
        reason: "why",
        evidence_commit: None,
    };

    assert!(copy_out_correction(&work, &filed, &[], &raw, &files, &scratch).is_none());
}

#[test]
fn a_filing_naming_no_contract_whose_files_hold_none_is_refused() {
    let (_tmp, work, _worktree, scratch) = site();
    freeze_two_contracts(&work);
    let path = scratch.join("harness.rs");
    std::fs::write(&path, "text").unwrap();
    let error = snapshot(
        &work,
        "s1",
        DisputeTarget::Contract {
            contract_ids: vec![],
            replacements: vec![format!("tests/harness.rs={}", path.display())],
        },
        "why",
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains(
        "the filing names no contract, and no replaced file holds a current contract of stage s1"
    ));
}
