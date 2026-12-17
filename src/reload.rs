//! Loading and watching the token file.
//!
//! A missing file means the kit defaults. A file that doesn't parse leaves the last good
//! tokens in place and logs one warning. Saving the file restyles running apps, and so
//! does changing the wallpaper when glass is tinted by it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use cosmic::iced::futures::channel::mpsc;
use cosmic::iced::futures::{SinkExt, Stream, StreamExt};
use cosmic::iced::{Subscription, stream};
use std::ffi::OsStr;

use notify_debouncer_full::notify::{Event, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, new_debouncer};

use serde_json::Value;

use crate::Color;
use crate::tokens::{Tint, Tokens, TokensError, parse};
use crate::wallpaper;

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

/// The tokens of [`default_path`] with the desktop wallpaper's tint as far as it
/// is known without reading the image, for an app's first frame; [`watch`] then
/// brings the rest. A file that can't be used gives the defaults.
pub fn load_desktop() -> Tokens {
    let mut tokens = load(&default_path()).unwrap_or_else(|err| {
        log::warn!("{err}; using the default tokens");
        Tokens::default()
    });
    if let Some(session) = wallpaper::session_path() {
        wallpaper::apply(&mut tokens, &session, false);
    }
    tokens
}

/// Keeps the last good tokens of one file.
pub struct Reloader {
    path: PathBuf,
    /// The wallpaper's session file, when glass may be tinted by the wallpaper.
    session: Option<PathBuf>,
    last_good: Tokens,
}

impl Reloader {
    /// Loads the file once. If it can't be used, logs one warning and starts from the defaults.
    pub fn new(path: PathBuf) -> Self {
        Self::with_wallpaper(path, None)
    }

    /// As [`Reloader::new`], and tints glass with the wallpaper `session` names
    /// (see [`wallpaper::apply`]), reading the image when it must.
    pub fn with_wallpaper(path: PathBuf, session: Option<PathBuf>) -> Self {
        let mut reloader = Self {
            path,
            session,
            last_good: Tokens::default(),
        };
        reloader.last_good = reloader.load().unwrap_or_else(|err| {
            log::warn!("{err}; using the default tokens");
            reloader.with_tint(Tokens::default())
        });
        reloader
    }

    fn load(&self) -> Result<Tokens, TokensError> {
        load(&self.path).map(|tokens| self.with_tint(tokens))
    }

    fn with_tint(&self, mut tokens: Tokens) -> Tokens {
        if let Some(session) = &self.session {
            wallpaper::apply(&mut tokens, session, true);
        }
        tokens
    }

    pub fn current(&self) -> &Tokens {
        &self.last_good
    }

    /// Reads the file again. Returns the new tokens only when they parsed and differ from the
    /// last good ones; on an error, logs one warning and keeps the last good tokens.
    pub fn reload(&mut self) -> Option<Tokens> {
        match self.load() {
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
    watch_paths(path, None)
}

/// As [`watch_path`], and tints glass with the wallpaper `session` names, again
/// each time it changes.
pub fn watch_paths(
    path: PathBuf,
    session: Option<PathBuf>,
) -> impl Stream<Item = Tokens> + Send + 'static {
    stream::channel(4, move |mut output: mpsc::Sender<Tokens>| async move {
        let (events, mut changes) = mpsc::unbounded::<()>();
        let debouncer = start_watching(&path, events.clone(), true);
        // The session's directory is the shell's own: watched only if it is there.
        let _session_watch = session
            .as_deref()
            .and_then(|session| start_watching(session, events, false));
        // Reading a wallpaper takes a moment: away from the app's executor.
        let Ok(mut reloader) =
            tokio::task::spawn_blocking(move || Reloader::with_wallpaper(path, session)).await
        else {
            return;
        };
        if output.send(reloader.current().clone()).await.is_err() {
            return;
        }
        let Some(_debouncer) = debouncer else { return };

        while changes.next().await.is_some() {
            let Ok((back, tokens)) = tokio::task::spawn_blocking(move || {
                let tokens = reloader.reload();
                (reloader, tokens)
            })
            .await
            else {
                return;
            };
            reloader = back;
            if let Some(tokens) = tokens
                && output.send(tokens).await.is_err()
            {
                return;
            }
        }
    })
}

/// Watches the directory of `path` and signals `events` on each change to the file,
/// creating the directory first if `create`. Logs one warning and returns `None` if it can't.
fn start_watching(
    path: &Path,
    events: mpsc::UnboundedSender<()>,
    create: bool,
) -> Option<impl Send + 'static> {
    let dir = path.parent()?.to_path_buf();
    let name = path.file_name().map(ToOwned::to_owned);
    let shown = path.display().to_string();
    if !create && !dir.is_dir() {
        return None;
    }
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
                    log::warn!("watching {shown}: {err}");
                }
            }
        },
    );
    let mut debouncer = match debouncer {
        Ok(debouncer) => debouncer,
        Err(err) => {
            log::warn!("watching {}: {err}; tokens won't reload", path.display());
            return None;
        }
    };
    if let Err(err) = debouncer.watch(&dir, RecursiveMode::NonRecursive) {
        log::warn!("watching {}: {err}; tokens won't reload", dir.display());
        return None;
    }
    Some(debouncer)
}

