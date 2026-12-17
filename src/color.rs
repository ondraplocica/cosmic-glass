//! A colour as the token file writes it: `#rgb`, `#rrggbb` or `#rrggbbaa`.

use std::fmt;

use cosmic::cosmic_theme::palette::{Srgb, Srgba};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An sRGB colour with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// A colour string that isn't `#rgb`, `#rrggbb` or `#rrggbbaa`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorError {
    input: String,
}

impl fmt::Display for ColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected #rgb, #rrggbb or #rrggbbaa, got {:?}", self.input)
    }
}

impl std::error::Error for ColorError {}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Reads `#rgb`, `#rrggbb` or `#rrggbbaa`, in any letter case.
    pub fn from_hex(input: &str) -> Result<Self, ColorError> {
        let error = || ColorError { input: input.to_owned() };
        let digits = input.strip_prefix('#').ok_or_else(error)?;
        if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(error());
        }
        let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).map_err(|_| error());
        match digits.len() {
            3 => {
                let nibble = |i: usize| {
                    u8::from_str_radix(&digits[i..=i], 16)
                        .map(|n| n * 17)
                        .map_err(|_| error())
                };
                Ok(Self::rgb(nibble(0)?, nibble(1)?, nibble(2)?))
            }
            6 => Ok(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 => Ok(Self::rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => Err(error()),
        }
    }

    /// Lowercase `#rrggbb` when opaque, `#rrggbbaa` otherwise.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// This colour laid over an opaque `below` (source-over); the result is opaque.
    pub fn over(self, below: Color) -> Color {
        let mix = |src: u8, dst: u8| {
            let a = u32::from(self.a);
            let v = u32::from(src) * a + u32::from(dst) * (255 - a);
            ((v + 127) / 255) as u8
        };
        Color::rgb(mix(self.r, below.r), mix(self.g, below.g), mix(self.b, below.b))
    }

    /// This colour with `opacity` (0 to 1) as its alpha.
    pub fn with_opacity(self, opacity: f32) -> Color {
        let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color { a, ..self }
    }
}

impl From<Color> for cosmic::iced::Color {
    fn from(c: Color) -> Self {
        cosmic::iced::Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0)
    }
}

impl Color {
    /// This colour at `alpha` times its own opacity, for iced.
    pub fn iced(self, alpha: f32) -> cosmic::iced::Color {
        let mut c: cosmic::iced::Color = self.into();
        c.a *= alpha;
        c
    }
}

impl From<Color> for Srgba {
    fn from(c: Color) -> Self {
        Srgba::new(c.r, c.g, c.b, c.a).into_format()
    }
}

impl From<Color> for Srgb {
    fn from(c: Color) -> Self {
        Srgb::new(c.r, c.g, c.b).into_format()
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Color::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_six_digit_hex() {
        assert_eq!(Color::from_hex("#3291FF").unwrap(), Color::rgb(0x32, 0x91, 0xff));
    }

    #[test]
    fn parses_three_digit_hex() {
        assert_eq!(Color::from_hex("#fff").unwrap(), Color::rgb(255, 255, 255));
    }

    #[test]
    fn parses_eight_digit_hex() {
        assert_eq!(Color::from_hex("#ffffff0f").unwrap(), Color::rgba(255, 255, 255, 0x0f));
    }

    #[test]
    fn rejects_bad_hex() {
        for s in ["3291ff", "#12345", "red", "#ggg", ""] {
            assert!(Color::from_hex(s).is_err(), "{s}");
        }
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(Color::rgb(0x32, 0x91, 0xff).to_hex(), "#3291ff");
        assert_eq!(Color::rgba(0, 0, 0, 0x0e).to_hex(), "#0000000e");
    }

    #[test]
    fn over_composites_onto_opaque() {
        assert_eq!(
            Color::rgba(255, 255, 255, 0x0d).over(Color::rgb(0x17, 0x18, 0x1c)),
            Color::rgb(0x23, 0x24, 0x28)
        );
    }
}
