//! One entry of the user's extra or allow list: a glob over files, or a
//! directory with everything below it.

use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail, Result};
use glob::{MatchOptions, Pattern};

/// Names no sensible entry covers; one matching any of them matches everything.
const PROBE_NAMES: &[&str] = &["zq9probe", "zq9.zq7probe", ".zq9probe"];

const GLOB_OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: false,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// Without a `/` the glob is matched against one name. With one it is matched
/// against the whole path and every trailing run of whole components.
pub(super) struct Entry {
    /// The glob, and for an absolute one its spelling with links resolved: a
    /// path to judge may be written either way.
    patterns: Vec<Pattern>,
    /// The entry ended in `/` or `/**`: the glob names a directory, and
    /// everything below it is covered, at any depth.
    below: bool,
}

impl Entry {
    pub(super) fn parse(raw: &str) -> Result<Self> {
        // The list is split at commas, which would cut a brace list apart.
        if raw.contains(['{', '}']) {
            bail!("{raw:?} holds braces, which this list cannot express; write one glob per name, separated by commas");
        }
        if raw.split('/').any(|part| part == "..") {
            bail!("{raw:?} holds `..`, which matches no path; name the directory itself");
        }
        let home = dirs::home_dir();
        let expanded = match raw.strip_prefix("~/") {
            Some(rest) => {
                let home = home.as_deref().and_then(Path::to_str);
                let home = home.ok_or_else(|| anyhow!("{raw:?}: the home directory is unknown"))?;
                format!("{}/{rest}", Pattern::escape(home))
            }
            None => raw.trim_start_matches("./").to_owned(),
        };
        let (text, below) = directory(&expanded);
        let compile = |text: &str| {
            Pattern::new(text).map_err(|error| anyhow!("{raw:?} is not a valid glob: {error}"))
        };
        let mut entry = Entry {
            patterns: vec![compile(text)?],
            below,
        };
        if text.is_empty() || entry.matches_everything(home.as_deref()) {
            bail!("{raw:?} matches every file; name the files or the directory it is for");
        }
        if let Some(resolved) = resolved(text) {
            entry.patterns.push(compile(&resolved)?);
        }
        Ok(entry)
    }

    /// Everything, or everything in the home directory, projects included.
    fn matches_everything(&self, home: Option<&Path>) -> bool {
        [Some(Path::new("/zq9root")), home]
            .into_iter()
            .flatten()
            .flat_map(|root| PROBE_NAMES.iter().map(move |name| (root, name)))
            .any(|(root, name)| self.covers(&Spelled::of(&root.join("zq9dir").join(name))))
    }

    pub(super) fn covers(&self, path: &Spelled) -> bool {
        path.forms.iter().any(|form| {
            let last = form.parts.len().saturating_sub(1);
            let ends = if self.below {
                0..last
            } else {
                last..form.parts.len()
            };
            ends.into_iter()
                .any(|end| self.patterns.iter().any(|glob| form.run_matches(glob, end)))
        })
    }

    /// Whether the entry covers everything below some directory.
    pub(super) fn is_directory(&self) -> bool {
        self.below
    }

    /// The directory an absolute entry is looked for in: the longest one it
    /// spells out without a glob, above the file or directory it names.
    pub(super) fn starts_in(&self) -> Option<PathBuf> {
        let glob = self.patterns.last()?.as_str();
        let above = Path::new(glob).parent()?;
        let literal = |path: &&Path| !path.to_string_lossy().contains(['*', '?', '[']);
        let start = above.ancestors().find(literal)?;
        start.is_absolute().then(|| start.to_path_buf())
    }

    /// The glob, when it is one over bare names.
    pub(super) fn name_glob(&self) -> Option<&str> {
        let glob = self.patterns[0].as_str();
        (!self.below && !glob.contains('/')).then_some(glob)
    }

    /// Whether the directory `dir` lies on the way the entry spells out, as
    /// `node_modules` does for `node_modules/pkg/keys/`.
    pub(super) fn leads_into(&self, dir: &Spelled) -> bool {
        self.patterns.iter().any(|pattern| {
            let glob = pattern.as_str();
            let parts: Vec<&str> = glob.split('/').filter(|part| !part.is_empty()).collect();
            let most = parts.len() - usize::from(!self.below);
            dir.forms.iter().any(|form| {
                let names = form.names();
                if glob.starts_with('/') {
                    return form.whole && names.len() <= most && begins(&parts, &names);
                }
                (1..=most.min(names.len()))
                    .any(|count| begins(&parts, &names[names.len() - count..]))
            })
        })
    }
}