/// The tokens of [`default_path`], tinted by the desktop's wallpaper, for an app's
/// `subscription`.
pub fn watch() -> Subscription<Tokens> {
    Subscription::run(|| watch_paths(default_path(), wallpaper::session_path()))
}

/// Sets how clear glass is tinted, in light and dark, in the token file at `path`,
/// keeping the rest of the file. Running apps follow.
pub fn save_tint(path: &Path, tint: Tint, amount: f32) -> Result<(), TokensError> {
    let tint = match tint {
        Tint::Wallpaper => Value::from("wallpaper"),
        Tint::Page => Value::from("page"),
        Tint::Color(color) => Value::from(Color::to_hex(color)),
    };
    let amount = two_decimals(amount);
    save_palettes(path, |palette| {
        palette.insert("clearTint".into(), tint.clone());
        palette.insert("clearTintAmount".into(), Value::from(amount));
    })
}

/// Sets how much the page hides the desktop behind the window, in light and dark,
/// in the token file at `path`, keeping the rest of the file. Running apps follow.
pub fn save_page_opacity(path: &Path, opacity: f32) -> Result<(), TokensError> {
    let opacity = two_decimals(opacity);
    save_palettes(path, |palette| {
        palette.insert("pageOpacity".into(), Value::from(opacity));
    })
}

/// `value` clamped to 0 to 1, to two decimals, and as f64 so that 0.6 is written
/// as 0.6.
fn two_decimals(value: f32) -> f64 {
    (f64::from(value.clamp(0.0, 1.0)) * 100.0).round() / 100.0
}

/// Applies `change` to the light and the dark palette of the token file at `path`,
/// which it creates if there is none. A file that isn't valid JSON, or wouldn't be
/// valid tokens after the change, is left as it is.
fn save_palettes(
    path: &Path,
    change: impl Fn(&mut serde_json::Map<String, Value>),
) -> Result<(), TokensError> {
    let mut file = match std::fs::read_to_string(path) {
        Ok(json) => serde_json::from_str::<Value>(&json).map_err(|e| TokensError::Json {
            path: String::new(),
            message: e.to_string(),
        })?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Value::Object(Default::default()),
        Err(e) => return Err(e.into()),
    };
    let Some(object) = file.as_object_mut() else {
        return Err(TokensError::Json {
            path: String::new(),
            message: "expected a JSON object".into(),
        });
    };
    for tone in ["light", "dark"] {
        let palette = object
            .entry(tone)
            .or_insert_with(|| Value::Object(Default::default()));
        if let Some(palette) = palette.as_object_mut() {
            change(palette);
        }
    }
    // Validate before writing, so a bad value never reaches running apps.
    let json = serde_json::to_string_pretty(&file).unwrap_or_default();
    parse(&json)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let temp = dir.join(".tokens.json.new");
    std::fs::write(&temp, json + "\n")?;
    std::fs::rename(&temp, path)?;
    Ok(())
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
