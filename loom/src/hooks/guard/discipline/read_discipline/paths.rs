use std::fs;
use std::path::{Path, PathBuf};

use super::Context;

pub(in crate::hooks::guard::discipline) fn resolve(ctx: &Context, path: &str) -> Option<PathBuf> {
    if Path::new(path).is_absolute() {
        Some(path.into())
    } else if path.is_empty() {
        None
    } else {
        Some(
            ctx.process_dir()?
                .join(path.strip_prefix("./").unwrap_or(path)),
        )
    }
}

/// Canonicalize the directory while keeping the final component as supplied.
pub(super) fn absolute(path: &Path) -> Option<String> {
    let dir = fs::canonicalize(path.parent()?).ok()?;
    Some(dir.join(path.file_name()?).to_str()?.to_owned())
}

pub(super) fn skip_extension(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "bmp"
                | "ico"
                | "svg"
                | "pdf"
                | "zip"
                | "gz"
                | "tar"
                | "bz2"
                | "xz"
                | "zst"
                | "wasm"
                | "so"
                | "dylib"
                | "dll"
                | "exe"
                | "bin"
                | "o"
                | "a"
                | "class"
                | "jar"
                | "mp3"
                | "mp4"
                | "mov"
                | "avi"
                | "ttf"
                | "otf"
                | "woff"
                | "woff2"
        )
    })
}

pub(super) fn is_skill(ctx: &Context, path: &str) -> bool {
    let has_skill = |rest: &str| rest.ends_with("/SKILL.md");
    let standard = [
        ".claude/loom-skill-catalog/",
        ".claude/skills/",
        ".codex/loom-skill-catalog/",
        ".codex/skills/",
        ".agents/skills/",
    ];
    standard.iter().any(|root| {
        path.split_once(root)
            .is_some_and(|(_, rest)| has_skill(rest))
    }) || ctx.var("CODEX_HOME").is_some_and(|root| {
        let root = root.strip_suffix('/').unwrap_or(&root);
        path.strip_prefix(root).is_some_and(|rest| {
            ["/skills/", "/loom-skill-catalog/"]
                .iter()
                .any(|dir| rest.strip_prefix(dir).is_some_and(has_skill))
        })
    })
}

pub(super) fn is_index(path: &str) -> bool {
    path == "doc/loom/knowledge/INDEX.md" || path.ends_with("/doc/loom/knowledge/INDEX.md")
}

pub(super) fn is_tier1(path: &str) -> bool {
    path.rsplit_once("doc/loom/knowledge/")
        .is_some_and(|(_, rest)| !rest.contains('/') && rest.ends_with(".md"))
}

pub(super) fn gate_exempt(ctx: &Context, path: &str, resolved: &Path) -> bool {
    control_input(ctx, path)
        || (!Path::new(path).is_absolute()
            && absolute(resolved).is_some_and(|path| control_input(ctx, &path)))
}

fn control_input(ctx: &Context, path: &str) -> bool {
    path.starts_with(".loom/")
        || path.contains("/.loom/")
        || path.starts_with("doc/plans/")
        || path.contains("/doc/plans/")
        || ctx.var("LOOM_WORK_DIR").is_some_and(|work| {
            let work = work.strip_suffix('/').unwrap_or(&work);
            !work.is_empty()
                && path
                    .strip_prefix(work)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
}
