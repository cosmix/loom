//! The files that configure and register loom's guards, and which of them a
//! path reaches.
//!
//! Paths are compared as text first. Links are resolved only for a path that
//! mentions one of the names involved, or that is itself a link the call writes
//! through, so an ordinary call reads nothing from disk.

use std::cell::OnceCell;
use std::fs;
use std::path::{Component, Path, PathBuf};

use super::super::super::registry::interest::normalized;
use super::super::sensitive::shell;
use super::paths::{entry_form, is_build_output, is_link, overlap, real, same, Overlap};
use crate::assets::install::InstallPaths;
use crate::fs::permissions::{agy_hooks_dir, agy_hooks_file, loom_binary};
use crate::user_config::config_path;

/// Text found in every protected path, or in the name of a likely link to one.
const NEEDLES: &[&str] = &[
    "loom", "claude", "codex", "gemini", "config", "hooks", "settings",
];

/// A settings file people do ask agents to edit: judged by the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shared {
    Claude,
    ClaudeLocal,
    Codex,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    /// A directory closed with everything below it.
    Tree,
    Shared(Shared),
}

struct Surface {
    path: PathBuf,
    kind: Kind,
}

/// What a call does to the path it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Touch {
    /// The final link is followed: removing or moving a link leaves its target.
    follows: bool,
    /// The word is certainly a file written, so it is worth asking whether it
    /// is a link even when its name says nothing.
    writes: bool,
    /// What lies below the path is reached too.
    holds: bool,
}

impl Touch {
    /// An operand of a command that may write it.
    pub(super) const NAMED: Touch = Touch {
        follows: true,
        writes: false,
        holds: false,
    };
    /// A file the call writes.
    pub(super) const WRITTEN: Touch = Touch {
        writes: true,
        ..Touch::NAMED
    };
    /// A directory entry removed, moved or replaced.
    pub(super) const ENTRY: Touch = Touch {
        follows: false,
        ..Touch::NAMED
    };

    pub(super) fn holding(self, holds: bool) -> Touch {
        Touch { holds, ..self }
    }
}

/// One protected path a call reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub(super) path: String,
    /// The shared settings file, with its path when that is known.
    pub(super) shared: Option<(Shared, Option<PathBuf>)>,
}

pub(super) struct Surfaces {
    home: Option<PathBuf>,
    list: Vec<Surface>,
    /// Each surface with its links resolved, and the loom binary.
    resolved: OnceCell<Vec<(PathBuf, Kind)>>,
}

impl Surfaces {
    pub(super) fn new(home: Option<String>) -> Self {
        let home = home.map(PathBuf::from).filter(|home| home.is_absolute());
        let mut list = home.as_deref().map(below_home).unwrap_or_default();
        // Elsewhere than below the home directory when `LOOM_HOME` is set.
        if let Ok(path) = config_path() {
            if !list.iter().any(|surface| surface.path == path) {
                let kind = Kind::File;
                list.push(Surface { path, kind });
            }
        }
        Surfaces {
            home,
            list,
            resolved: OnceCell::new(),
        }
    }

    /// Whether `text` could name a protected path or a directory holding one.
    pub(super) fn concerns(&self, text: &str) -> bool {
        let text = normalized(text);
        let root = self.home.as_deref().and_then(|home| {
            let first = home.components().nth(1)?.as_os_str().to_str()?;
            Some(format!("/{}", first.to_ascii_lowercase()))
        });
        mentions(&text)
            || ["~", "..", "$home", "${home}"]
                .iter()
                .any(|start| text.contains(start))
            || root.is_some_and(|root| text.contains(&root))
    }

    /// Whether `dir` lies in a place whose relative names could be protected.
    pub(super) fn concerns_dir(&self, dir: &Path) -> bool {
        mentions(&dir.to_string_lossy())
            || self
                .home
                .as_deref()
                .is_some_and(|home| home.starts_with(dir))
    }

    /// The protected paths `text` reaches from `dir`. `partial` text is what is
    /// left of a word holding a command substitution.
    pub(super) fn reached(
        &self,
        dir: Option<&Path>,
        text: &str,
        partial: bool,
        touch: Touch,
    ) -> Vec<Found> {
        let text = self.expand(dir, text);
        let forms = shell::absolute_forms(dir, &text);
        if partial || text.contains('$') || forms.is_empty() {
            return self.by_ending(&text);
        }
        let found: Vec<Found> = forms
            .iter()
            .flat_map(|path| self.at(path, touch.holds))
            .collect();
        let Some(written) = forms.last().filter(|_| found.is_empty()) else {
            return found;
        };
        if !(mentions(&written.to_string_lossy()) || (touch.writes && is_link(written))) {
            return found;
        }
        self.resolve();
        let entry = entry_form(written);
        let target = touch.follows.then(|| real(written));
        entry
            .into_iter()
            .chain(target)
            .flat_map(|path| self.at(&path, touch.holds))
            .collect()
    }

    /// The path `text` names from `dir`, when it is known.
    pub(super) fn path(&self, dir: Option<&Path>, text: &str) -> Option<PathBuf> {
        let text = self.expand(dir, text);
        let known = !text.contains('$');
        shell::absolute_forms(dir, &text).pop().filter(|_| known)
    }

    /// The closed paths below `dir`, relative to it.
    pub(super) fn closed_below(&self, dir: &Path) -> Vec<PathBuf> {
        self.resolve();
        self.all()
            .filter(|(_, kind)| !matches!(kind, Kind::Shared(_)))
            .filter_map(|(path, _)| path.strip_prefix(dir).ok().map(Path::to_path_buf))
            .collect()
    }

