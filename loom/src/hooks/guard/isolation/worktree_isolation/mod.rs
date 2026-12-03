mod cross_worktree;
mod git_override;
mod main_checkout;
mod messages;
mod policy;
mod traversal;

#[cfg(test)]
mod cross_worktree_tests;
#[cfg(test)]
mod git_override_tests;
#[cfg(test)]
mod main_checkout_tests;
#[cfg(test)]
mod policy_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod traversal_tests;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::paths::containment::{self, PathClass, Resolver};
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use crate::parser::shell_lex::{Parsed, Word};

use policy::{Policy, PolicyError, EMBEDDED};

pub(crate) fn check(ctx: &Context<'_>) -> Result<Verdict, Unparsed> {
    let Some(command) = ctx.command().filter(|_| ctx.tool_name() == "Bash") else {
        return Ok(Verdict::Allow);
    };
    let Some(root) = containment::current_worktree(ctx) else {
        return Ok(Verdict::Allow);
    };
    let stage = root.file_name().unwrap_or_default().to_string_lossy();
    let policy = match Policy::parse(EMBEDDED) {
        Ok(policy) => policy,
        Err(error) => return Ok(policy_block(error, command)),
    };
    let parsed = ctx.parse()?;
    let tracked = containment::track(ctx, parsed);
    let resolver = Resolver::new(ctx, tracked.scratch_expand);

    if git_override::retargets(parsed, &tracked, &resolver, &policy) {
        return Ok(Verdict::Block(messages::git_override()));
    }

    let warnings = match traversal::check(parsed, &tracked, &resolver, &policy) {
        Ok(warnings) => warnings,
        Err(path) => return Ok(Verdict::Block(messages::path_traversal(&path))),
    };
    match cross_worktree::crosses(parsed, &tracked, &resolver, &policy, &stage) {
        Ok(true) => return Ok(Verdict::Block(messages::cross_worktree(&stage))),
        Ok(false) => {}
        Err(error) => return Ok(policy_block(error, command)),
    }
    if let Some(path) = main_checkout::target(parsed, &resolver) {
        return Ok(Verdict::Block(messages::main_checkout(&path)));
    }
    Ok(if warnings.is_empty() {
        Verdict::Allow
    } else {
        Verdict::Warn(messages::traversal_warning(&warnings))
    })
}

fn policy_block(error: PolicyError, command: &str) -> Verdict {
    Verdict::Block(
        Block::new("policy-load", format!(" LOOM: BLOCKED - {error}")).with_subject(command),
    )
}

fn tokens(parsed: &Parsed) -> impl Iterator<Item = (usize, &Word)> {
    parsed
        .commands
        .iter()
        .enumerate()
        .flat_map(|(index, command)| {
            command
                .words
                .iter()
                .chain(command.redirects.iter().filter_map(|r| r.target.as_ref()))
                .map(move |word| (index, word))
        })
}

fn allowed_target(class: PathClass) -> bool {
    matches!(class, PathClass::Worktree | PathClass::Scratch)
}

fn starts_with_match(pattern: &regex::Regex, text: &str) -> bool {
    pattern.find(text).is_some_and(|found| found.start() == 0)
}
