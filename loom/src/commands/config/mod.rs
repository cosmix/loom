//! `loom config` — read effective settings and write to the user or project tier.

use anyhow::{Context, Result};
use std::io::IsTerminal;
use std::path::PathBuf;

use crate::cli::types_config::ConfigArgs;
use crate::fs::work_dir::insert_key;
use crate::git::revision::toplevel;
use crate::user_config::keys::{self, KeySpec};
use crate::user_config::workspace::{self, Workspace};
use crate::user_config::{
    load_reporting, set_scoped, ConfigScope, ConfigValue, Origin, UserConfig,
};

/// The interactive editor used only when a person invokes bare `loom config`.
mod tui;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod figure_contract_tests;
#[cfg(test)]
mod tests;

/// Dispatch a parsed `loom config` invocation.
///
/// The non-interactive branches below are split into functions that return
/// the exact `String` they want printed rather than printing themselves, so
/// tests can assert on output without touching stdout. The bare-invocation
/// branch is the one exception: it hands off to `tui::run()`, which owns
/// raw mode, the alternate screen, and its own frame drawing instead of
/// returning a string here.
pub fn execute(args: ConfigArgs) -> Result<()> {
    if should_open_tui(&args, std::io::stdout().is_terminal()) {
        return tui::run();
    }

    let output = if args.list {
        list()?
    } else if args.print {
        print_resolved()?
    } else {
        match (args.key, args.value) {
            (Some(key), Some(value)) if args.project => set_project_key(&key, &value)?,
            (Some(key), Some(value)) => set_key(&key, &value)?,
            (Some(key), None) => print_key(&key)?,
            (None, _) => print_resolved()?,
        }
    };
    print!("{output}");
    Ok(())
}

/// Whether a bare `loom config` invocation should open the interactive TUI.
///
/// True only when no config arguments were given and stdout is a
/// tty — a person at a terminal with no flags. Any flag, or a non-tty stdout
/// (a pipe, a redirect, or a non-interactive caller), falls through to the
/// non-interactive branches in [`execute`] instead. `stdout_is_tty` is taken
/// as a parameter, rather than read here, so this stays a pure function a
/// test can drive through every combination without faking a terminal.
fn should_open_tui(args: &ConfigArgs, stdout_is_tty: bool) -> bool {
    args.key.is_none() && !args.list && !args.print && !args.project && stdout_is_tty
}

/// Read the user config for a non-interactive subcommand. A key with an
/// invalid value is ignored, never refused: each one is reported on stderr, so
/// stdout stays the value or table the caller asked for. A file that is not
/// valid TOML is still an error.
fn load_user_config() -> Result<UserConfig> {
    let loaded = load_reporting()?;
    for line in loaded.warnings() {
        eprintln!("{line}");
    }
    Ok(loaded.config)
}

/// `loom config -k <key>` — the bare resolved value, nothing else.
fn print_key(key: &str) -> Result<String> {
    print_key_with_workspace(key, current_workspace)
}

fn print_key_with_workspace(
    key: &str,
    load_workspace: impl FnOnce() -> Result<Option<Workspace>>,
) -> Result<String> {
    let spec = keys::spec(key)?;
    let config = load_user_config()?;
    let workspace = if workspace::backs(spec) {
        load_workspace()?
    } else {
        None
    };
    let (value, _) = effective_value(&config, workspace.as_ref(), spec)?;
    Ok(format!("{value}\n"))
}

/// `loom config -k <key> <value>` — validate, write, then report the change.
///
/// The old and new values come back from [`crate::user_config::set`] itself,
/// captured inside its single locked read-modify-write, rather than from a
/// separate load-before/load-after here — two concurrent `set_key` calls
/// racing a bare load-set-load would otherwise be able to print an `old ->
/// new` line naming a value neither invocation wrote.
fn set_key(key: &str, raw_value: &str) -> Result<String> {
    let spec = keys::spec(key)?;
    let value = spec.parse(raw_value)?;
    let (old, new) = crate::user_config::set(spec, value)?;
    // Whatever is still invalid after the write, so a repaired key reports nothing.
    if let Ok(loaded) = load_reporting() {
        loaded
            .warnings()
            .iter()
            .for_each(|line| eprintln!("{line}"));
    }
    Ok(format!("{}: {old} -> {new}\n", spec.name))
}

