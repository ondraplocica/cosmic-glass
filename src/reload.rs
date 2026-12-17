//! Loading and watching the token file.
//!
//! A missing file means the kit defaults. A file that doesn't parse leaves the last good
//! tokens in place and logs one warning. Saving the file restyles running apps.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cosmic::iced::futures::channel::mpsc;
use cosmic::iced::futures::{SinkExt, Stream, StreamExt};
use cosmic::iced::{Subscription, stream};
use std::ffi::OsStr;

use notify_debouncer_full::notify::{Event, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, new_debouncer};

use crate::tokens::{Tokens, TokensError, parse};

/// `$XDG_CONFIG_HOME/glass/tokens.json`.
pub fn default_path() -> PathBuf {
    dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
        .unwrap_or_default()
        .join("glass")
        .join("tokens.json")
}

/// Reads a token file. A file that doesn't exist gives the kit defaults.
pub fn load(path: &Path) -> Result<Tokens, TokensError> {
    match std::fs::read_to_string(path) {
        Ok(json) => parse(&json),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Tokens::default()),
        Err(e) => Err(e.into()),
    }
}

/// Keeps the last good tokens of one file.
pub struct Reloader {
    path: PathBuf,
    last_good: Tokens,
}

impl Reloader {
    /// Loads the file once. If it can't be used, logs one warning and starts from the defaults.
    pub fn new(path: PathBuf) -> Self {
        let last_good = load(&path).unwrap_or_else(|err| {
            log::warn!("{err}; using the default tokens");
            Tokens::default()
        });
        Self { path, last_good }
    }

    pub fn current(&self) -> &Tokens {
        &self.last_good
    }

    /// Reads the file again. Returns the new tokens only when they parsed and differ from the
    /// last good ones; on an error, logs one warning and keeps the last good tokens.
    pub fn reload(&mut self) -> Option<Tokens> {
        match load(&self.path) {
            Ok(tokens) if tokens != self.last_good => {
                self.last_good = tokens.clone();
                Some(tokens)
            }
            Ok(_) => None,
            Err(err) => {
                log::warn!("{err}; keeping the last good tokens");
                None
            }
        }
    }
}

/// Whether `event` changed the file called `name`. Reads don't count: reading the file is
/// itself an event, and counting it would reload the file forever.
fn is_change(event: &Event, name: Option<&OsStr>) -> bool {
    !event.kind.is_access() && event.paths.iter().any(|p| p.file_name() == name)
}

/// The tokens of `path` now, then again each time the file changes.
///
/// Watches the file's directory rather than the file, so that editors which save by
/// renaming a new file over the old one are seen, and creates the directory if it is missing.
/// The watch starts before the first read, so a change made meanwhile isn't missed.
pub fn watch_path(path: PathBuf) -> impl Stream<Item = Tokens> + Send + 'static {
    stream::channel(4, move |mut output: mpsc::Sender<Tokens>| async move {
        let (events, mut changes) = mpsc::unbounded::<()>();
        let debouncer = start_watching(&path, events);
        let mut reloader = Reloader::new(path);
        if output.send(reloader.current().clone()).await.is_err() {
            return;
        }
        let Some(_debouncer) = debouncer else { return };

        while changes.next().await.is_some() {
            if let Some(tokens) = reloader.reload()
                && output.send(tokens).await.is_err()
            {
                return;
            }
        }
    })
}

/// Watches the directory of `path` and signals `events` on each change to the file. Logs one
/// warning and returns `None` if it can't.
fn start_watching(
    path: &Path,
    events: mpsc::UnboundedSender<()>,
) -> Option<impl Send + 'static> {
    let dir = path.parent()?.to_path_buf();
    let name = path.file_name().map(ToOwned::to_owned);
    if let Err(err) = std::fs::create_dir_all(&dir) {
        log::warn!("{}: {err}; tokens won't reload", dir.display());
        return None;
    }
    let debouncer = new_debouncer(
        Duration::from_millis(200),
        None,
        move |result: DebounceEventResult| match result {
            Ok(batch) => {
                if batch.iter().any(|event| is_change(event, name.as_deref())) {
                    let _ = events.unbounded_send(());
                }
            }
            Err(errors) => {
                for err in errors {
                    log::warn!("watching the token file: {err}");
                }
            }
        },
    );
    let mut debouncer = match debouncer {
        Ok(debouncer) => debouncer,
        Err(err) => {
            log::warn!("watching the token file: {err}; tokens won't reload");
            return None;
        }
    };
    if let Err(err) = debouncer.watch(&dir, RecursiveMode::NonRecursive) {
        log::warn!("watching {}: {err}; tokens won't reload", dir.display());
        return None;
    }
    Some(debouncer)
}

/// The tokens of [`default_path`], for an app's `subscription`.
pub fn watch() -> Subscription<Tokens> {
    Subscription::run(|| watch_path(default_path()))
}

#[cfg(test)]
mod tests {
    use notify_debouncer_full::notify::EventKind;
    use notify_debouncer_full::notify::event::{AccessKind, AccessMode, DataChange, ModifyKind};

    use super::*;

    fn event(kind: EventKind, file: &str) -> Event {
        Event::new(kind).add_path(PathBuf::from("/x/glass").join(file))
    }

    #[test]
    fn reading_the_file_is_not_a_change() {
        let open = event(EventKind::Access(AccessKind::Open(AccessMode::Any)), "tokens.json");
        assert!(!is_change(&open, Some(OsStr::new("tokens.json"))));
        let close = event(EventKind::Access(AccessKind::Close(AccessMode::Read)), "tokens.json");
        assert!(!is_change(&close, Some(OsStr::new("tokens.json"))));
    }

    #[test]
    fn writing_the_file_is_a_change() {
        let write = event(EventKind::Modify(ModifyKind::Data(DataChange::Any)), "tokens.json");
        assert!(is_change(&write, Some(OsStr::new("tokens.json"))));
    }

    #[test]
    fn other_files_are_not_changes() {
        let write = event(EventKind::Modify(ModifyKind::Data(DataChange::Any)), "other.json");
        assert!(!is_change(&write, Some(OsStr::new("tokens.json"))));
    }
}
