use super::*;
use crate::fs::safe_read::is_not_found;
use crate::git::runner::run_git_checked;
use crate::plan_server::live::text::diff::hunks;

struct Destination {
    text: String,
    spans: Vec<AuthorSpan>,
    git_author: Option<String>,
}

impl Versions {
    pub fn owns(&self, path: &Path, id: &VersionId) -> Result<bool> {
        if store::blob_path(&self.records, path, id)?.is_some() {
            return Ok(true);
        }
        git::owns_branch_commit(&self.root, path, id)
    }

    pub fn changed_since(&self, path: &Path, id: &VersionId) -> Result<bool> {
        ensure!(self.owns(path, id)?, "no such document version");
        Ok(self.latest(path)?.as_ref() != Some(id))
    }

    /// The start and end versions `turn` made of `path`; `None` while the turn runs or when it
    /// never touched the document.
    pub fn turn_versions(&self, turn: &str, path: &Path) -> Result<Option<(VersionId, VersionId)>> {
        let ids = store::turn_ids(&self.records, turn, path)?;
        Ok(ids.and_then(|(start, end)| Some((start, end?))))
    }

    #[cfg(test)]
    pub fn turn_range(&self, turn: &str, path: &Path) -> Option<(VersionId, VersionId)> {
        self.turn_versions(turn, path).expect("turn range query")
    }

    pub fn delete_feature(&self, feature: &str) -> Result<()> {
        let _guard = self.lock_publication();
        git::delete_scope(&self.root, &Scope::Feature(feature.into()))?;
        store::delete_feature(&self.records, feature)
    }

    pub fn compare(&self, path: &Path, from: &VersionId, to: Side) -> Result<Comparison> {
        let before = self.text_at(path, from)?;
        let dest = match to {
            Side::Version(id) => self.saved_destination(path, &id)?,
            Side::Current => self.current_destination(path)?,
        };
        let passages = hunks(&before, &dest.text)
            .into_iter()
            .enumerate()
            .map(|(block, h)| {
                let author =
                    (!h.new.is_empty()).then(|| spans::last_writer(&dest.spans, h.new.clone()));
                let git_author = author.as_ref().and(dest.git_author.as_ref()).cloned();
                Passage {
                    block,
                    before: h.old,
                    after: h.new,
                    author,
                    git_author,
                }
            })
            .collect();
        Ok(Comparison {
            before,
            after: dest.text,
            passages,
        })
    }

    fn saved_destination(&self, path: &Path, id: &VersionId) -> Result<Destination> {
        let text = self.text_at(path, id)?;
        if store::blob_path(&self.records, path, id)?.is_some() {
            let spans = store::spans_for(&self.records, id)?;
            Ok(Destination {
                text,
                spans,
                git_author: None,
            })
        } else {
            // text_at verified a full branch commit id and its ownership.
            let author = run_git_checked(
                &["show", "-s", "--no-show-signature", "--format=%an", &id.0],
                &self.root,
            )?;
            Ok(Destination {
                text,
                spans: Vec::new(),
                git_author: Some(author),
            })
        }
    }

    fn current_destination(&self, path: &Path) -> Result<Destination> {
        let rel = self.checked_file(path)?;
        let (text, runs) = match self.snapshot(path, &rel) {
            Ok(snapshot) => snapshot,
            Err(error) if is_not_found(&error) => (Arc::from(""), Runs::Disk),
            Err(error) => return Err(error),
        };
        let spans = match runs {
            Runs::Live(runs) => runs,
            _ => self.disk_spans(path, &text)?,
        };
        Ok(Destination {
            text: text.to_string(),
            spans,
            git_author: None,
        })
    }

    fn disk_spans(&self, path: &Path, text: &str) -> Result<Vec<AuthorSpan>> {
        let disk = vec![AuthorSpan {
            len: text.len(),
            author: Author::Repository,
        }];
        let Some(last) = store::last(&self.records, path)? else {
            return Ok(disk);
        };
        let previous = store::spans_for(&self.records, &last.id)?;
        if last.hash == disk_io::revision(text) {
            return Ok(previous);
        }
        let old = self.text_at(path, &last.id)?;
        spans::carry(
            &old,
            &previous,
            text,
            &disk,
            &hunks(&old, text),
            &Author::Repository,
        )
    }
}
