use super::*;
use crate::plan_server::live::frame::Kind;
use crate::plan_server::wire::live::LiveMessage;
use anyhow::{ensure, Context, Result};
use yrs::sync::SyncMessage;
use yrs::updates::encoder::Encode;

#[derive(Default)]
pub(super) struct Registry {
    pub(super) entries: HashMap<PathBuf, Arc<Mutex<Entry>>>,
    channels: HashMap<(ConnId, u16), (PersonId, PathBuf)>,
}

impl LiveDocs {
    pub(super) fn retire(
        &self,
        registry: &mut Registry,
        path: &Path,
        state: &mut Entry,
    ) -> Vec<(ConnId, u16)> {
        let recipients = state.recipients();
        self.acks.discard(&recipients);
        lock(&self.awareness).remove(path);
        for sub in state.subscribers.drain(..) {
            registry.channels.remove(&(sub.peer.conn, sub.channel));
        }
        registry.entries.remove(path);
        recipients
    }
}

impl LiveDocs {
    pub(super) fn registry(&self) -> std::sync::RwLockReadGuard<'_, Registry> {
        self.registry.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn registry_mut(&self) -> std::sync::RwLockWriteGuard<'_, Registry> {
        self.registry
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn entry(&self, path: &Path) -> Option<Arc<Mutex<Entry>>> {
        self.registry().entries.get(path).cloned()
    }

    fn next_channel(&self, conn: ConnId) -> Result<u16> {
        let mut counters = lock(&self.next_channels);
        let next = counters.entry(conn).or_insert(1);
        let channel = u16::try_from(*next).context("connection channel numbers exhausted")?;
        *next += 1;
        Ok(channel)
    }

    pub fn open(&self, peer: &Peer, path: &str) -> Result<Opened, Refusal> {
        let result = self
            .open_checked(peer, Path::new(path))
            .map_err(|error| Refusal {
                reason: error.to_string(),
            });
        if let Err(error) = &result {
            self.outbound.control(
                peer.conn,
                LiveMessage::Refused {
                    path: path.into(),
                    reason: error.reason.clone(),
                },
            );
        }
        result
    }

    fn open_checked(&self, peer: &Peer, path: &Path) -> Result<Opened> {
        let rel = disk_io::checked_path(&self.root, path)?;
        ensure!(
            doc::is_markdown(&rel) && (self.discovered)(&rel),
            "not discovered"
        );
        let role = (self.roles)(&peer.person, path).context("role")?;
        let editable = (self.editable)(&rel);
        let (entry, channel, incarnation, editable) = self.reserve(peer, path, role, editable)?;
        self.outbound.control(
            peer.conn,
            LiveMessage::Opened {
                path: path.to_string_lossy().into_owned(),
                channel,
                incarnation: incarnation.clone(),
                editable,
            },
        );
        let step2 = self.start_sync(peer, channel, path, &entry)?;
        Ok(Opened {
            channel,
            incarnation,
            editable,
            step2,
        })
    }

    fn start_sync(
        &self,
        peer: &Peer,
        channel: u16,
        path: &Path,
        entry: &Mutex<Entry>,
    ) -> Result<Vec<u8>> {
        // Only now expose the channel to fan-out. The snapshot includes every edit
        // that arrived while this subscription was still pending.
        let (vector, step2) = {
            let mut registry = self.registry_mut();
            let mut entry = lock(entry);
            let sub = entry
                .subscribers
                .iter_mut()
                .find(|s| s.peer == *peer && s.channel == channel)
                .context("channel closed during open")?;
            sub.ready = true;
            registry
                .channels
                .insert((peer.conn, channel), (peer.person.clone(), path.into()));
            drop(registry);
            let txn = entry.doc.transact();
            (
                txn.state_vector(),
                txn.encode_state_as_update_v1(&Default::default()),
            )
        };
        let recipient = [(peer.conn, channel)];
        for msg in [
            SyncMessage::SyncStep1(vector),
            SyncMessage::SyncStep2(step2.clone()),
        ] {
            self.outbound
                .fanout(&recipient, Kind::Sync, &msg.encode_v1());
        }
        Ok(step2)
    }

    fn reserve(
        &self,
        peer: &Peer,
        path: &Path,
        role: FeatureRole,
        editable: bool,
    ) -> Result<(Arc<Mutex<Entry>>, u16, String, bool)> {
        let display_name = self.display_name(peer);
        let slot = self.path_slot(path);
        let _reservation = lock(&slot.reservation);
        let channel = self.next_channel(peer.conn)?;
        let mut registry = self.registry_mut();
        let entry = if let Some(entry) = registry.entries.get(path) {
            entry.clone()
        } else {
            drop(registry);
            let (text, style) = disk_io::read_text(&self.root, path)?;
            let entry = Arc::new(Mutex::new(Entry::new(&text, style)));
            registry = self.registry_mut();
            registry.entries.insert(path.into(), entry.clone());
            entry
        };
        let mut state = lock(&entry);
        state.subscribers.push(Subscriber {
            peer: peer.clone(),
            channel,
            ready: false,
            client: None,
            display_name,
            editing_permitted: Arc::new(AtomicBool::new(role >= FeatureRole::Editor)),
        });
        let incarnation = state.incarnation.clone();
        let editable = role >= FeatureRole::Editor && editable && !state.removed;
        drop(state);
        Ok((entry, channel, incarnation, editable))
    }

