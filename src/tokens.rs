//! Design tokens: the kit's colours for light and dark, corner radii, spacing, row heights, font
//! and motion. The defaults are the kit's own values; a token file sets only what it changes.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::Color;

/// Every token the design system reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tokens {
    pub light: Palette,
    pub dark: Palette,
    pub radius: Radii,
    pub space: Space,
    pub row: RowHeights,
    pub font: FontToken,
    pub motion: Motion,
}

/// The colours of one appearance (light or dark).
///
/// The first nine are the kit's `tokens.ts`; the rest are colours the kit's components
/// hard-code, kept here so that they can be changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Palette {
    /// The page colour the glass refracts where nothing is drawn beneath it.
    pub surface: Color,
    pub track: Color,
    pub accent: Color,
    pub accent_deep: Color,
    pub frost_center: Color,
    pub frost_edge: Color,
    pub text: Color,
    pub text_muted: Color,
    pub well: Color,
    /// The tint of a button group's `tinted` glass.
    pub group_tint: Color,
    /// The tabs' sliding lens.
    pub tabs_lens: Color,
    /// The track the tabs' lens slides along.
    pub tabs_track: Color,
    /// A dialog's main button.
    pub dialog_primary: Color,
    /// Words of a loss the user didn't choose.
    pub destructive: Color,
    /// What clear glass is tinted with: the wallpaper's colour (the default),
    /// the page's own, or a colour. The kit tints it white on a light page and
    /// black on a dark one, which reads as a dark hole over a flat dark page.
    #[serde(default)]
    pub clear_tint: Tint,
    /// How much of the tint covers what shows through clear glass, 0 to 1.
    #[serde(default = "default_tint_amount")]
    pub clear_tint_amount: f32,
    /// How much the page hides what lies behind the window, 0 to 1. Below 1 the
    /// desktop shows through the page, as the compositor blurs it.
    #[serde(default = "default_page_opacity")]
    pub page_opacity: f32,
    /// A plain panel (sidebar, inspector), laid over `surface`.
    pub panel_fill: Color,
    pub panel_border: Color,
    /// The wallpaper's tint for this tone, once [`crate::wallpaper`] has found
    /// it. Not part of the file.
    #[serde(skip)]
    pub wallpaper: Option<Color>,
}

/// Where clear glass gets its tint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
    /// The wallpaper's colour, as Material You draws a container in it. The
    /// page's colour until the wallpaper's is known, or when there is none.
    #[default]
    Wallpaper,
    /// The page's own colour, `surface`: over the bare page only the glass's
    /// rim, bend and shadow show.
    Page,
    Color(Color),
}

/// The file writes a tint as `"wallpaper"`, `"page"` or a colour; `null`
/// is the page, as it was before the wallpaper.
impl Serialize for Tint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Wallpaper => serializer.serialize_str("wallpaper"),
            Self::Page => serializer.serialize_str("page"),
            Self::Color(color) => color.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Tint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Option::<String>::deserialize(deserializer)?.as_deref() {
            None | Some("page") => Ok(Self::Page),
            Some("wallpaper") => Ok(Self::Wallpaper),
            Some(other) => Color::from_hex(other).map(Self::Color).map_err(|_| {
                serde::de::Error::custom(format!(
                    "expected \"wallpaper\", \"page\" or a colour, got {other:?}"
                ))
            }),
        }
    }
}

const fn default_tint_amount() -> f32 {
    0.6
}

const fn default_page_opacity() -> f32 {
    0.7
}

/// Corner radii in logical pixels. Pills are always fully round and have no token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Radii {
    pub panel: u16,
    pub menu: u16,
    pub menu_item: u16,
    pub dialog: u16,
    pub toast: u16,
}

/// Spacing in logical pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Space {
    /// Between the controls of a row. Separate glass buttons never go below 8.
    pub control: u16,
    /// Between rows.
    pub row: u16,
    /// Inside a panel.
    pub panel_padding: u16,
    /// Between panels.
    pub panel: u16,
}

/// The heights a row of controls can have, in logical pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowHeights {
    pub sm: u16,
    pub md: u16,
    pub lg: u16,
}

/// The interface fonts: `family` for text, `mono` for labels and numbers. `None` keeps the
/// app's own. The kit bundles the defaults, DM Sans and Geist Mono (see [`crate::fonts`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FontToken {
    pub family: Option<String>,
    #[serde(default = "default_mono")]
    pub mono: Option<String>,
}

fn default_mono() -> Option<String> {
    Some(crate::fonts::MONO.to_string())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Motion {
    pub tempo: Tempo,
    /// Jump straight to the end of every motion.
    pub reduce: bool,
}

/// The kit's two paces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tempo {
    Default,
    Quick,
}

