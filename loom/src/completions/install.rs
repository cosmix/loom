use anyhow::{anyhow, Context, Result};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Detect the user's shell from $SHELL environment variable
pub fn detect_shell() -> Result<super::generator::Shell> {
    let shell_path = std::env::var("SHELL")
        .context("$SHELL not set — specify shell explicitly: loom completions --install bash")?;

    let shell_name = std::path::Path::new(&shell_path)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| anyhow!("Could not parse $SHELL: {shell_path}"))?;

    shell_name.parse()
}

fn home_dir() -> Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .context("Could not determine home directory: $HOME not set")
}

/// Get the appropriate installation path for a shell's completions
pub fn install_path(shell: super::generator::Shell) -> Result<PathBuf> {
    use super::generator::Shell;

    match shell {
        Shell::Bash => {
            let data_dir = match std::env::var_os("XDG_DATA_HOME") {
                Some(path) => PathBuf::from(path),
                None => return Ok(default_install_path(&home_dir()?, shell)),
            };
            Ok(data_dir.join("bash-completion/completions/loom"))
        }
        Shell::Zsh => zsh_install_path(),
        Shell::Fish => {
            let config_dir = match std::env::var_os("XDG_CONFIG_HOME") {
                Some(path) => PathBuf::from(path),
                None => return Ok(default_install_path(&home_dir()?, shell)),
            };
            Ok(config_dir.join("fish/completions/loom.fish"))
        }
    }
}

fn default_install_path(home: &Path, shell: super::generator::Shell) -> PathBuf {
    use super::generator::Shell;

    match shell {
        Shell::Bash => home.join(".local/share/bash-completion/completions/loom"),
        Shell::Zsh => home.join(".zfunc/_loom"),
        Shell::Fish => home.join(".config/fish/completions/loom.fish"),
    }
}

/// Find the best zsh install path: prefer an existing writable fpath dir,
/// fall back to ~/.zfunc (and configure .zshrc to include it).
fn zsh_install_path() -> Result<PathBuf> {
    // Check existing fpath dirs for a writable one
    if let Ok(fpath) = std::env::var("FPATH") {
        for dir in fpath.split(':') {
            let p = Path::new(dir);
            if p.is_dir() && is_writable(p) {
                return Ok(p.join("_loom"));
            }
        }
    }

    // No writable fpath dir found — use ~/.zfunc (will be configured in .zshrc)
    let home = home_dir()?;
    Ok(default_install_path(&home, super::generator::Shell::Zsh))
}

#[path = "install/refresh.rs"]
mod refresh;
pub use refresh::refresh_existing_in;

/// Check if a directory is writable by attempting to create a temp file.
fn is_writable(dir: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".loom_write_probe-")
        .tempfile_in(dir)
        .is_ok()
}

/// Install completions to the system location
pub fn install(shell: super::generator::Shell) -> Result<()> {
    use super::generator::Shell;

    let path = install_path(shell)?;
    // Resolve every prerequisite before creating or writing any file. Bash and
    // zsh may need to update an rc file after the completion is installed.
    let home = match shell {
        Shell::Bash | Shell::Zsh => Some(home_dir()?),
        Shell::Fish => None,
    };

    write_completion_file(shell, &path)?;
    integrate_shell_rc(shell, home.as_deref(), &path)?;
    print_post_install(shell, &path);

    Ok(())
}

fn write_completion_file(shell: super::generator::Shell, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory: {}", parent.display()))?;
    }

    let content = completion_content(shell);

    if path.exists() {
        eprintln!("Updating existing completions at: {}", path.display());
    }

    std::fs::write(path, content)
        .with_context(|| format!("Failed to write completions to: {}", path.display()))?;

    eprintln!(
        "Installed {} completions to: {}",
        shell_name(shell),
        path.display()
    );

    Ok(())
}

fn integrate_shell_rc(
    shell: super::generator::Shell,
    home: Option<&Path>,
    path: &Path,
) -> Result<()> {
    use super::generator::Shell;

    match shell {
        Shell::Zsh => {
            let home = home.context("zsh installation requires $HOME")?;
            if path.starts_with(home.join(".zfunc")) {
                ensure_zshrc_fpath(home)?;
            }
        }
        Shell::Bash => {
            ensure_bashrc_completion(home.context("bash installation requires $HOME")?, path)?;
        }
        Shell::Fish => {}
    }

    Ok(())
}