/// `glob` without the ending that makes it a directory, and without a leading
/// `**/`, which a trailing run implies.
fn directory(glob: &str) -> (&str, bool) {
    let mut text = glob;
    while let Some(rest) = text.strip_suffix("/**").or_else(|| text.strip_suffix('/')) {
        text = rest;
    }
    let below = text.len() < glob.len();
    while let Some(rest) = text.strip_prefix("**/") {
        text = rest;
    }
    (text, below)
}

/// The absolute glob `text` with the links in its literal start resolved, when
/// that differs.
fn resolved(text: &str) -> Option<String> {
    if !text.starts_with('/') {
        return None;
    }
    let literal = |path: &Path| !path.to_string_lossy().contains(['*', '?', '[']);
    let start = Path::new(text)
        .ancestors()
        .find(|path| literal(path) && path.exists())?;
    let rest = Path::new(text).strip_prefix(start).ok()?.to_str()?;
    let real = start.canonicalize().ok()?;
    if real == start {
        return None;
    }
    let real = Pattern::escape(real.to_str()?);
    Some(if rest.is_empty() {
        real
    } else {
        format!("{real}/{rest}")
    })
}

/// Whether each of `names` matches the glob part in its place. Past a `**`
/// any name may follow.
fn begins(parts: &[&str], names: &[&str]) -> bool {
    for (part, name) in parts.iter().zip(names) {
        if *part == "**" {
            return true;
        }
        if !Pattern::new(part).is_ok_and(|part| part.matches_with(name, GLOB_OPTIONS)) {
            return false;
        }
    }
    true
}

/// A path as the entries read it.
pub(super) struct Spelled {
    forms: Vec<Form>,
}

struct Form {
    text: String,
    /// Where each component lies in `text`.
    parts: Vec<Range<usize>>,
    /// `text` is the whole path.
    whole: bool,
}

impl Spelled {
    /// `path`, and for one in a stage worktree the path it has in the main
    /// tree: an entry naming the project's directory holds in its stages too.
    pub(super) fn of(path: &Path) -> Self {
        // A run holding `..` does not name the directories it spells, so only
        // the components after the last one take part.
        let mut names = Vec::new();
        let mut whole = true;
        for component in path.components() {
            match component {
                Component::Normal(name) => names.push(name.to_string_lossy()),
                Component::ParentDir => {
                    whole = false;
                    names.clear();
                }
                _ => {}
            }
        }
        let absolute = whole && path.is_absolute();
        let mut forms = vec![Form::new(&names, whole, absolute)];
        let stage = names.iter().position(|name| name == super::WORKTREES_DIR);
        if let Some(at) = stage.filter(|at| at + 2 < names.len()) {
            names.drain(at..at + 2);
            forms.push(Form::new(&names, whole, absolute));
        }
        Spelled { forms }
    }
}

impl Form {
    fn new(names: &[std::borrow::Cow<str>], whole: bool, absolute: bool) -> Self {
        let mut text = String::new();
        let mut parts = Vec::with_capacity(names.len());
        for name in names {
            if absolute || !text.is_empty() {
                text.push('/');
            }
            let start = text.len();
            text.push_str(name);
            parts.push(start..text.len());
        }
        Form { text, parts, whole }
    }

    fn names(&self) -> Vec<&str> {
        self.parts
            .iter()
            .map(|part| &self.text[part.clone()])
            .collect()
    }

    /// Whether `glob` matches a run of components ending with the one at `end`.
    fn run_matches(&self, glob: &Pattern, end: usize) -> bool {
        let stop = self.parts[end].end;
        let matches = |start: usize| glob.matches_with(&self.text[start..stop], GLOB_OPTIONS);
        if !glob.as_str().contains('/') {
            return matches(self.parts[end].start);
        }
        (self.whole && matches(0)) || self.parts[..=end].iter().any(|part| matches(part.start))
    }
}
