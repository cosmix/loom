//! `loom stage units show`.

use anyhow::Result;

use crate::unit_claims::{load, ClaimState, UnitClaims};
use crate::utils::text::single_line;

/// `loom stage units show <stage-id>`.
pub fn units_show(stage_id: String) -> Result<()> {
    let work_dir = crate::commands::common::work_dir_path()?;
    let Some(claims) = load(&work_dir, &stage_id)? else {
        println!(
            "Stage '{}' has no unit claims record.",
            single_line(&stage_id)
        );
        return Ok(());
    };
    println!("{}", render(&claims));
    Ok(())
}

fn render(claims: &UnitClaims) -> String {
    let stage = single_line(&claims.stage_id);
    let mut lines = vec![format!("Unit claims of stage '{stage}':")];
    for (raw_id, claim) in &claims.units {
        let id = single_line(raw_id);
        lines.push(format!("  {id}  {}", state_label(claim.state)));
        lines.push(format!("    brief: {}", single_line(&claim.brief)));
        for failure in &claim.failures {
            lines.push(format!("    failure: {}", single_line(failure)));
        }
        if claim.state == ClaimState::Held {
            lines.push(format!(
                "    amend: loom stage units amend {stage} {id} --owns <path> \
                 [--creates <symbol>] [--changes <symbol>]"
            ));
        }
        if let Some(amended) = &claim.amended {
            lines.push(format!(
                "    amended: owns [{}] creates [{}] changes [{}]",
                join_clean(&amended.owns),
                join_clean(&amended.creates),
                join_clean(&amended.changes),
            ));
        }
    }
    for note in &claims.notes {
        lines.push(format!("note: {}", single_line(note)));
    }
    lines.join("\n")
}

fn state_label(state: ClaimState) -> &'static str {
    match state {
        ClaimState::Resolved => "resolved",
        ClaimState::Held => "held",
        ClaimState::Unchecked => "unchecked",
    }
}

fn join_clean(entries: &[String]) -> String {
    entries
        .iter()
        .map(|entry| single_line(entry))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_claims::{AmendedClaims, UnitClaim};

    #[test]
    fn render_prints_a_held_unit_with_its_amend_command() {
        let claims = UnitClaims {
            stage_id: "s".to_string(),
            units: [(
                "u".to_string(),
                UnitClaim {
                    state: ClaimState::Held,
                    failures: vec!["bad\u{1b}[31m symbol\nsecond line".to_string()],
                    amended: None,
                    brief: "doc/briefs/u.md".to_string(),
                },
            )]
            .into_iter()
            .collect(),
            notes: vec!["note\u{1b}[31m\nwrapped".to_string()],
        };

        let out = render(&claims);

        assert!(out.contains("Unit claims of stage 's':"), "{out}");
        assert!(out.contains("  u  held"), "{out}");
        assert!(out.contains("    brief: doc/briefs/u.md"), "{out}");
        assert!(
            out.contains("    failure: bad [31m symbol second line"),
            "{out}"
        );
        assert!(out.contains("loom stage units amend s u --owns"), "{out}");
        assert!(out.contains("note: note [31m wrapped"), "{out}");
        assert!(!out.contains('\u{1b}'), "{out:?}");
    }

    #[test]
    fn render_of_a_resolved_unit_has_no_amend_line() {
        let claims = UnitClaims {
            stage_id: "s".to_string(),
            units: [(
                "u".to_string(),
                UnitClaim {
                    state: ClaimState::Resolved,
                    failures: Vec::new(),
                    amended: Some(AmendedClaims {
                        owns: vec!["src/a.py".to_string()],
                        creates: vec!["Load".to_string()],
                        changes: Vec::new(),
                    }),
                    brief: "doc/briefs/u.md".to_string(),
                },
            )]
            .into_iter()
            .collect(),
            notes: Vec::new(),
        };

        let out = render(&claims);

        assert!(out.contains("  u  resolved"), "{out}");
        assert!(out.contains("    brief: doc/briefs/u.md"), "{out}");
        assert!(
            out.contains("    amended: owns [src/a.py] creates [Load] changes []"),
            "{out}"
        );
        assert!(!out.contains("    amend:"), "{out}");
        assert!(!out.contains("loom stage units amend"), "{out}");
    }
}
