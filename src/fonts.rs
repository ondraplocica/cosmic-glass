//! The kit's fonts: DM Sans for text and Geist Mono for labels and numbers.
//!
//! Both are bundled (SIL OFL 1.1; the licences are `fonts/OFL-*.txt`), so an app needs nothing
//! installed. [`load`] puts them in the renderer's font system; [`resolved`] then checks the
//! families a token file names, falling back to the bundled ones.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::{Mutex, Once, PoisonError};

use cosmic::iced::Font;
use cosmic::iced::advanced::graphics::text::font_system;

use crate::tokens::FontToken;

/// The bundled text family.
pub const TEXT: &str = "DM Sans";
/// The bundled monospace family.
pub const MONO: &str = "Geist Mono";

/// The bundled faces: DM Sans 400, 500 and 600 (14 pt optical size), Geist Mono 400 and 500.
pub const FACES: [&[u8]; 5] = [
    include_bytes!("../fonts/DMSans-Regular.ttf"),
    include_bytes!("../fonts/DMSans-Medium.ttf"),
    include_bytes!("../fonts/DMSans-SemiBold.ttf"),
    include_bytes!("../fonts/GeistMono-Regular.ttf"),
    include_bytes!("../fonts/GeistMono-Medium.ttf"),
];

/// Loads the bundled faces into the renderer's font system. Only the first call does anything.
pub fn load() {
    static LOAD: Once = Once::new();
    LOAD.call_once(|| {
        let mut system = font_system().write().unwrap_or_else(PoisonError::into_inner);
        for face in FACES {
            system.load_font(Cow::Borrowed(face));
        }
    });
}

/// The family to use for a token naming `family`: itself when `installed`, else `bundled`.
/// `None` keeps the app's own font.
pub fn pick(
    family: Option<&str>,
    bundled: &str,
    installed: &dyn Fn(&str) -> bool,
) -> Option<String> {
    let family = family?;
    Some(if installed(family) { family } else { bundled }.to_string())
}

/// `token` with every family that the font system doesn't have replaced by the bundled one,
/// logging one warning per missing family. Loads the bundled faces first.
pub fn resolved(token: &FontToken) -> FontToken {
    load();
    let families = installed_families();
    let installed = |family: &str| families.contains(family);
    for (family, bundled) in [(&token.family, TEXT), (&token.mono, MONO)] {
        if let Some(family) = family
            && !installed(family)
        {
            warn_once(family, bundled);
        }
    }
    FontToken {
        family: pick(token.family.as_deref(), TEXT, &installed),
        mono: pick(token.mono.as_deref(), MONO, &installed),
    }
}

/// An iced font for `family`. Each distinct name is kept for the life of the app.
pub fn iced_font(family: &str) -> Font {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut names = NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let name = match names.iter().find(|name| **name == family) {
        Some(name) => *name,
        None => {
            let name: &'static str = Box::leak(family.into());
            names.push(name);
            name
        }
    };
    Font::with_name(name)
}

fn installed_families() -> HashSet<String> {
    let system = font_system().read().unwrap_or_else(PoisonError::into_inner);
    (system.db().faces())
        .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
        .collect()
}

fn warn_once(family: &str, bundled: &str) {
    static WARNED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut warned = WARNED.lock().unwrap_or_else(PoisonError::into_inner);
    if !warned.iter().any(|name| name == family) {
        log::warn!("font {family:?} isn't installed; using {bundled}");
        warned.push(family.to_string());
    }
}