const RC_MARKER: &str = "# loom completions";

fn quote_bash_path(path: &Path) -> Result<String> {
    let path = path
        .to_str()
        .with_context(|| format!("Completion path is not valid UTF-8: {}", path.display()))?;
    Ok(shell_escape::escape(Cow::Borrowed(path)).into_owned())
}

/// Ensure ~/.bashrc sources the completion file if bash-completion isn't auto-loading it.
fn ensure_bashrc_completion(home: &Path, completion_path: &Path) -> Result<()> {
    let bashrc = home.join(".bashrc");

    let existing = if bashrc.exists() {
        std::fs::read_to_string(&bashrc)
            .with_context(|| format!("Failed to read {}", bashrc.display()))?
    } else {
        String::new()
    };

    if existing.contains(RC_MARKER) {
        return Ok(());
    }

    // If bash-completion is loaded, the XDG dir is auto-sourced — no edit needed
    if existing.contains("bash_completion") || existing.contains("bash-completion") {
        return Ok(());
    }

    let quoted_path = quote_bash_path(completion_path)?;
    let snippet = format!("\n{RC_MARKER}\n[ -f {quoted_path} ] && source {quoted_path}\n");

    let updated = format!("{existing}{snippet}");
    std::fs::write(&bashrc, updated)
        .with_context(|| format!("Failed to write {}", bashrc.display()))?;

    eprintln!("Configured ~/.bashrc to source loom completions.");
    Ok(())
}

/// Ensure ~/.zshrc has fpath and compinit configured for ~/.zfunc.
fn ensure_zshrc_fpath(home: &Path) -> Result<()> {
    let zshrc = home.join(".zshrc");

    let existing = if zshrc.exists() {
        std::fs::read_to_string(&zshrc)
            .with_context(|| format!("Failed to read {}", zshrc.display()))?
    } else {
        String::new()
    };

    // Already configured (by us or manually)
    if existing.contains(RC_MARKER) {
        return Ok(());
    }

    // Check if fpath already includes ~/.zfunc
    if existing.contains("~/.zfunc") || existing.contains("$HOME/.zfunc") {
        eprintln!("~/.zfunc already referenced in .zshrc, skipping configuration.");
        return Ok(());
    }

    let snippet =
        format!("\n{RC_MARKER}\nfpath=(~/.zfunc $fpath)\nautoload -Uz compinit && compinit\n");

    // Append before any existing compinit call if possible, otherwise just append
    let updated = if let Some(pos) = existing.find("autoload -Uz compinit") {
        // Insert fpath line before the existing compinit
        let (before, after) = existing.split_at(pos);
        format!("{before}{RC_MARKER}\nfpath=(~/.zfunc $fpath)\n{after}")
    } else {
        format!("{existing}{snippet}")
    };

    std::fs::write(&zshrc, updated)
        .with_context(|| format!("Failed to write {}", zshrc.display()))?;

    eprintln!("Configured ~/.zshrc to load completions from ~/.zfunc.");

    Ok(())
}

fn completion_content(shell: super::generator::Shell) -> &'static str {
    use super::generator::Shell;

    match shell {
        Shell::Bash => super::scripts::BASH_COMPLETION,
        Shell::Zsh => super::scripts::ZSH_COMPLETION,
        Shell::Fish => super::scripts::FISH_COMPLETION,
    }
}

fn shell_name(shell: super::generator::Shell) -> &'static str {
    use super::generator::Shell;

    match shell {
        Shell::Bash => "bash",
        Shell::Zsh => "zsh",
        Shell::Fish => "fish",
    }
}

fn print_post_install(shell: super::generator::Shell, _path: &Path) {
    use super::generator::Shell;

    match shell {
        Shell::Fish => {
            eprintln!("\nCompletions are active immediately in new fish sessions.");
        }
        _ => {
            eprintln!("\nRestart your shell to activate completions.");
        }
    }
}

#[cfg(test)]
#[path = "install/tests.rs"]
mod tests;
