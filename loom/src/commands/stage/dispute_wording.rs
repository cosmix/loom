//! Wording and shell quoting for `loom stage dispute-*` commands.

use crate::models::dispute::{CriterionField, DisputeKind, FileReplacement, OwnerEntries};
use crate::relay::RequestKind;

use super::Dispute;

impl Dispute {
    pub(super) fn wording(&self) -> Wording {
        let (subject, stands, command) = self.subject();
        let (successor, rpc, relay_kind) = match self.kind {
            DisputeKind::Criterion { .. } => (
                "against the amended criteria",
                "DisputeCriteria",
                RequestKind::Dispute,
            ),
            DisputeKind::Findings { .. }
            | DisputeKind::Integrity { .. }
            | DisputeKind::ImpactTests { .. } => (
                "with the verdict applied, unless the verdict accepts this dispute (for findings: upholds \
                 none) and loom's rerun of the completion of the tree your latest `loom stage complete` ran \
                 on passes, when loom completes the stage without one",
                "FileDispute",
                RequestKind::FileDispute,
            ),
            _ => (
                "with the verdict applied",
                "FileDispute",
                RequestKind::FileDispute,
            ),
        };
        Wording {
            subject,
            stands,
            successor,
            command,
            rpc,
            relay_kind,
        }
    }

    /// What the dispute names, the refusal's `stands` phrase, and its command.
    fn subject(&self) -> (String, &'static str, &'static str) {
        match &self.kind {
            DisputeKind::Criterion {
                criterion_indices,
                field,
                owner_stage,
                more_owners,
            } => (
                criteria_subject(
                    *field,
                    (criterion_indices, owner_stage.as_deref()),
                    more_owners,
                ),
                "The criterion stands",
                "stage dispute-criteria",
            ),
            DisputeKind::Findings { finding_ids, .. } => (
                format!("findings {}", finding_ids.join(", ")),
                "The findings stand",
                "stage dispute-findings",
            ),
            DisputeKind::Contract {
                contract_ids,
                replacements,
            } => (
                contract_subject(contract_ids, replacements),
                "The disputed contracts stand",
                "stage dispute-contract",
            ),
            DisputeKind::Integrity { event_ids, .. } => (
                format!("integrity events {}", event_ids.join(", ")),
                "The integrity events stand",
                "stage dispute-integrity",
            ),
            DisputeKind::ImpactTests { test_ids, .. } => (
                format!("impact tests {}", test_ids.join(", ")),
                "The impact-test failures stand",
                "stage dispute-criteria",
            ),
            // Loom files this kind itself; no command sends it, and the
            // daemon refuses it from every transport.
            DisputeKind::FreezeRefusal { .. } => (
                "the refused contract freeze".to_string(),
                "The refused freeze is with the adjudicator; this session's turn is over.",
                "stage contracts freeze",
            ),
        }
    }
}

/// The named entries of the first list, then those of each further owner.
fn criteria_subject(
    field: CriterionField,
    (indices, owner_stage): (&[usize], Option<&str>),
    more_owners: &[OwnerEntries],
) -> String {
    let more = more_owners
        .iter()
        .map(|owner| criterion_subject(field, &owner.criterion_indices, Some(&owner.stage)));
    std::iter::once(criterion_subject(field, indices, owner_stage))
        .chain(more)
        .collect::<Vec<_>>()
        .join(", ")
}

/// `contract a`, `contracts a, b`, and `with replacements for <file>, ...`
/// when the filing replaces frozen files.
fn contract_subject(ids: &[String], replacements: &[FileReplacement]) -> String {
    let noun = if ids.len() == 1 {
        "contract"
    } else {
        "contracts"
    };
    let mut subject = format!("{noun} {}", ids.join(", "));
    if !replacements.is_empty() {
        let files: Vec<&str> = replacements.iter().map(|r| r.file.as_str()).collect();
        subject.push_str(&format!(" with replacements for {}", files.join(", ")));
    }
    subject
}

/// `criterion 13`, `criteria 13, 14`, `wiring 1, 2`, or `stage 'a' wiring 3`
/// for another stage's wiring.
fn criterion_subject(field: CriterionField, indices: &[usize], owner: Option<&str>) -> String {
    let list = indices
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    if let Some(owner) = owner {
        return format!("stage '{owner}' {} {list}", field.as_str());
    }
    match field {
        CriterionField::Acceptance if indices.len() == 1 => format!("criterion {list}"),
        CriterionField::Acceptance => format!("criteria {list}"),
        other => format!("{} {list}", other.as_str()),
    }
}

/// How the commands name a dispute, and the relay kind it travels as.
pub(super) struct Wording {
    /// What the confirmation says was disputed: `criteria 2, 3`.
    pub(super) subject: String,
    /// The refusal when no daemon listens ends `<stands> until a daemon is running.`
    pub(super) stands: &'static str,
    /// What the fresh session starts against once the verdict is applied.
    pub(super) successor: &'static str,
    /// The command a relay notice names.
    pub(super) command: &'static str,
    /// The RPC an unexpected answer is reported against.
    pub(super) rpc: &'static str,
    pub(super) relay_kind: RequestKind,
}

/// The command this process runs, as `loom <args>`, quoted for a POSIX shell.
/// A control character inside an argument becomes a space, so the line can be
/// printed as it is.
pub(super) fn invoked_command(args: impl IntoIterator<Item = String>) -> String {
    let args = args
        .into_iter()
        .skip(1)
        .map(|arg| arg.replace(char::is_control, " "));
    format!("loom {}", shell_words::join(args))
}

#[cfg(test)]
mod tests {
    use super::{invoked_command, CriterionField, Dispute};
    use crate::models::dispute::{CriterionTarget, OwnerEntries};

    #[test]
    fn wording_names_each_owner_and_its_indices() {
        let dispute = Dispute::criterion(
            "integration".into(),
            CriterionTarget {
                field: CriterionField::Wiring,
                criterion_indices: vec![0, 1],
                owner_stage: Some("up".into()),
                more_owners: vec![OwnerEntries {
                    stage: "b".into(),
                    criterion_indices: vec![2],
                }],
            },
            "same cause".into(),
            None,
            None,
        );

        assert_eq!(
            dispute.wording().subject,
            "stage 'up' wiring 0, 1, stage 'b' wiring 2"
        );
    }

    #[test]
    fn invoked_command_drops_the_binary_and_quotes_each_argument() {
        let args = [
            "/usr/local/bin/loom",
            "stage",
            "dispute-contract",
            "--reason",
            "it's broken here",
        ]
        .into_iter()
        .map(String::from);

        let command = invoked_command(args);
        let parsed = shell_words::split(&command).expect("quoted command parses");
        assert_eq!(
            parsed,
            vec![
                "loom",
                "stage",
                "dispute-contract",
                "--reason",
                "it's broken here",
            ]
        );
    }

    #[test]
    fn invoked_command_replaces_control_characters_inside_an_argument() {
        let args = ["loom", "--reason", "first\nsecond\u{1b}[2J\tthird"]
            .into_iter()
            .map(String::from);

        let command = invoked_command(args);

        assert!(!command.contains(char::is_control), "{command:?}");
        assert_eq!(
            shell_words::split(&command).expect("quoted command parses"),
            vec!["loom", "--reason", "first second [2J third"]
        );
    }
}
