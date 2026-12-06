use std::path::Path;

use crate::planning::{kinds::DocKind, paths::check_relpath_syntax, project::Project};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    Feature(String),
    Plan(String),
}

pub fn scope_of(project: &Project, rel: &Path) -> Option<Scope> {
    let path = check_relpath_syntax(rel.to_str()?, &project.tree.docs_root).ok()?;
    let kind = &project.tree.get(&path)?.kind;
    if let Some(feature) = kind.feature() {
        return Some(Scope::Feature(feature.to_owned()));
    }
    match kind {
        DocKind::Plan { slug, .. } => Some(Scope::Plan(slug.clone())),
        DocKind::Brief { slug } => {
            let plan = project.tree.plan(slug)?;
            Some(match &plan.feature {
                Some(feature) => Scope::Feature(feature.clone()),
                None => Scope::Plan(plan.slug.clone()),
            })
        }
        _ => None,
    }
}
