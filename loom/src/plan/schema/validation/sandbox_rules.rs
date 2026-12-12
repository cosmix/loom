//! Sandbox configuration validation and recommendations.

use std::path::Path;

use super::super::detect_stage_type;
use super::super::types::{
    FilesystemConfig, LoomMetadata, NetworkConfig, SandboxConfig, StageDefinition,
    StageSandboxConfig, ValidationError,
};
use crate::fs::docs_root::DocsRoot;
use crate::models::session::SessionType;
use crate::sandbox::{at_or_beneath, knowledge_access, KnowledgeAccess};

/// Reject commands listed in `excluded_commands`: command-prefix exclusions run
/// outside the host sandbox and cannot safely authorize extensible executors,
/// VCS, build tools, package managers, or the loom CLI. This is the single
/// definition shared by plan-level and stage-level sandbox validation below.
/// `crate::sandbox::settings::policy::validate_emittable` rejects the same
/// setting fatally outside plan time, and `loom plan verify` calls
/// `validate_emittable` directly (see `commands/plan/verify.rs`) so
/// there is exactly one place this policy is expressed for the sandbox side;
/// this function only turns it into a `ValidationError` for schema-time
/// reporting.
fn validate_excluded_commands(
    commands: &[String],
    errors: &mut Vec<ValidationError>,
    stage_id: Option<&str>,
) {
    if commands.is_empty() {
        return;
    }

    errors.push(ValidationError {
        message: format!(
            "sandbox.excluded_commands is not supported because command-prefix exclusions run \
             outside the host sandbox; remove these entries and use a trusted exact-argv broker: {}",
            commands.join(", ")
        ),
        stage_id: stage_id.map(str::to_string),
    });
}

