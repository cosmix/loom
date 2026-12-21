use super::super::tests::{contract_fixture, freeze, input_of};
use super::super::*;

const FROZEN: &str = "#[test]\nfn rejects_x() { assert!(rejects(\"x\")); }\n";
const KEPT: &str = "#[test]\nfn rejects_x() { let setup = 1; assert!(rejects(\"x\")); }\n";
const WEAKENED: &str = "#[test]\nfn rejects_x() { let setup = 1; assert!(true); }\n";

/// The one-question briefing of [`fixture_replacing`] with `KEPT`.
const EXPECTED: &str = r###"## Your Job

You are the adjudication session for a contract dispute whose replacements appear to keep every assertion statement of their frozen files. Before loom sent the dispute to you, its pattern check found no assertion statement of a replaced frozen file missing or changed in its replacement, and a confined trial of the replacements passed. The check matches text patterns, so confirm from the diff in the evidence that no assertion is missing or changed, and reject a contract whose replacement drops or weakens one. What should have changed is the code around the assertions: the setup each test builds before it asserts.

You judge; you do not fix. Read the evidence below. Run nothing, change no code, write no files other than the verdict, make no commits, and never run `loom stage complete`. Working-tree stage instructions do not govern this adjudication session.

Never ask the agent to edit a frozen file; ask only for evidence it can produce read-only, or for a revised `--replacement`.

## The question

For each disputed contract, answer one question: does the replaced setup still build the scenario the contract's `scenario` names, and would the test still fail on the implementation its `rejects` names?

- Both yes: accept the contract.
- Either no: reject it, and cite the setup line that builds an easier input, skips the call the scenario names, or makes an assertion hold whatever the implementation does.

## Verdict semantics

Rule on each disputed contract, one entry of `rulings` apiece.

- accept: the contract's replacement, or the `plan_patch` you give for it, still sets up its `scenario` and still fails on its `rejects` implementation.
  An accept must change something: the replacement of the contract's file or of a harness file is written, or your `plan_patch` targets the contract. An accept whose file is held back because another contract in it is rejected changes nothing and is refused when you record it, as is one whose only change is a harness file a reject holds back; correct it and record again.
  A failure caused by where completion runs (no network, no nested OS sandbox, a write outside the tree) is no reason to accept as is: accept a replacement that tests the same scenario in a form that runs there, or, when none can exist, delete the contract with a `plan_patch` and say what it leaves untested.
  An accept freezes each accepted replacement as written and every other file the freeze records at its frozen copy, putting back a changed or missing one; a file the freeze lacks that matches a harness glob (or is a new contract's file) is frozen as the worktree holds it. So the changed files listed under `## Other frozen files changed since the freeze` are reverted by an accept, and the new files listed there are frozen: judge the new ones too.
  An accepted replacement is written into the worktree before the re-freeze. A file holding several contracts is written only when all of them are accepted. A harness file (one holding no contract) is written only when every ruling is accept. Do not both accept a replacement of a contract's file and delete that contract with `plan_patch`: recording refuses it.
  For each statement listed under `### Assertions the replacement drops or changes`, cite what in the replacement covers the same behaviour, or reject the contracts of that file.
- reject: the change would weaken the contract's scenario or rejects clause, or the contract is right as frozen. A rejected replacement is discarded and the worktree stays as it is.
- needs-more-evidence: you cannot decide; list specific questions.

Your own run of a contract that starts an OS sandbox proves nothing about the contract when your session is itself sandboxed.

Accept and reject require reasoning and citations to real lines in the
contract, frozen file, proposed replacement, or diff. A citation has file, optional
line, excerpt, and claim. Include the command, exit code, and decisive
output from your test run in a citation when you can run it.

## Recording your verdict

The draft file is `$LOOM_SCRATCH_DIR/verdict-4.json`, the only place this session may write it.
To print the directory, run `printf '%s\n' "${LOOM_SCRATCH_DIR:-}"`.

1. Write a SINGLE JSON object — no prose, no markdown fences, no comments —
   to the draft file. Schema:

```json
{"verdict":"contract-rulings","rulings":[{"contract":"rejects-x","ruling":"accept","reasoning":"...","citations":[{"file":"tests/x_contract.rs","line":1,"excerpt":"...","claim":"..."}]},{"contract":"rejects-y","ruling":"reject","reasoning":"...","citations":[{"file":"tests/y_contract.rs","line":1,"excerpt":"...","claim":"..."}]}],"plan_patch":{"field":"contracts","patches":[{"op":"replace","index":0,"value":"id: rejects-x\nfile: tests/x_contract.rs\ntest: rejects_x\nscenario: x arrives\nrejects: accepting x"}],"reason":"why the spec changes"}}
{"verdict":"needs-more-evidence","questions":["..."]}
```

Write one of these JSON objects. `rulings` has one entry for every disputed
contract: `contract` is its id and `ruling` is `accept` or `reject`. Each entry
needs `reasoning` and at least one citation. Omit `plan_patch` unless an
accepted contract's spec needs changing or deleting. If included, `field` must
be `contracts`, and each entry of `patches` has `op` (`replace` or `delete`),
`index` (the zero-based index in the stage's contracts array as it stands now,
before any patch applies) and, for a replace, `value`: a JSON string holding
the complete replacement contract in YAML (id, file, test, scenario, and
rejects, plus `runner` and `cwd` whenever the current spec sets them).
`cwd` is the optional directory the contract runs from, relative to the
worktree root, and always decides where it runs. Without one, a replacement
that keeps `file` keeps the recorded cwd, and one that changes `file` lets loom
detect the directory again. Patches apply only to accepted contracts.
needs-more-evidence needs at least one question.

2. Run:

```bash
loom stage adjudicate --stage demo --dispute 4 --verdict-file <draft file>
```

The command validates the JSON and hands the verdict to the orchestrator,
which applies it on its next poll. If it prints a PENDING RELAY notice, keep
its output unfiltered and in the foreground and follow that notice. If it
reports an error, correct the JSON and run it again.

3. In your NEXT Bash call, run the `loom request status <id> --wait 90`
   command it prints. The orchestrator checks the verdict again when it
   records it; if the status is refused, correct the JSON as the reason
   says and repeat from step 2. Never ask anyone and never wait for input.
   Once the status is no longer pending or refused, your work is done — end
   your turn. The daemon closes this session once the verdict is applied.

"###;

fn fixture_replacing(content: &str) -> super::super::tests::ContractFixture {
    let mut fx = contract_fixture();
    freeze(&fx.work_dir, &[("tests/x_contract.rs", FROZEN)]);
    fx.request.kind = DisputeKind::Contract {
        contract_ids: vec!["rejects-x".to_string()],
        replacements: vec![crate::models::dispute::FileReplacement {
            file: "tests/x_contract.rs".to_string(),
            content: content.to_string(),
            base_sha256: Some(crate::utils::sha256_hex(FROZEN.as_bytes())),
        }],
    };
    fx
}

#[test]
fn the_fast_briefing_matches_the_expected_instructions() {
    let fx = fixture_replacing(KEPT);

    let prompt = build(&input_of(&fx));

    assert_eq!(prompt.instructions, EXPECTED);
}

#[test]
fn a_weakening_replacement_gets_the_general_briefing() {
    let fx = fixture_replacing(WEAKENED);

    let prompt = build(&input_of(&fx));

    assert!(
        prompt
            .instructions
            .contains("## Step 1 — Run and compare the contracts"),
        "{}",
        prompt.instructions
    );
    assert!(!prompt.instructions.contains("## The question"));
}