fn set_project_key(key: &str, raw_value: &str) -> Result<String> {
    let spec = keys::spec(key)?;
    let value = spec.parse(raw_value)?;
    let root = project_root().context("--project requires a git working tree")?;
    set_scoped(&root, ConfigScope::Project, spec, &value)?;
    Ok(format!("{}: project configuration updated\n", spec.name))
}

fn project_root() -> Option<PathBuf> {
    toplevel(&std::env::current_dir().ok()?).ok()
}

fn current_workspace() -> Result<Option<Workspace>> {
    match project_root() {
        Some(root) => Workspace::open(&root),
        None => Ok(None),
    }
}

fn workspace_for_report() -> Option<Workspace> {
    match current_workspace() {
        Ok(workspace) => workspace,
        Err(error) => {
            tracing::warn!(
                "could not load project configuration, showing user and default values: {error:#}"
            );
            None
        }
    }
}

fn effective_value(
    config: &UserConfig,
    workspace: Option<&Workspace>,
    spec: &KeySpec,
) -> Result<(ConfigValue, Option<ConfigScope>)> {
    if let Some(workspace) = workspace.filter(|workspace| workspace.shadows(spec)) {
        return Ok((workspace.value_of(spec)?, Some(ConfigScope::Project)));
    }
    let (value, origin) = config.value_of(spec);
    Ok((value, (origin == Origin::Set).then_some(ConfigScope::User)))
}

/// `loom config --list` — every key, its resolved value and origin,
/// column-aligned, and a waiting figure after the origin of a key that has one.
fn list() -> Result<String> {
    let config = load_user_config()?;
    let workspace = workspace_for_report();
    let rows = keys::KEYS
        .iter()
        .map(|spec| {
            let (value, scope) = effective_value(&config, workspace.as_ref(), spec)?;
            let origin = match scope {
                Some(ConfigScope::Project) => "project: .loom/work/config.toml",
                Some(ConfigScope::User) => "user: ~/.loom/config.toml",
                None => "default",
            };
            let figure = crate::plan_stats::waits::figure_for(spec.name, workspace.as_ref());
            Ok((spec.name, value.to_string(), origin, figure))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(render_list(&rows))
}

fn render_list(rows: &[(&str, String, &str, Option<String>)]) -> String {
    let key_width = rows.iter().map(|(k, ..)| k.len()).max().unwrap_or(0);
    let value_width = rows.iter().map(|(_, v, ..)| v.len()).max().unwrap_or(0);
    let origin_width = rows
        .iter()
        .map(|(_, _, origin, _)| origin.len())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    for (key, value, origin, figure) in rows {
        match figure {
            Some(figure) => out.push_str(&format!(
                "{key:key_width$}  {value:value_width$}  {origin:origin_width$}  {figure}\n"
            )),
            None => out.push_str(&format!(
                "{key:key_width$}  {value:value_width$}  {origin}\n"
            )),
        }
    }
    out
}

/// `loom config --print` (also the no-flags default) — the resolved config as
/// TOML.
fn print_resolved() -> Result<String> {
    let config = load_user_config()?;
    let workspace = workspace_for_report();
    resolved_toml(&config, workspace.as_ref())
}

fn resolved_toml(config: &UserConfig, workspace: Option<&Workspace>) -> Result<String> {
    let text = config.to_toml_string();
    let Some(workspace) = workspace else {
        return Ok(text);
    };
    let mut doc: toml_edit::DocumentMut =
        text.parse().context("could not render resolved config")?;
    for spec in keys::KEYS.iter().filter(|spec| workspace.shadows(spec)) {
        let value = workspace.value_of(spec)?;
        insert_key(&mut doc, spec.section, spec.field, value.to_toml_edit())?;
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod ceilings_contract_tests;
