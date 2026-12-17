//! The desktop wallpaper's colour, for clear glass tinted by it.
//!
//! The wallpaper is the one DankMaterialShell shows: its session file names the
//! image, or a plain colour. The image's main colour is Material You's source
//! colour, picked as matugen picks it, and the tint is that colour's primary
//! container: the quiet shade Material You fills behind text, in the page's tone.
//! Reading an image takes a moment, so its colour is remembered in
//! `$XDG_CACHE_HOME/glass/wallpaper.json` until the image changes.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use image::imageops::FilterType;
use material_colors::color::Rgb;
use material_colors::theme::ThemeBuilder;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Color;
use crate::tokens::{Palette, Tint, Tokens};

/// DankMaterialShell's session file: `$XDG_STATE_HOME/DankMaterialShell/session.json`.
pub fn session_path() -> Option<PathBuf> {
    Some(dirs::state_dir()?.join("DankMaterialShell").join("session.json"))
}

/// What the desktop shows behind the windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wallpaper {
    Image(PathBuf),
    Color(Color),
}

/// The wallpaper a DankMaterialShell session file names for a dark or a light desktop.
pub fn from_session(session: &str, dark: bool) -> Option<Wallpaper> {
    let json: Value = serde_json::from_str(session).ok()?;
    let path = |key: &str| {
        json.get(key)
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
    };
    let per_mode = json.get("perModeWallpaper").and_then(Value::as_bool) == Some(true);
    let mode_key = if dark {
        "wallpaperPathDark"
    } else {
        "wallpaperPathLight"
    };
    let path = per_mode
        .then(|| path(mode_key))
        .flatten()
        .or_else(|| path("wallpaperPath"))?;
    Some(match Color::from_hex(path) {
        Ok(color) => Wallpaper::Color(color),
        Err(_) => Wallpaper::Image(PathBuf::from(path)),
    })
}

/// The main colour of the image at `path`, as Material You picks it.
pub fn main_color(path: &Path) -> Result<Color, String> {
    let image = image::ImageReader::open(path)
        .and_then(image::ImageReader::with_guessed_format)
        .map_err(|err| err.to_string())?
        .decode()
        .map_err(|err| err.to_string())?;
    // Material You reads a small copy; this is the size matugen reads.
    let pixels: Vec<Rgb> = image
        .resize(128, 128, FilterType::Lanczos3)
        .into_rgb8()
        .pixels()
        .map(|pixel| Rgb::new(pixel[0], pixel[1], pixel[2]))
        .collect();
    if pixels.is_empty() {
        return Err("the image is empty".into());
    }
    let main = material_colors::image::extract_color(&pixels);
    Ok(Color::rgb(main.red, main.green, main.blue))
}

/// The tint glass takes from a wallpaper whose main colour is `main`, on a dark
/// or a light page: Material You's primary container.
pub fn tint(main: Color, dark: bool) -> Color {
    let theme = ThemeBuilder::with_source(Rgb::new(main.r, main.g, main.b)).build();
    let scheme = if dark {
        &theme.schemes.dark
    } else {
        &theme.schemes.light
    };
    let container = scheme.primary_container;
    Color::rgb(container.red, container.green, container.blue)
}

/// Fills in the wallpaper's tint of each palette whose glass takes it, from the
/// wallpaper `session` names. With `read` false only colours already worked out
/// are used, so it never waits on an image; a palette whose tint isn't known
/// yet keeps the page's.
pub fn apply(tokens: &mut Tokens, session: &Path, read: bool) {
    let wants = |palette: &Palette| palette.clear_tint == Tint::Wallpaper;
    if !wants(&tokens.dark) && !wants(&tokens.light) {
        return;
    }
    let session = fs::read_to_string(session).ok();
    for (dark, palette) in [(true, &mut tokens.dark), (false, &mut tokens.light)] {
        if !wants(palette) {
            continue;
        }
        let main = session
            .as_deref()
            .and_then(|session| from_session(session, dark))
            .and_then(|wallpaper| match wallpaper {
                Wallpaper::Color(color) => Some(color),
                Wallpaper::Image(path) => image_color(&path, read),
            });
        palette.wallpaper = main.map(|main| tint(main, dark));
    }
}

/// `$XDG_CACHE_HOME/glass/wallpaper.json`.
fn cache_path() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("glass").join("wallpaper.json"))
}

/// The images whose main colours are known, by path.
#[derive(Default, Serialize, Deserialize)]
struct Cache(BTreeMap<String, Known>);

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Known {
    /// The image's modification time, in milliseconds since 1970.
    modified: u64,
    color: Color,
}

/// The most images the cache remembers.
const CACHE_SIZE: usize = 8;

