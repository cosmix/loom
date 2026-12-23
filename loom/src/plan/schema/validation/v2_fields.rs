//! Plan `version: 2` rules. A v1 plan may not use a v2-only field (DESIGN D1),
//! a v2 plan's v2 fields must be well formed (D3), and on a v2 plan a
//! `plan verify` lint marked `error_in_v2` is an error rather than a warning (D4).

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use super::super::detect::detect_stage_type;
use super::super::types::{
    ContractSpec, LoomMetadata, ReachableCheck, StageDefinition, StageType, ValidationError,
};
use super::super::types_v2::ProvisionEntry;
use super::v2_lints::LintFinding;
use super::v2_units::strip;
use crate::planning::kinds::is_slug_chars;

mod provision_installs;

use provision_installs::push_install_problems;
pub(super) use provision_installs::{BUN_INSTALL, NPM_INSTALL, PNPM_INSTALL, YARN_INSTALL};

/// Push the errors the v2-only fields raise for the plan's version: every use
/// on a v1 plan, the D3 rules on a v2 plan. Any other version is already an
/// error of its own and gets neither.
pub(super) fn push_v2_field_errors(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    match metadata.loom.version {
        1 => push_v1_uses(metadata, errors),
        2 => push_v2_rules(metadata, errors),
        _ => {}
    }
}

/// Split `plan verify` lint findings by severity for a plan of `version`: on a
/// v2 plan a finding marked `error_in_v2` is an error; every other finding is a
/// structural warning, stage-prefixed like the other structural warnings.
pub(crate) fn split_lint_findings(
    version: u32,
    findings: Vec<LintFinding>,
) -> (Vec<ValidationError>, Vec<String>) {
    let is_v2 = version == 2;
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    for finding in findings {
        let error = ValidationError {
            message: finding.message,
            stage_id: finding.stage_id,
        };
        if is_v2 && finding.error_in_v2 {
            errors.push(error);
        } else {
            warnings.push(error.to_string());
        }
    }
    (errors, warnings)
}

/// One `` `<field>` requires `version: 2` `` error per v2-only field a v1 plan uses.
fn push_v1_uses(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    let requires_v2 = |field: &str, stage_id: Option<&str>| ValidationError {
        message: format!("{field} requires `version: 2`"),
        stage_id: stage_id.map(str::to_string),
    };
    if !metadata.loom.ratchet_files.is_empty() {
        errors.push(requires_v2("`ratchet_files`", None));
    }
    if !metadata.loom.provision.is_empty() {
        errors.push(requires_v2("`provision`", None));
    }
    if !metadata.loom.regenerated.is_empty() {
        errors.push(requires_v2("`regenerated`", None));
    }
    for stage in &metadata.loom.stages {
        let stage_id = Some(stage.id.as_str());
        for (field, empty) in [
            ("`contracts`", stage.contracts.is_empty()),
            ("`harness`", stage.harness.is_empty()),
            ("`reachable`", stage.reachable.is_empty()),
            ("`units`", stage.units.is_empty()),
            ("`waive`", stage.waive.is_empty()),
        ] {
            if !empty {
                errors.push(requires_v2(field, stage_id));
            }
        }
        for (idx, _) in stage.wiring.iter().enumerate().filter(|(_, w)| w.literal) {
            errors.push(requires_v2(
                &format!("Wiring #{} `literal`", idx + 1),
                stage_id,
            ));
        }
    }
}

/// The D3 rules for a v2 plan's `ratchet_files` and `provision` and each stage's
/// `contracts`, `harness` and `reachable`.
fn push_v2_rules(metadata: &LoomMetadata, errors: &mut Vec<ValidationError>) {
    push_provision_problems(&metadata.loom.provision, errors);
    for path in &metadata.loom.ratchet_files {
        if let Some(problem) = path_problem(path) {
            errors.push(ValidationError {
                message: format!("ratchet_files entry '{path}' {problem}"),
                stage_id: None,
            });
        }
    }
    for stage in &metadata.loom.stages {
        let mut messages: Vec<String> = contract_count_problem(stage).into_iter().collect();
        push_contract_problems(&stage.contracts, &stage.working_dir, &mut messages);
        for entry in &stage.harness {
            if let Some(problem) = path_problem(entry) {
                messages.push(format!("harness entry '{}' {problem}", strip(entry)));
            } else if glob::Pattern::new(entry).is_err() {
                // It would match nothing, so no file under it would be guarded or frozen.
                messages.push(format!(
                    "harness entry '{}' is not a valid glob",
                    strip(entry)
                ));
            }
        }
        push_reachable_problems(&stage.reachable, &mut messages);
        errors.extend(messages.into_iter().map(|message| ValidationError {
            message,
            stage_id: Some(stage.id.clone()),
        }));
    }
    super::v2_units::push_unit_problems(metadata, errors);
}

/// Each provision entry needs a non-empty relative `working_dir` free of `..` and a
/// non-empty `command` whose package installs are hardened (`provision_installs`);
/// entries are numbered from 1 in the messages, which never print the working dir.
fn push_provision_problems(entries: &[ProvisionEntry], errors: &mut Vec<ValidationError>) {
    for (idx, entry) in entries.iter().enumerate() {
        let label = format!("provision entry #{}", idx + 1);
        let dir = entry.working_dir.as_str();
        let mut messages = Vec::new();
        if dir.trim().is_empty() {
            messages.push(format!(
                "{label} working_dir must not be empty (use \".\" for the repository root)"
            ));
        } else if let Some(problem) = path_problem(dir) {
            messages.push(format!("{label} working_dir '{dir}' {problem}"));
        }
        if entry.command.trim().is_empty() {
            messages.push(format!("{label} has an empty command"));
        }
        push_install_problems(&label, &entry.command, &mut messages);
        errors.extend(messages.into_iter().map(|message| ValidationError {
            message,
            stage_id: None,
        }));
    }
}

