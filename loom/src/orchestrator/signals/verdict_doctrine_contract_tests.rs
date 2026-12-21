//! Every stable prefix and the v2 standard signal tell the agent to file its disputes and then
//! run the verdict wait once, which reports a refused filing and prints the verdict.

use crate::models::stage::{Stage, StageType};

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_stable_prefix,
};
use super::v2_section::append_v2_section;

const REQUIRED: [&str; 3] = [
    "loom stage verdict <stage-id> --wait 540",
    "again while it prints `pending`",
    "reports a refused filing with the command to rerun",
];
const RETIRED: [&str; 3] = [
    "Filing ends your session",
    "Else a new session starts",
    concat!("Ending your turn ", "gets you replaced"),
];

#[test]
fn every_prefix_names_the_verdict_wait() {
    let prefixes = [
        ("standard", generate_stable_prefix()),
        (
            "integration-verify",
            generate_integration_verify_stable_prefix(),
        ),
        (
            "knowledge-distill",
            generate_knowledge_distill_stable_prefix(),
        ),
    ];
    for (name, prefix) in &prefixes {
        for phrase in REQUIRED {
            assert!(
                prefix.contains(phrase),
                "the {name} prefix lacks {phrase:?}"
            );
        }
        for phrase in RETIRED {
            assert!(
                !prefix.contains(phrase),
                "the {name} prefix keeps {phrase:?}"
            );
        }
    }

    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let stage = Stage {
        id: "doctrine".to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    let mut signal = String::new();
    append_v2_section(&mut signal, &stage, work_dir.path());
    assert!(
        signal.contains("loom stage verdict doctrine --wait 540"),
        "the v2 standard signal lacks the verdict wait for its stage"
    );
}
