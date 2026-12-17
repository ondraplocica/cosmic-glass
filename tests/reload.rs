use std::fs;
use std::path::Path;
use std::time::Duration;

use cosmic::iced::futures::StreamExt;
use cosmic_glass::Color;
use cosmic_glass::reload::{Reloader, load, save_page_opacity, save_tint, watch_path};
use cosmic_glass::tokens::{Tint, Tokens};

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

/// The settings write only the tint, keeping the rest of the file.
#[test]
fn saving_the_tint_keeps_the_rest_of_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tokens.json");
    write(dir.path(), RED);
    save_tint(&path, Tint::Color(Color::rgb(0x74, 0x62, 0xa9)), 0.456).unwrap();
    let tokens = load(&path).unwrap();
    assert_eq!(tokens.dark.accent, Color::rgb(255, 0, 0));
    for palette in [&tokens.dark, &tokens.light] {
        assert_eq!(palette.clear_tint, Tint::Color(Color::rgb(0x74, 0x62, 0xa9)));
        assert_eq!(palette.clear_tint_amount, 0.46);
    }
    save_tint(&path, Tint::Wallpaper, 0.6).unwrap();
    assert_eq!(load(&path).unwrap().light.clear_tint, Tint::Wallpaper);
    assert!(fs::read_to_string(&path).unwrap().contains("\"clearTintAmount\": 0.6\n"));
}

#[test]
fn saving_the_tint_creates_the_file_and_never_clobbers_a_broken_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("glass").join("tokens.json");
    save_tint(&path, Tint::Page, 0.6).unwrap();
    assert_eq!(load(&path).unwrap().dark.clear_tint, Tint::Page);
    fs::write(&path, "{ not json").unwrap();
    assert!(save_tint(&path, Tint::Wallpaper, 0.6).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn saving_the_page_opacity_keeps_the_rest_of_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tokens.json");
    write(dir.path(), RED);
    save_tint(&path, Tint::Page, 0.3).unwrap();
    save_page_opacity(&path, 0.854).unwrap();
    let tokens = load(&path).unwrap();
    assert_eq!(tokens.dark.accent, Color::rgb(255, 0, 0));
    for palette in [&tokens.dark, &tokens.light] {
        assert_eq!(palette.page_opacity, 0.85);
        assert_eq!(palette.clear_tint, Tint::Page);
        assert_eq!(palette.clear_tint_amount, 0.3);
    }
    save_page_opacity(&path, 7.0).unwrap();
    assert_eq!(load(&path).unwrap().dark.page_opacity, 1.0);
}
