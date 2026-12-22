//! The daemon's check of a freeze's run reports.

use std::path::Path;

use anyhow::{bail, Result};

use super::ContractRunReport;
use crate::models::stage::Stage;
use crate::testrun::registry;
use crate::verify::contracts::freeze::{build_at_base_message, has_base, BUILD_FAILED};
use crate::verify::contracts::RED_OUTCOMES;

/// One report per contract, each red, each naming a known adapter if any.
pub(super) fn check_reports(
    work_dir: &Path,
    stage: &Stage,
    reports: &[ContractRunReport],
) -> Result<()> {
    for contract in &stage.contracts {
        let mut matching = reports.iter().filter(|r| r.contract_id == contract.id);
        let (Some(report), None) = (matching.next(), matching.next()) else {
            bail!("contract '{}' needs exactly one run report", contract.id);
        };
        if !RED_OUTCOMES.contains(&report.outcome.as_str()) {
            bail!(
                "contract '{}' is reported '{}'; a contract is frozen only while it fails",
                contract.id,
                report.outcome
            );
        }
        if report.outcome == BUILD_FAILED && has_base(work_dir, stage)? {
            bail!("{}.", build_at_base_message(&contract.id));
        }
        if let Some(adapter) = report.adapter.as_deref() {
            if registry::by_name(adapter).is_none() {
                bail!(
                    "contract '{}' names unknown adapter '{adapter}'",
                    contract.id
                );
            }
        }
    }
    if let Some(stray) = reports
        .iter()
        .find(|r| !stage.contracts.iter().any(|c| c.id == r.contract_id))
    {
        bail!(
            "stage '{}' has no contract '{}'",
            stage.id,
            stray.contract_id
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::stage_store::save_stage;
    use crate::models::stage::StageType;
    use crate::verify::contracts::freeze_red_contract_tests::{
        BuildRejection, BASE_REFUSAL, BUILD_REJECTIONS,
    };

    fn stage_and_report(fixture: &BuildRejection) -> (Stage, [ContractRunReport; 1]) {
        let contract = fixture.contract();
        let report = ContractRunReport {
            contract_id: contract.id.clone(),
            adapter: Some(fixture.adapter().name().to_string()),
            outcome: BUILD_FAILED.to_string(),
            exit_code: fixture.run().exit_code,
        };
        let stage = Stage {
            id: "feature".to_string(),
            contracts: vec![contract],
            ..Stage::default()
        };
        (stage, [report])
    }

    #[test]
    fn check_reports_rejects_build_failed_with_a_standard_dependency() {
        let work_dir = tempfile::tempdir().unwrap();
        let skeleton = Stage {
            id: "skeleton".to_string(),
            ..Stage::default()
        };
        save_stage(&skeleton, work_dir.path()).unwrap();

        for fixture in BUILD_REJECTIONS {
            let (mut stage, reports) = stage_and_report(&fixture);
            stage.dependencies.push(skeleton.id.clone());
            let error = check_reports(work_dir.path(), &stage, &reports).unwrap_err();
            assert!(error.to_string().contains(BASE_REFUSAL), "{error:#}");
        }
    }

    #[test]
    fn check_reports_accepts_build_failed_without_one() {
        let work_dir = tempfile::tempdir().unwrap();
        let knowledge = Stage {
            id: "research".to_string(),
            stage_type: StageType::Knowledge,
            ..Stage::default()
        };
        save_stage(&knowledge, work_dir.path()).unwrap();

        for fixture in BUILD_REJECTIONS {
            let (mut stage, reports) = stage_and_report(&fixture);
            check_reports(work_dir.path(), &stage, &reports).unwrap();
            stage.dependencies.push(knowledge.id.clone());
            check_reports(work_dir.path(), &stage, &reports).unwrap();
        }
    }
}