/// A `standard` stage needs at least one contract; no other stage type takes any.
fn contract_count_problem(stage: &StageDefinition) -> Option<String> {
    let is_standard = detect_stage_type(stage) == StageType::Standard;
    match (is_standard, stage.contracts.is_empty()) {
        (true, true) => Some(
            "standard stages in a `version: 2` plan need at least one entry in `contracts`"
                .to_string(),
        ),
        (false, false) => Some(
            "only standard stages take `contracts`; knowledge, knowledge-distill and \
             integration-verify stages have none"
                .to_string(),
        ),
        _ => None,
    }
}

/// Contract `id` pattern and uniqueness, non-empty fields, a relative `file`,
/// and a relative `cwd` holding that file (`working_dir` joined with it).
fn push_contract_problems(
    contracts: &[ContractSpec],
    working_dir: &str,
    messages: &mut Vec<String>,
) {
    let mut seen = HashSet::new();
    for (idx, contract) in contracts.iter().enumerate() {
        let label = format!("Contract #{}", idx + 1);
        if !is_slug_chars(&contract.id) {
            messages.push(format!(
                "{label} id '{}' must match ^[a-z0-9][a-z0-9-]*$",
                strip(&contract.id)
            ));
        } else if !seen.insert(contract.id.as_str()) {
            messages.push(format!("{label} id '{}' is used twice", contract.id));
        }
        let fields = [
            ("file", contract.file.as_str()),
            ("scenario", contract.scenario.as_str()),
            ("rejects", contract.rejects.as_str()),
        ];
        push_blank_fields(&label, &fields, messages);
        if contract
            .test
            .as_deref()
            .is_some_and(|test| test.trim().is_empty())
        {
            messages.push(format!("{label} `test` cannot be empty"));
        }
        if let Some(problem) = path_problem(&contract.file) {
            messages.push(format!(
                "{label} file '{}' {problem}",
                strip(&contract.file)
            ));
        }
        if let Some(problem) = cwd_problem(contract, working_dir) {
            messages.push(format!("{label} {problem}"));
        }
    }
}

/// Why a contract's `cwd` is unusable: not a relative path free of `..`, or
/// not an ancestor of the contract file. `None` when it is unset or usable.
fn cwd_problem(contract: &ContractSpec, working_dir: &str) -> Option<String> {
    let cwd = contract.cwd.as_deref()?;
    if cwd.trim().is_empty() {
        return Some("cwd must not be empty (use \".\" for the worktree root)".to_string());
    }
    if let Some(problem) = path_problem(cwd) {
        return Some(format!("cwd '{}' {problem}", strip(cwd)));
    }
    // A malformed `file` or `working_dir` is reported on its own.
    let (Some(dir), Some(file)) = (
        plain_path(&[cwd]),
        plain_path(&[working_dir, &contract.file]),
    ) else {
        return None;
    };
    (!file.starts_with(&dir)).then(|| {
        format!(
            "cwd '{}' does not contain the contract file '{}' (relative to working_dir '{}')",
            strip(cwd),
            strip(&contract.file),
            strip(working_dir)
        )
    })
}

/// `parts` joined, with `.` components dropped; `None` when one has a root
/// or a `..` component.
fn plain_path(parts: &[&str]) -> Option<PathBuf> {
    let mut joined = PathBuf::new();
    for part in parts {
        for component in Path::new(part).components() {
            match component {
                Component::Normal(name) => joined.push(name),
                Component::CurDir => {}
                _ => return None,
            }
        }
    }
    Some(joined)
}

/// Non-empty `symbol`, `from` and `description`; `min_confidence` within `0.0..=1.0`.
fn push_reachable_problems(checks: &[ReachableCheck], messages: &mut Vec<String>) {
    for (idx, check) in checks.iter().enumerate() {
        let label = format!("Reachable #{}", idx + 1);
        let fields = [
            ("symbol", check.symbol.as_str()),
            ("from", check.from.as_str()),
            ("description", check.description.as_str()),
        ];
        push_blank_fields(&label, &fields, messages);
        if let Some(confidence) = check.min_confidence.filter(|c| !(0.0..=1.0).contains(c)) {
            messages.push(format!(
                "{label} min_confidence {confidence} is outside 0.0..=1.0"
            ));
        }
    }
}

/// One "`<field>` cannot be empty" message per blank field.
fn push_blank_fields(label: &str, fields: &[(&str, &str)], messages: &mut Vec<String>) {
    for (field, value) in fields {
        if value.trim().is_empty() {
            messages.push(format!("{label} `{field}` cannot be empty"));
        }
    }
}

/// Why `path` is not a relative path free of `..` components, or `None` when it is.
pub(super) fn path_problem(path: &str) -> Option<&'static str> {
    let path = Path::new(path);
    if path.has_root() {
        Some("must be a relative path")
    } else if path.components().any(|c| c == Component::ParentDir) {
        Some("cannot contain a `..` component")
    } else {
        None
    }
}
