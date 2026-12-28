// `crate::claude` also exists; an unqualified `claude::` inside this module
// resolves to the sibling below, not to it.
mod claude;
mod doctrine;
mod resolve;
#[cfg(test)]
pub(crate) mod test_env;
// `pub(in crate::assets)`: the symlink-escape regression test in
// `assets::tests` calls `place_skill` directly with a synthetic asset table.
pub(in crate::assets) mod placement;

use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::completions;
use crate::fs::permissions::{install_loom_hooks_to, AgyInstall};
use crate::skills::{keyword_index::execute_in_agent_dir, SkillLayout, CATALOG_DIR_NAME};

pub(super) use doctrine::install_doctrine;
pub(crate) use placement::codex_skill_dir_names;
pub use placement::SkillCounts;
pub use resolve::{claude_hooks_dir, claude_hooks_dir_text, default_paths, try_claude_hooks_dir};

#[derive(Debug)]
pub struct InstallPaths {
    pub claude_dir: PathBuf,
    pub codex_dir: PathBuf,
    /// agy's root, which it shares with the Gemini CLI.
    pub gemini_dir: PathBuf,
}

#[derive(Debug)]
pub struct InstallReport {
    pub agents: usize,
    pub commands: usize,
    pub pruned_agents: Vec<PathBuf>,
    pub hooks: usize,
    pub codex_hooks: usize,
    /// agy's hooks file and the scripts installed for it.
    pub agy_hooks: AgyInstall,
    pub claude_skills: SkillCounts,
    pub codex_skills: SkillCounts,
    pub agy_skills: SkillCounts,
    pub backups: Vec<PathBuf>,
    pub layout: SkillLayout,
}

/// Place every embedded asset into the supplied Claude, Codex and agy directories.
///
/// A failure between skill placement and `write_layout` leaves the recorded
/// layout stale: the tree has already moved to the new layout, but the next
/// run without `--skills` reads the old record and moves it back rather than
/// forward; placement is idempotent, so nothing is corrupted, but the
/// requested layout can silently revert.
pub fn install_all(
    paths: &InstallPaths,
    layout: Option<SkillLayout>,
    refresh_completions: bool,
) -> Result<InstallReport> {
    ensure_distinct_dirs(paths)?;
    doctrine::check_destinations(paths)?;
    AgyInstall::check_destination(&paths.gemini_dir)?;
    let layout = layout.unwrap_or_else(|| SkillLayout::read(&paths.claude_dir));
    let (agents, commands, mut backups, pruned_agents) = claude::install_files(
        &paths.claude_dir,
        crate::assets::CLAUDE_AGENTS,
        crate::assets::CLAUDE_COMMANDS,
    )?;
    let hooks = install_loom_hooks_to(&paths.claude_hooks_dir())?;
    let codex_hooks = crate::fs::permissions::install_codex_hooks_to(&paths.codex_dir)?;
    let [claude_skills, codex_skills, agy_skills] = install_client_skills(paths, layout)?;
    // After the skills: agy's hooks include the keyword index built from them.
    let agy_hooks = crate::fs::permissions::install_agy_hooks_to(&paths.gemini_dir)?;
    backups.extend(install_doctrine(paths)?);
    claude::write_layout(&paths.claude_dir, layout)?;
    execute_in_agent_dir(&paths.claude_dir, false)?;
    execute_in_agent_dir(&paths.codex_dir, false)?;
    if refresh_completions {
        let home = dirs::home_dir().context("Failed to determine home directory")?;
        completions::install::refresh_existing_in(&home)?;
    }
    Ok(InstallReport {
        agents,
        commands,
        pruned_agents,
        hooks,
        codex_hooks,
        agy_hooks,
        claude_skills,
        codex_skills,
        agy_skills,
        backups,
        layout,
    })
}

/// Install the skills of every client, in the order Claude, Codex, agy. Codex
/// and agy also get loom's slash commands as skills; Claude has the commands.
fn install_client_skills(paths: &InstallPaths, layout: SkillLayout) -> Result<[SkillCounts; 3]> {
    use crate::assets::{Asset, AGY_SKILLS, CODEX_SKILLS, COMMAND_SKILLS, SKILLS};
    let install = |root: &Path, skills_dir: &Path, own: &[&[Asset]]| {
        let catalog_dir = root.join(CATALOG_DIR_NAME);
        placement::install_skills(skills_dir, &catalog_dir, SKILLS, &own.concat(), layout)
    };
    let (claude, codex) = (&paths.claude_dir, &paths.codex_dir);
    Ok([
        install(claude, &claude.join("skills"), &[])?,
        install(
            codex,
            &codex.join("skills"),
            &[CODEX_SKILLS, COMMAND_SKILLS],
        )?,
        install(
            &paths.gemini_dir,
            &paths.agy_skills_dir(),
            &[AGY_SKILLS, COMMAND_SKILLS],
        )?,
    ])
}