    /// The protected paths below the home directory, as their components: code
    /// may join them one by one.
    pub(super) fn pieces(&self) -> impl Iterator<Item = (Vec<&str>, Found)> + '_ {
        self.list.iter().filter_map(|surface| {
            let below = surface.path.strip_prefix(self.home.as_deref()?).ok()?;
            let pieces = below.iter().filter_map(|part| part.to_str()).collect();
            Some((pieces, found(&surface.path, surface.kind)))
        })
    }

    /// Protected paths told by the end of a `text` whose start is unknown. A
    /// `.codex` directory is left out: a project may keep one of its own.
    pub(super) fn by_ending(&self, text: &str) -> Vec<Found> {
        let parts: Vec<&str> = text.split('/').filter(|part| !part.is_empty()).collect();
        let closed = self.pieces().filter(|(pieces, found)| {
            let tree = pieces.ends_with(&["hooks", "loom"]);
            found.shared.is_none()
                && *pieces != [".codex", "hooks.json"]
                && if tree {
                    parts.windows(pieces.len()).any(|part| part == *pieces)
                } else {
                    parts.ends_with(pieces)
                }
        });
        let shared = project_settings(Path::new(text)).map(|kind| Found {
            path: text.to_owned(),
            shared: Some((kind, None)),
        });
        closed.map(|(_, found)| found).chain(shared).collect()
    }

    fn all(&self) -> impl Iterator<Item = (&Path, Kind)> {
        let resolved = self.resolved.get().into_iter().flatten();
        self.list
            .iter()
            .map(|surface| (surface.path.as_path(), surface.kind))
            .chain(resolved.map(|(path, kind)| (path.as_path(), *kind)))
    }

    fn resolve(&self) {
        self.resolved.get_or_init(|| {
            let forms = |surface: &Surface| {
                let target = real(&surface.path);
                entry_form(&surface.path).into_iter().chain([target])
            };
            // The binary is here because finding it reads the disk.
            let binary = loom_binary().ok().filter(|path| !is_build_output(path));
            self.list
                .iter()
                .flat_map(|surface| forms(surface).map(|path| (path, surface.kind)))
                .chain(binary.map(|path| (real(&path), Kind::File)))
                .collect()
        });
    }

    /// The protected paths at `path`, and with `holds` those that exist below it.
    fn at(&self, path: &Path, holds: bool) -> Vec<Found> {
        if holds || mentions(&path.to_string_lossy()) {
            self.resolve();
        }
        let mut hits: Vec<Found> = self
            .all()
            .filter(|(surface, kind)| match overlap(path, surface) {
                Overlap::Same => true,
                Overlap::Below => *kind == Kind::Tree,
                Overlap::Above => holds && fs::symlink_metadata(surface).is_ok(),
                Overlap::None => false,
            })
            .map(|(surface, kind)| found(surface, kind))
            .collect();
        let own = project_settings(path).map(|kind| (path.to_path_buf(), kind));
        let held = ["settings.json", "settings.local.json"]
            .iter()
            .map(|name| path.join(name))
            .filter(|_| holds)
            .filter_map(|file| Some((project_settings(&file)?, file)))
            .filter(|(_, file)| file.exists())
            .map(|(kind, file)| (file, kind));
        hits.extend(
            own.into_iter()
                .chain(held)
                .map(|(file, kind)| found(&file, Kind::Shared(kind))),
        );
        hits
    }

    fn expand(&self, dir: Option<&Path>, text: &str) -> String {
        let after = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| text.strip_prefix(name))
                .filter(|tail| tail.is_empty() || tail.starts_with('/'))
        };
        let home = after(&["~", "$HOME", "${HOME}"]).zip(self.home.as_deref());
        let pwd = after(&["$PWD", "${PWD}"]).zip(dir);
        home.or(pwd).map_or(text.to_owned(), |(tail, start)| {
            format!("{}{tail}", start.display())
        })
    }
}

fn below_home(home: &Path) -> Vec<Surface> {
    let roots = InstallPaths {
        claude_dir: home.join(".claude"),
        codex_dir: home.join(".codex"),
        gemini_dir: home.join(".gemini"),
    };
    [
        (home.join(".loom/config.toml"), Kind::File),
        (roots.claude_hooks_dir(), Kind::Tree),
        (roots.codex_dir.join("hooks/loom"), Kind::Tree),
        (agy_hooks_dir(&roots.gemini_dir), Kind::Tree),
        (roots.codex_dir.join("hooks.json"), Kind::File),
        (agy_hooks_file(&roots.gemini_dir), Kind::File),
        (
            roots.claude_dir.join("settings.json"),
            Kind::Shared(Shared::Claude),
        ),
        (
            roots.claude_dir.join("settings.local.json"),
            Kind::Shared(Shared::ClaudeLocal),
        ),
        (
            roots.codex_dir.join("config.toml"),
            Kind::Shared(Shared::Codex),
        ),
    ]
    .into_iter()
    .map(|(path, kind)| Surface { path, kind })
    .collect()
}

fn found(path: &Path, kind: Kind) -> Found {
    Found {
        path: path.display().to_string(),
        shared: match kind {
            Kind::Shared(shared) => Some((shared, Some(path.to_path_buf()))),
            Kind::File | Kind::Tree => None,
        },
    }
}

/// The Claude Code settings file `path` is, in any directory.
fn project_settings(path: &Path) -> Option<Shared> {
    let mut parts = path.components().rev();
    let name = parts.next()?;
    let parent = parts.next()?;
    let is = |part, text: &str| same(part, Component::Normal(text.as_ref()));
    if !is(parent, ".claude") {
        return None;
    }
    if is(name, "settings.json") {
        return Some(Shared::Claude);
    }
    is(name, "settings.local.json").then_some(Shared::ClaudeLocal)
}

fn mentions(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    NEEDLES.iter().any(|needle| text.contains(needle))
}