    pub(super) fn channel_path(&self, peer: &Peer, channel: u16) -> Option<PathBuf> {
        self.channel_entry(peer, channel).map(|(path, _)| path)
    }

    pub(super) fn channel_entry(
        &self,
        peer: &Peer,
        channel: u16,
    ) -> Option<(PathBuf, Arc<Mutex<Entry>>)> {
        let registry = self.registry();
        let (person, path) = registry.channels.get(&(peer.conn, channel))?;
        if *person != peer.person {
            return None;
        }
        Some((path.clone(), registry.entries.get(path)?.clone()))
    }

    pub fn close(&self, peer: &Peer, channel: u16) {
        if let Some(path) = self.channel_path(peer, channel) {
            self.remove_subscriber(&path, peer.conn, Some(channel));
            self.close_awareness(&path, peer.conn, Some(channel));
        }
    }

    pub fn connection_gone(&self, conn: ConnId) {
        let paths: Vec<_> = self.registry().entries.keys().cloned().collect();
        for path in paths {
            self.remove_subscriber(&path, conn, None);
            self.close_awareness(&path, conn, None);
        }
        lock(&self.next_channels).remove(&conn);
    }

    fn remove_subscriber(&self, path: &Path, conn: ConnId, channel: Option<u16>) {
        let (entry, revision) = {
            let mut registry = self.registry_mut();
            let Some(entry) = registry.entries.get(path).cloned() else {
                return;
            };
            let mut state = lock(&entry);
            let matches = |id, ch| id == conn && channel.is_none_or(|wanted| wanted == ch);
            let before = state.subscribers.len();
            state.subscribers.retain(|s| {
                if matches(s.peer.conn, s.channel) {
                    registry.channels.remove(&(s.peer.conn, s.channel));
                    false
                } else {
                    true
                }
            });
            if before == 0 || !state.subscribers.is_empty() || state.closing {
                return;
            }
            if !state.dirty {
                registry.entries.remove(path);
                return;
            }
            state.closing = true;
            let revision = (state.seq, state.last_edit);
            drop(state);
            (entry, revision)
        };
        self.flush_last_close(path, &entry, revision);
    }

    fn flush_last_close(
        &self,
        path: &Path,
        entry: &Arc<Mutex<Entry>>,
        mut revision: (u64, Instant),
    ) {
        loop {
            let writer = self
                .writer
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let installed = writer.is_some();
            let written = match writer {
                Some(writer) => writer.last_close(path),
                None => match self.write_direct(path, entry, WriteReason::LastClose) {
                    Ok(_) => true,
                    Err(error) => {
                        tracing::warn!(path = %path.display(), %error, "retaining unwritten live document");
                        false
                    }
                },
            };
            let mut registry = self.registry_mut();
            if !registry
                .entries
                .get(path)
                .is_some_and(|current| Arc::ptr_eq(current, entry))
            {
                return;
            }
            let mut state = lock(entry);
            if installed && written && revision == (state.seq, state.last_edit) {
                state.dirty = false;
            }
            if written && state.dirty && state.subscribers.is_empty() {
                // An edit and another last close occurred during this write.
                revision = (state.seq, state.last_edit);
                continue;
            }
            state.closing = false;
            if state.subscribers.is_empty() && !state.dirty {
                registry.entries.remove(path);
            }
            return;
        }
    }

    pub fn text(&self, path: &Path) -> Option<String> {
        self.entry(path).map(|entry| lock(&entry).text())
    }

    pub fn spans(&self, path: &Path) -> Option<Vec<AuthorSpan>> {
        self.entry(path).map(|entry| lock(&entry).spans.clone())
    }

    pub fn awareness(&self, path: &Path) -> Vec<(u64, PersonId)> {
        lock(&self.awareness)
            .get(path)
            .into_iter()
            .flatten()
            .filter(|(_, owner)| owner.present)
            .map(|(client, owner)| (*client, owner.peer.person.clone()))
            .collect()
    }

    pub fn open_paths(&self, feature: &str) -> Vec<PathBuf> {
        let target = Target::Feature(feature.to_owned());
        self.registry()
            .entries
            .keys()
            .filter(|path| Target::of_doc(&Path::new("doc").join(path)) == target)
            .cloned()
            .collect()
    }

    pub fn viewers(&self, path: &Path) -> Vec<PersonId> {
        let Some(entry) = self.entry(path) else {
            return Vec::new();
        };
        let mut people: Vec<_> = lock(&entry)
            .subscribers
            .iter()
            .filter(|s| s.ready)
            .map(|s| s.peer.person.clone())
            .collect();
        people.sort();
        people.dedup();
        people
    }
}

impl LiveDocs {
    pub(in crate::plan_server::live) fn subscriptions(
        &self,
    ) -> Vec<(Target, Peer, Arc<AtomicBool>)> {
        let registry = self.registry();
        let mut subscriptions = Vec::new();
        for (path, entry) in registry.entries.iter() {
            let target = Target::of_doc(&Path::new("doc").join(path));
            for sub in &lock(entry).subscribers {
                subscriptions.push((
                    target.clone(),
                    sub.peer.clone(),
                    sub.editing_permitted.clone(),
                ));
            }
        }
        subscriptions
    }
}