/// Reject two client directories that resolve to the same place: the second
/// tree's install would silently overwrite the first's. The skills directories
/// are compared too, since a link from one client's to another's would replace
/// that client's `loom-skills` loader.
fn ensure_distinct_dirs(paths: &InstallPaths) -> Result<()> {
    let (claude, codex) = (&paths.claude_dir, &paths.codex_dir);
    let (claude_skills, codex_skills) = (claude.join("skills"), codex.join("skills"));
    let agy_skills = paths.agy_skills_dir();
    // A dangling link does not canonicalize, so it could point at a skills
    // directory this same install is about to create.
    for skills in [&claude_skills, &codex_skills, &agy_skills] {
        ensure_not_dangling_symlink(skills)?;
    }
    for (first, second) in [
        (claude, codex),
        (claude, &paths.gemini_dir),
        (codex, &paths.gemini_dir),
        (&claude_skills, &codex_skills),
        (&claude_skills, &agy_skills),
        (&codex_skills, &agy_skills),
    ] {
        let same = match (first.canonicalize(), second.canonicalize()) {
            (Ok(first), Ok(second)) => first == second,
            _ => first == second,
        };
        ensure!(
            !same,
            "Installation directories {} and {} are the same directory; each client needs its own",
            first.display(),
            second.display()
        );
    }
    Ok(())
}

/// Preserve every differing unmarked asset. Its previous installed bytes are
/// unknown, so even a later divergence may be an operator edit.
fn back_up_asset(dest: &Path) -> Result<PathBuf> {
    let mut input =
        fs::File::open(dest).with_context(|| format!("Failed to open {}", dest.display()))?;
    let mode = input
        .metadata()
        .with_context(|| format!("Failed to inspect {}", dest.display()))?
        .permissions()
        .mode()
        & 0o777;
    let base = backup_path(dest)?;
    for suffix in 0_u64.. {
        let backup = if suffix == 0 {
            base.clone()
        } else {
            let mut name = base.as_os_str().to_os_string();
            name.push(format!(".{suffix}"));
            PathBuf::from(name)
        };
        let mut output = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&backup)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("Failed to create {}", backup.display()))
            }
        };
        // The create mode above is narrowed by the umask; this restores any
        // bits it removed, so the backup is never wider or narrower than the source.
        let result = std::io::copy(&mut input, &mut output)
            .and_then(|_| output.set_permissions(fs::Permissions::from_mode(mode)));
        if let Err(error) = result {
            let _ = fs::remove_file(&backup);
            return Err(error).with_context(|| format!("Failed to back up {}", dest.display()));
        }
        return Ok(backup);
    }
    unreachable!()
}

/// Refuse a `dest` that is a symlink whose target no longer exists.
///
/// Reading or writing through it would follow the link and land outside the
/// tree loom was asked to install into - `fs::read`/`fs::write` do not
/// distinguish that from a plain missing file, so without this check a
/// dangling link would silently create a file at the link's target, with no
/// backup taken and nothing reported. Shared by the doctrine files
/// (`doctrine.rs`) and `claude::write_assets`, so both refuse it with
/// the same message.
pub(crate) fn ensure_not_dangling_symlink(dest: &Path) -> Result<()> {
    let Some(metadata) = placement::symlink_metadata(dest)? else {
        return Ok(());
    };
    if metadata.is_symlink() && !dest.exists() {
        let target = fs::read_link(dest)
            .with_context(|| format!("Failed to read the symlink {}", dest.display()))?;
        bail!(
            "{} is a symlink to {}, which does not exist; repoint or remove it, then reinstall",
            dest.display(),
            target.display()
        );
    }
    Ok(())
}

fn backup_path(dest: &Path) -> Result<PathBuf> {
    let name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .context("Managed asset destination has no UTF-8 file name")?;
    let timestamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    Ok(dest.with_file_name(format!("{name}.bak.{timestamp}")))
}
