//! Frozen contract: every stable prefix and the v2 standard signal tell the agent to wait on the
//! verdict after filing, never that filing ends the session.

use crate::models::stage::{Stage, StageType};

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_stable_prefix,
};
use super::v2_section::append_v2_section;

const REQUIRED: [&str; 2] = [
    "loom stage verdict <stage-id> --wait 540",
    "again while it prints `pending`",
];
const RETIRED: [&str; 2] = ["Filing ends your session", "Else a new session starts"];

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
