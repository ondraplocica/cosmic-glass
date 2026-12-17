use std::fs;
use std::path::Path;
use std::time::Duration;

use cosmic::iced::futures::StreamExt;
use cosmic_glass::Color;
use cosmic_glass::reload::{Reloader, load, watch_path};
use cosmic_glass::tokens::Tokens;

fn write(dir: &Path, json: &str) {
    fs::write(dir.join("tokens.json"), json).unwrap();
}

const RED: &str = r##"{"dark":{"accent":"#ff0000"}}"##;

#[test]
fn load_missing_file_gives_defaults() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(load(&dir.path().join("tokens.json")).unwrap(), Tokens::default());
}

#[test]
fn reload_keeps_last_good_on_bad_file() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), RED);
    let mut r = Reloader::new(dir.path().join("tokens.json"));
    assert_eq!(r.current().dark.accent, Color::rgb(255, 0, 0));
    write(dir.path(), "{");
    assert_eq!(r.reload(), None);
    assert_eq!(r.current().dark.accent, Color::rgb(255, 0, 0));
}

#[test]
fn reload_missing_file_gives_defaults() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), RED);
    let mut r = Reloader::new(dir.path().join("tokens.json"));
    fs::remove_file(dir.path().join("tokens.json")).unwrap();
    assert_eq!(r.reload(), Some(Tokens::default()));
}

#[test]
fn reload_unchanged_file_yields_nothing() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), RED);
    let mut r = Reloader::new(dir.path().join("tokens.json"));
    assert_eq!(r.reload(), None);
}

async fn next<S: cosmic::iced::futures::Stream<Item = Tokens> + Unpin>(s: &mut S) -> Tokens {
    tokio::time::timeout(Duration::from_secs(3), s.next())
        .await
        .expect("no tokens within 3 s")
        .expect("stream ended")
}

#[tokio::test]
async fn watch_emits_after_atomic_rename() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = Box::pin(watch_path(dir.path().join("tokens.json")));
    assert_eq!(next(&mut s).await, Tokens::default());
    tokio::time::sleep(Duration::from_millis(100)).await;
    fs::write(dir.path().join("tokens.json.tmp"), r##"{"dark":{"accent":"#00ff00"}}"##).unwrap();
    fs::rename(dir.path().join("tokens.json.tmp"), dir.path().join("tokens.json")).unwrap();
    assert_eq!(next(&mut s).await.dark.accent, Color::rgb(0, 255, 0));
}

#[tokio::test]
async fn watch_creates_missing_dir_and_sees_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let glass = dir.path().join("glass");
    let mut s = Box::pin(watch_path(glass.join("tokens.json")));
    assert_eq!(next(&mut s).await, Tokens::default());
    assert!(glass.is_dir());
    tokio::time::sleep(Duration::from_millis(100)).await;
    write(&glass, r#"{"row":{"lg":50}}"#);
    assert_eq!(next(&mut s).await.row.lg, 50);
}
