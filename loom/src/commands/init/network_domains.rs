//! The network-domain hint `loom init` prints for a plan that names none.

use crate::plan::parser::ParsedPlan;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Print the hint when the run has no network domains and the project has some to
/// suggest. Information only: nothing is asked, written or blocked.
pub(super) fn print_network_hint(plan: &ParsedPlan, canonical_path: &Path, repo_root: &Path) {
    if let Some(hint) = network_hint_for(plan, canonical_path, repo_root) {
        print!("{hint}");
    }
}

fn network_hint_for(plan: &ParsedPlan, canonical_path: &Path, repo_root: &Path) -> Option<String> {
    if names_network_domains(plan) {
        return None;
    }
    let domains = crate::language::suggested_network_domains(repo_root);
    if domains.is_empty() {
        return None;
    }
    let plan_path = canonical_path
        .strip_prefix(repo_root)
        .unwrap_or(canonical_path);
    Some(network_hint(plan_path, &domains))
}

/// True when the plan-level sandbox or any stage's own sandbox names a network
/// domain. A stage's domains are its own, so the plan-level hint would be wrong.
fn names_network_domains(plan: &ParsedPlan) -> bool {
    let plan_network = &plan.metadata.loom.sandbox.network;
    if !plan_network.allowed_domains.is_empty() || !plan_network.additional_domains.is_empty() {
        return true;
    }
    plan.stages.iter().any(|stage| {
        stage.sandbox.network.as_ref().is_some_and(|network| {
            !network.allowed_domains.is_empty() || !network.additional_domains.is_empty()
        })
    })
}

/// The text that tells how to allow `domains` for every run: the YAML under the
/// plan's `loom:` key, then the command that re-initializes the plan. YAML lines
/// sit at seven spaces and the prose at five, so the YAML can be taken out of it.
fn network_hint(plan_path: &Path, domains: &[String]) -> String {
    let plan = plan_path.display();
    let mut out = String::from(
        "  💡 No sandbox network domains configured, so this run's agents have no network access.\n",
    );
    out.push_str(&format!(
        "     Optional: if a stage must download something, add this under `loom:` in {plan}\n"
    ));
    out.push_str("     (extend `sandbox:` if the plan already has one):\n\n");
    out.push_str("       sandbox:\n         network:\n           allowed_domains:\n");
    for domain in domains {
        out.push_str(&format!("             - \"{domain}\"\n"));
    }
    out.push_str(&format!("\n     Then run: loom init {plan} --clean\n"));
    out
}
