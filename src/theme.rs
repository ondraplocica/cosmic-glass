//! A libcosmic theme from the tokens, for the parts of an app that aren't glass: the window
//! background, plain panels, text, accent, corners and spacing.
//!
//! The theme is applied inside the app (`cosmic::command::set_theme`); nothing is written to
//! the desktop-wide COSMIC theme config.

use std::sync::Arc;

use cosmic::cosmic_theme::ThemeBuilder;

use crate::tokens::Tokens;

/// The libcosmic theme builder for `tokens`, dark or light.
pub fn builder(tokens: &Tokens, dark: bool) -> ThemeBuilder {
    let p = tokens.palette(dark);
    let mut b = if dark { ThemeBuilder::dark() } else { ThemeBuilder::light() };

    // The page lets the desktop through as `page_opacity` says; what libcosmic
    // derives from it (containers, dividers) keeps that alpha, text doesn't.
    let opacity = p.page_opacity;
    b.bg_color = Some(p.surface.with_opacity(opacity).into());
    b.primary_container_bg = Some(p.panel_fill.over(p.surface).with_opacity(opacity).into());
    b.accent = Some(p.accent.into());
    b.destructive = Some(p.destructive.into());
    b.text_tint = Some(p.text.into());

    b.corner_radii.radius_m = [f32::from(tokens.radius.panel); 4];
    b.corner_radii.radius_l = [f32::from(tokens.radius.menu); 4];

    b.spacing.space_xxs = tokens.space.control;
    b.spacing.space_xs = tokens.space.row;
    b.spacing.space_s = tokens.space.panel_padding;

    if let Some(family) = &tokens.font.family {
        b.font.family.clone_from(family);
    }
    if let Some(mono) = &tokens.font.mono {
        b.mono_font.family.clone_from(mono);
    }
    b
}

/// The theme for `tokens`, dark or light, ready for `cosmic::command::set_theme`.
pub fn cosmic_theme(tokens: &Tokens, dark: bool) -> cosmic::Theme {
    cosmic::Theme::custom(Arc::new(builder(tokens, dark).build()))
}