/// Validate a glob pattern is syntactically correct
fn validate_glob_pattern(pattern: &str) -> Result<(), String> {
    // Use the glob crate's Pattern::new() to validate
    glob::Pattern::new(pattern)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Validate a domain pattern
fn validate_domain_pattern(domain: &str) -> Result<(), String> {
    // Check for basic validity:
    // - Not empty
    // - No spaces
    // - Valid characters (alphanumeric, dots, dashes, wildcards)
    if domain.is_empty() {
        return Err("domain cannot be empty".to_string());
    }
    if domain.contains(' ') {
        return Err("domain cannot contain spaces".to_string());
    }
    // Allow wildcards like *.example.com
    let clean = domain.replace('*', "x");
    // Simple validation - could be more strict
    if clean
        .chars()
        .all(|c| c.is_alphanumeric() || c == '.' || c == '-')
    {
        Ok(())
    } else {
        Err("invalid characters in domain".to_string())
    }
}

/// Validate filesystem configuration: every list holds valid globs, and no
/// `deny_read` entry relies on a `../` path that session settings drop.
fn validate_filesystem_config(
    filesystem: &FilesystemConfig,
    errors: &mut Vec<ValidationError>,
    stage_id: Option<&str>,
) {
    for (label, paths) in [
        ("deny_read", &filesystem.deny_read),
        ("deny_write", &filesystem.deny_write),
        ("allow_write", &filesystem.allow_write),
    ] {
        for path in paths {
            if let Err(e) = validate_glob_pattern(path) {
                errors.push(ValidationError {
                    message: format!("Invalid sandbox {label} glob pattern '{}': {}", path, e),
                    stage_id: stage_id.map(|s| s.to_string()),
                });
            }
        }
    }
    for entry in filesystem.deny_read.iter().filter(|e| e.contains("../")) {
        errors.push(ValidationError {
            message: format!(
                "deny_read entry `{entry}` contains ../; session settings drop such entries \
                 (sandbox/settings/policy.rs deny_read_patterns), so it would deny nothing"
            ),
            stage_id: stage_id.map(str::to_string),
        });
    }
}

/// Validate network configuration: domain patterns, and each `web_tools`
/// opt-in against this section's own domain lists.
fn validate_network_config(
    network: &NetworkConfig,
    errors: &mut Vec<ValidationError>,
    stage_id: Option<&str>,
) {
    for (label, domains) in [
        ("allowed_domain", &network.allowed_domains),
        ("additional_domain", &network.additional_domains),
    ] {
        for domain in domains {
            if let Err(e) = validate_domain_pattern(domain) {
                errors.push(ValidationError {
                    message: format!("Invalid sandbox {label} '{}': {}", domain, e),
                    stage_id: stage_id.map(|s| s.to_string()),
                });
            }
        }
    }
    errors.extend(
        network
            .web_tool_errors()
            .into_iter()
            .map(|message| ValidationError {
                message,
                stage_id: stage_id.map(str::to_string),
            }),
    );
}

/// Validate sandbox configuration at plan level
pub(super) fn validate_sandbox_config(sandbox: &SandboxConfig, errors: &mut Vec<ValidationError>) {
    // Validate filesystem paths are valid globs
    validate_filesystem_config(&sandbox.filesystem, errors, None);

    // Validate domain patterns
    validate_network_config(&sandbox.network, errors, None);
    validate_excluded_commands(&sandbox.excluded_commands, errors, None);
}

/// Validate sandbox configuration at stage level
pub(super) fn validate_stage_sandbox_config(
    sandbox: &StageSandboxConfig,
    errors: &mut Vec<ValidationError>,
    stage_id: &str,
) {
    // Validate optional filesystem if present
    if let Some(fs) = &sandbox.filesystem {
        validate_filesystem_config(fs, errors, Some(stage_id));
    }

    // Validate optional network if present
    if let Some(net) = &sandbox.network {
        validate_network_config(net, errors, Some(stage_id));
    }
    validate_excluded_commands(&sandbox.excluded_commands, errors, Some(stage_id));
}

/// Check for sandbox-related recommendations (non-fatal warnings)
///
/// Returns a list of warning messages when:
/// - Plan-level sandbox configuration has potential security or usability concerns
pub fn check_sandbox_recommendations(
    metadata: &LoomMetadata,
    repo_root: Option<&Path>,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let docs = super::lint_docs_root(repo_root, &mut warnings);

    if !metadata.loom.sandbox.enabled {
        warnings.push(
            "Warning: sandbox.enabled=false disables host filesystem and network isolation."
                .to_string(),
        );
    }

    // Warn if allow_unsandboxed_escape is enabled (security concern)
    if metadata.loom.sandbox.allow_unsandboxed_escape {
        warnings.push(
            "Warning: allow_unsandboxed_escape=true reduces sandbox security. \
             Agents can escape sandbox restrictions with explicit commands."
                .to_string(),
        );
    }

    // Check for common misconfiguration: deny_write includes .loom/work/** but that's already default
    let deny_write = &metadata.loom.sandbox.filesystem.deny_write;
    if deny_write.iter().any(|p| p.contains(".loom/work")) {
        // This is actually the default, but if someone explicitly adds it, mention it
        warnings.push(
            "Note: .loom/work/** is already denied by default in deny_write. \
             Explicit entry is redundant but harmless."
                .to_string(),
        );
    }

    warn_ignored_knowledge_denies(metadata, &docs, &mut warnings);

    warnings
}

/// Warn about every `<docs root>/loom/knowledge` `deny_write` entry that
/// sessions holding the knowledge write grant ignore.
///
/// `sandbox::config::apply_knowledge_access` decides the directory per
/// session: knowledge and knowledge-distill stage sessions and merge sessions
/// get the write grant, which drops an authored knowledge deny; every other
/// session is denied the directory already. A stage-level entry warns only on
/// a stage that holds the grant; a plan-level entry warns only when the plan
/// has at least one such stage. Merge sessions are not counted: every plan
/// merges, so they alone would make the plan-level warning unconditional.
fn warn_ignored_knowledge_denies(
    metadata: &LoomMetadata,
    docs: &DocsRoot,
    warnings: &mut Vec<String>,
) {
    let stages = &metadata.loom.stages;
    if stages.iter().any(holds_knowledge_grant) {
        let denies = &metadata.loom.sandbox.filesystem.deny_write;
        warn_knowledge_deny_write(denies, None, docs, warnings);
    }
    for stage in stages.iter().filter(|stage| holds_knowledge_grant(stage)) {
        let Some(filesystem) = stage.sandbox.filesystem.as_ref() else {
            continue;
        };
        warn_knowledge_deny_write(
            &filesystem.deny_write,
            Some(stage.id.as_str()),
            docs,
            warnings,
        );
    }
}

/// Whether `stage`'s sessions write the knowledge directory.
fn holds_knowledge_grant(stage: &StageDefinition) -> bool {
    knowledge_access(detect_stage_type(stage), SessionType::Stage) == KnowledgeAccess::Write
}

/// Push one warning per `<docs root>/loom/knowledge`-prefixed entry in `deny_write`.
///
/// `stage_id` names the owning stage for a stage-level `deny_write` list, or
/// `None` for the plan-level one. The caller has already decided that the
/// scope holds the knowledge write grant (`warn_ignored_knowledge_denies`).
fn warn_knowledge_deny_write(
    deny_write: &[String],
    stage_id: Option<&str>,
    docs: &DocsRoot,
    warnings: &mut Vec<String>,
) {
    let knowledge = docs.knowledge().display().to_string();
    for entry in deny_write {
        if !at_or_beneath(entry, &knowledge) {
            continue;
        }
        let scope = match stage_id {
            Some(id) => format!("stage '{id}' sandbox"),
            None => "plan-level sandbox".to_string(),
        };
        warnings.push(format!(
            "Warning: {scope} deny_write entry '{entry}' is ignored for knowledge and \
             knowledge-distill stages and for merge sessions: they write {knowledge}/** \
             through loom knowledge. Every other session is already denied that directory, \
             so the entry only matters there as a duplicate."
        ));
    }
}

#[cfg(test)]
mod web_tools_contract_tests;