/// The main colour of the image at `path`: remembered if the image hasn't
/// changed since, else, when `read` allows, read from the image and remembered.
fn image_color(path: &Path, read: bool) -> Option<Color> {
    let modified = fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    let key = path.to_string_lossy().into_owned();
    let cache_file = cache_path();
    let mut cache: Cache = cache_file
        .as_ref()
        .and_then(|file| fs::read_to_string(file).ok())
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default();
    if let Some(known) = cache.0.get(&key)
        && known.modified == modified
    {
        return Some(known.color);
    }
    if !read {
        return None;
    }
    let color = match main_color(path) {
        Ok(color) => color,
        Err(err) => {
            log::warn!("{}: {err}; glass keeps the page's tint", path.display());
            return None;
        }
    };
    cache.0.remove(&key);
    while cache.0.len() >= CACHE_SIZE {
        cache.0.pop_first();
    }
    cache.0.insert(key, Known { modified, color });
    if let Some(file) = cache_file {
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| fs::write(&file, serde_json::to_string(&cache).unwrap_or_default()));
        if let Err(err) = written {
            log::warn!("{}: {err}; the wallpaper will be read again", file.display());
        }
    }
    Some(color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_names_the_wallpaper() {
        let session = r##"{ "wallpaperPath": "/w/sunset.png", "perModeWallpaper": false,
            "wallpaperPathDark": "/w/night.png" }"##;
        let sunset = Some(Wallpaper::Image("/w/sunset.png".into()));
        assert_eq!(from_session(session, true), sunset);
        assert_eq!(from_session(session, false), sunset);
    }

    #[test]
    fn a_wallpaper_per_mode_is_taken_in_the_pages_tone() {
        let session = r##"{ "wallpaperPath": "/w/sunset.png", "perModeWallpaper": true,
            "wallpaperPathDark": "/w/night.png", "wallpaperPathLight": "" }"##;
        assert_eq!(
            from_session(session, true),
            Some(Wallpaper::Image("/w/night.png".into()))
        );
        assert_eq!(
            from_session(session, false),
            Some(Wallpaper::Image("/w/sunset.png".into()))
        );
    }

    #[test]
    fn a_plain_colour_wallpaper_is_its_colour() {
        let session = r##"{ "wallpaperPath": "#336699" }"##;
        assert_eq!(
            from_session(session, true),
            Some(Wallpaper::Color(Color::rgb(0x33, 0x66, 0x99)))
        );
        assert_eq!(from_session("{}", true), None);
        assert_eq!(from_session("not json", true), None);
    }

    #[test]
    fn the_tint_is_material_yous_primary_container() {
        // matugen 4.1, `image --prefer value`, read the user's sunset wallpaper as
        // #7462a9 and gave it these primary containers.
        let main = Color::from_hex("#7462a9").unwrap();
        assert_eq!(tint(main, true), Color::from_hex("#4c3e76").unwrap());
        assert_eq!(tint(main, false), Color::from_hex("#e8ddff").unwrap());
    }

    #[test]
    fn an_images_main_colour_is_its_lively_one() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wall.png");
        let mut image = image::RgbImage::from_pixel(64, 32, image::Rgb([0x20, 0x60, 0xc0]));
        for x in 0..8 {
            image.put_pixel(x, 0, image::Rgb([0xff, 0xff, 0xff]));
        }
        image.save(&path).unwrap();
        // Material You keeps the blue's hue, not its exact shade, and never the white.
        let main = main_color(&path).unwrap();
        assert!(main.b > 0x90 && main.r < 0x40 && main.g < main.b, "{main:?}");
        assert!(main_color(&dir.path().join("missing.png")).is_err());
    }

    #[test]
    fn only_palettes_tinted_by_the_wallpaper_take_it() {
        let dir = tempfile::tempdir().unwrap();
        let session = dir.path().join("session.json");
        fs::write(&session, r##"{ "wallpaperPath": "#7462a9" }"##).unwrap();
        let mut tokens = Tokens::default();
        tokens.light.clear_tint = Tint::Page;
        apply(&mut tokens, &session, false);
        assert_eq!(tokens.dark.wallpaper, Color::from_hex("#4c3e76").ok());
        assert_eq!(tokens.dark.glass_tint(), Color::from_hex("#4c3e76").unwrap());
        assert_eq!(tokens.light.wallpaper, None);
        assert_eq!(tokens.light.glass_tint(), tokens.light.surface);
    }

    #[test]
    fn without_a_wallpaper_the_glass_keeps_the_pages_tint() {
        let dir = tempfile::tempdir().unwrap();
        let mut tokens = Tokens::default();
        apply(&mut tokens, &dir.path().join("missing.json"), true);
        assert_eq!(tokens.dark.wallpaper, None);
        assert_eq!(tokens.dark.glass_tint(), tokens.dark.surface);
    }
}