const fn hex(v: u32) -> Color {
    Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Palette {
    /// What clear glass is tinted with: as `clear_tint` says, the page's colour
    /// while the wallpaper's isn't known.
    pub fn glass_tint(&self) -> Color {
        match self.clear_tint {
            Tint::Wallpaper => self.wallpaper.unwrap_or(self.surface),
            Tint::Page => self.surface,
            Tint::Color(color) => color,
        }
    }

    /// The kit's light colours.
    pub fn light() -> Self {
        Self {
            surface: hex(0xdedfe2),
            // The kit's #c6c5c9 where it lies on `surface`, and darker than
            // whatever lighter row it lies on.
            track: Color::rgba(0, 0, 0, 0x1c),
            accent: hex(0x3291ff),
            accent_deep: hex(0x02458f),
            frost_center: hex(0xf9fafc),
            frost_edge: hex(0xe2e4e9),
            text: hex(0x1d1d1f),
            text_muted: hex(0x6e6e75),
            well: Color::rgba(0, 0, 0, 0x0e),
            group_tint: hex(0xffffff),
            tabs_lens: hex(0xffffff),
            tabs_track: Color::rgba(0, 0, 0, 0x0d),
            dialog_primary: hex(0x0088ff),
            destructive: hex(0xff383c),
            clear_tint: Tint::Wallpaper,
            clear_tint_amount: default_tint_amount(),
            page_opacity: default_page_opacity(),
            panel_fill: Color::rgba(0, 0, 0, 0x0d),
            panel_border: Color::rgba(0, 0, 0, 0x1a),
            wallpaper: None,
        }
    }

    /// The kit's dark colours.
    pub fn dark() -> Self {
        Self {
            surface: hex(0x17181c),
            // The kit's #34353b where it lies on `surface`, and lighter than
            // whatever lighter row it lies on.
            track: Color::rgba(255, 255, 255, 0x20),
            accent: hex(0x3291ff),
            accent_deep: hex(0x02458f),
            frost_center: hex(0x2a2c31),
            frost_edge: hex(0x1c1d21),
            text: hex(0xf5f5f7),
            text_muted: hex(0x8d8d95),
            well: Color::rgba(255, 255, 255, 0x0f),
            group_tint: hex(0xffffff),
            tabs_lens: hex(0x404040),
            tabs_track: Color::rgba(255, 255, 255, 0x14),
            dialog_primary: hex(0x0091ff),
            destructive: hex(0xff4245),
            clear_tint: Tint::Wallpaper,
            clear_tint_amount: default_tint_amount(),
            page_opacity: default_page_opacity(),
            panel_fill: Color::rgba(255, 255, 255, 0x0d),
            panel_border: Color::rgba(255, 255, 255, 0x1a),
            wallpaper: None,
        }
    }
}

impl Default for Tokens {
    fn default() -> Self {
        Self {
            light: Palette::light(),
            dark: Palette::dark(),
            radius: Radii { panel: 16, menu: 24, menu_item: 16, dialog: 38, toast: 22 },
            space: Space { control: 8, row: 12, panel_padding: 16, panel: 12 },
            row: RowHeights { sm: 32, md: 40, lg: 48 },
            font: FontToken { family: Some(crate::fonts::TEXT.to_string()), mono: default_mono() },
            motion: Motion { tempo: Tempo::Default, reduce: false },
        }
    }
}

impl Tokens {
    /// The dark or the light colours.
    pub fn palette(&self, dark: bool) -> &Palette {
        if dark { &self.dark } else { &self.light }
    }

    /// What the components need for a page in this tone.
    pub fn kit(&self, dark: bool) -> Kit {
        Kit {
            dark,
            palette: self.palette(dark).clone(),
            radius: self.radius.clone(),
            space: self.space.clone(),
            motion: self.motion.clone(),
        }
    }
}

/// The tokens a component reads: the colours of the page's tone, the corners,
/// the spacing and the motion.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    pub dark: bool,
    pub palette: Palette,
    pub radius: Radii,
    pub space: Space,
    pub motion: Motion,
}

impl Kit {
    /// Seconds of motion per second of time: faster at the quick tempo.
    pub fn pace(&self) -> f32 {
        match self.motion.tempo {
            Tempo::Default => 1.0,
            // The kit's quick menu opens in 250 ms where the default takes about 590.
            Tempo::Quick => 2.0,
        }
    }
}

/// Why a token file couldn't be used.
#[derive(Debug)]
pub enum TokensError {
    /// The file isn't JSON, or a value is wrong; `path` is the key, such as `dark.accent`.
    Json { path: String, message: String },
    Io(std::io::Error),
}

impl fmt::Display for TokensError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json { path, message } if path.is_empty() || path == "." => {
                write!(f, "tokens.json: {message}")
            }
            Self::Json { path, message } => write!(f, "tokens.json: {path}: {message}"),
            Self::Io(e) => write!(f, "tokens.json: {e}"),
        }
    }
}

impl std::error::Error for TokensError {}

impl From<std::io::Error> for TokensError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Reads a token file and lays it over the defaults: objects merge key by key, and any
/// other value replaces the default. Unknown keys are errors, so typos don't pass silently.
pub fn parse(json: &str) -> Result<Tokens, TokensError> {
    let json_error = |e: serde_json::Error| TokensError::Json {
        path: String::new(),
        message: e.to_string(),
    };
    let file: Value = serde_json::from_str(json).map_err(json_error)?;
    if !file.is_object() {
        return Err(TokensError::Json {
            path: String::new(),
            message: "expected a JSON object".into(),
        });
    }
    let mut merged = serde_json::to_value(Tokens::default()).map_err(json_error)?;
    merge(&mut merged, file);
    serde_path_to_error::deserialize(merged).map_err(|e| TokensError::Json {
        path: e.path().to_string(),
        message: e.into_inner().to_string(),
    })
}

fn merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base), Value::Object(over)) => {
            for (key, value) in over {
                match base.get_mut(&key) {
                    Some(slot) => merge(slot, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (slot, value) => *slot = value,
    }
}
