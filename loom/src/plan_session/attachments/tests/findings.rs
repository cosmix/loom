//! A findings chip: its block header, the round trip and what a document input may not claim.

use crate::plan_session::attachments::{
    format_message, parse_unwrapped, Attachment, AttachmentInput, AttachmentKind, FindingsMeta,
};

fn chip(group: Option<&str>, label: &str) -> Attachment {
    Attachment {
        kind: AttachmentKind::Findings,
        path: "doc/plans/alpha/findings.md".into(),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: "F-2 Second.\nF-1 First.".into(),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: Some(FindingsMeta {
            feature: "alpha".into(),
            ids: vec!["F-2".into(), "F-1".into()],
            group: group.map(str::to_owned),
            label: label.into(),
        }),
    }
}

#[test]
fn a_findings_chip_round_trips_with_its_ids_in_order() {
    let chips = [
        chip(Some("G-3"), "G-3 · 2 findings"),
        chip(None, "a \"quoted\" \\ label group=G-9"),
    ];

    let message = format_message("Plan a fix.", &chips);

    assert!(
        message.contains(
            "\n[1] findings doc/plans/alpha/findings.md F-2,F-1 group=G-3 \"G-3 · 2 findings\"\n"
        ),
        "{message}"
    );
    assert_eq!(
        parse_unwrapped(&message),
        ("Plan a fix.".to_owned(), chips.to_vec())
    );
}

#[test]
fn the_browser_input_is_read_as_findings() {
    let wire = r#"{"kind":"findings","feature":"alpha","ids":["F-1"],"group":null,"label":"F-1"}"#;

    let parsed: AttachmentInput = serde_json::from_str(wire).unwrap();

    assert!(matches!(&parsed, AttachmentInput::Findings(input) if input.ids == ["F-1"]));
    let extra = wire.replace("\"label\"", "\"path\":\"doc/x.md\",\"label\"");
    assert!(serde_json::from_str::<AttachmentInput>(&extra).is_err());
}

#[test]
fn a_header_with_an_unusable_id_is_not_a_chip() {
    let text = "Hi\n\n<loom-attachments>\n[1] findings doc/plans/alpha/findings.md F-0 \"x\"\n\
                </loom-attachments>";

    assert_eq!(parse_unwrapped(text), (text.to_owned(), Vec::new()));
}
