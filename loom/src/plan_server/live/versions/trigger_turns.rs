use super::*;
use std::sync::PoisonError;
use std::time::UNIX_EPOCH;

impl Versions {
    pub(super) fn start_turn(
        &self,
        tx: &Sender,
        at: SystemTime,
        turn: &str,
        chat: &str,
        feature: Option<&str>,
        docs: &LiveDocs,
    ) {
        let key = turn.to_owned();
        let owner = feature.unwrap_or_default().to_owned();
        enqueue(tx, move |v| {
            store::record_turn_start(
                &v.records,
                &key,
                &owner,
                at.duration_since(UNIX_EPOCH)?.as_millis().try_into()?,
            )
        });
        let Some(feature) = feature else { return };
        {
            let mut active = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            active.retain(|t| t.turn != turn);
            active.push(RunningTurn {
                turn: turn.into(),
                chat: chat.into(),
                feature: feature.into(),
            });
        }
        let kind = edit(EditCause::TurnStart { turn: turn.into() });
        for path in docs.open_paths(feature) {
            self.capture_turn(tx, &path, kind.clone(), Publication::Event(at));
        }
    }

    pub(super) fn end_turn(
        &self,
        tx: &Sender,
        at: SystemTime,
        turn: &str,
        chat: &str,
        asker: Option<&PersonId>,
        paths: &[PathBuf],
    ) {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|t| t.turn != turn);
        let kind = VersionKind::ClaudeTurn {
            turn: turn.into(),
            chat: chat.into(),
            asker: asker.cloned(),
        };
        for path in paths {
            self.capture_turn(tx, path, kind.clone(), Publication::TurnEnd(at));
        }
    }

    fn capture_turn(&self, tx: &Sender, path: &Path, kind: VersionKind, mode: Publication) {
        let path = path.to_owned();
        let capture = (|| -> Result<_> {
            let rel = check_relpath_syntax(
                path.to_str().context("invalid document path")?,
                &self.docs_root()?,
            )?;
            let (text, runs) = match self.snapshot(&path, &rel) {
                Err(e)
                    if matches!(mode, Publication::TurnEnd(_))
                        && crate::fs::safe_read::is_not_found(&e) =>
                {
                    (Arc::from(""), Runs::Disk)
                }
                snapshot => snapshot?,
            };
            let (spans, open) = match runs {
                Runs::Live(runs) => (runs, true),
                Runs::Disk => (
                    vec![AuthorSpan {
                        len: text.len(),
                        author: publish::kind_author(&kind),
                    }],
                    false,
                ),
                Runs::Closed(_) => unreachable!("snapshot reads live or disk text"),
            };
            Ok((text, spans, open))
        })();
        let pin = self.baseline_pin(&kind, &path);
        enqueue(tx, move |v| {
            let (text, spans, open) =
                capture.with_context(|| format!("capture turn for {}", path.display()))?;
            if let (Some(pin), Publication::TurnEnd(at), VersionKind::ClaudeTurn { turn, .. }) =
                (pin, mode, &kind)
            {
                v.ensure_turn_baseline(&path, turn, at, pin)?;
            }
            v.make_captured(&path, kind, text, spans, open, mode)
                .map(drop)
        });
    }

    // The watcher may still be processing a closed path when chat emits TurnEnded.
    // The chat text store retains that turn's preimage, including absence for a new file.
    fn baseline_pin(&self, kind: &VersionKind, path: &Path) -> Option<Arc<str>> {
        use crate::plan_server::files::texts::TurnId;
        let VersionKind::ClaudeTurn { turn, .. } = kind else {
            return None;
        };
        let store = self.context.upgrade()?.services().text_store()?;
        let key = TurnId(turn.clone());
        let rel = self.docs_root().ok()?.path().join(path);
        store
            .turn_pin(&key, &rel)
            .map(|p| p.text)
            .or_else(|| store.turn_end(&key, &rel).map(|_| Arc::from("")))
    }

    fn ensure_turn_baseline(
        &self,
        path: &Path,
        turn: &str,
        at: SystemTime,
        pin: Arc<str>,
    ) -> Result<()> {
        if self.turn_start_id(path, turn, at)?.is_none() {
            let text: Arc<str> = disk_io::normalize(&pin).into();
            let runs = vec![AuthorSpan {
                len: text.len(),
                author: Author::Repository,
            }];
            self.make_captured(
                path,
                edit(EditCause::BeforeMerge),
                text,
                runs,
                false,
                Publication::Event(at),
            )?;
        }
        Ok(())
    }

    pub fn running_turn(&self, path: &Path) -> Option<(String, String)> {
        let rel = check_relpath_syntax(path.to_str()?, &self.docs_root().ok()?).ok()?;
        let Scope::Feature(feature) = self.resolve_scope(path, &rel, true).ok()?? else {
            return None;
        };
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .rev()
            .find(|t| t.feature == feature)
            .map(|t| (t.chat.clone(), t.turn.clone()))
    }

    pub(in crate::plan_server::live::versions) fn turn_endpoint(
        &self,
        path: &Path,
        kind: &VersionKind,
        mode: Publication,
    ) -> Result<Option<(String, Option<VersionId>)>> {
        if let (
            Publication::Event(_),
            VersionKind::Edit {
                cause: EditCause::TurnStart { turn },
            },
        ) = (mode, kind)
        {
            return Ok(Some((turn.clone(), None)));
        }
        let (Publication::TurnEnd(at), VersionKind::ClaudeTurn { turn, .. }) = (mode, kind) else {
            return Ok(None);
        };
        let start = self.turn_start_id(path, turn, at)?;
        if start.is_none() {
            tracing::warn!(turn, path = %path.display(), "turn ended without a captured baseline");
        }
        Ok(start.map(|id| (turn.clone(), Some(id))))
    }

    fn turn_start_id(&self, path: &Path, turn: &str, at: SystemTime) -> Result<Option<VersionId>> {
        let started = store::started_at(&self.records, turn)?;
        let mut start = store::turn_ids(&self.records, turn, path)?.map(|(start, _)| start);
        if start.is_none() {
            if let Some(time) = started {
                start = self.version_before(path, time)?;
            }
        }
        if start.is_none() {
            let end_time = at.duration_since(UNIX_EPOCH)?.as_millis().try_into()?;
            start = store::merge_baseline(&self.records, path, started, end_time)?;
        }
        if start.is_none() {
            // The Removed payload can be the only preimage for a deleted, untracked file.
            if let Some(last) = store::last(&self.records, path)? {
                if store::by_id(&self.records, &last.id)?
                    .is_some_and(|row| row.kind == edit(EditCause::Removed))
                {
                    start = Some(last.id);
                }
            }
        }
        Ok(start)
    }
}
