use cosmic::cosmic_theme::ThemeBuilder;
use cosmic_glass::Color;
use cosmic_glass::theme::{builder, cosmic_theme};
use cosmic_glass::tokens::Tokens;

#[test]
fn builder_uses_kit_colours_in_dark() {
    let b = builder(&Tokens::default(), true);
    // The page at its default opacity, 0.7.
    assert_eq!(b.bg_color, Some(Color::rgba(0x17, 0x18, 0x1c, 0xb3).into()));
    assert_eq!(b.accent, Some(Color::rgb(0x32, 0x91, 0xff).into()));
    assert_eq!(b.destructive, Some(Color::rgb(0xff, 0x42, 0x45).into()));
    assert_eq!(b.text_tint, Some(Color::rgb(0xf5, 0xf5, 0xf7).into()));
}

#[test]
fn builder_uses_light_palette_in_light() {
    let b = builder(&Tokens::default(), false);
    assert_eq!(b.bg_color, Some(Color::rgba(0xde, 0xdf, 0xe2, 0xb3).into()));
    assert_eq!(b.destructive, Some(Color::rgb(0xff, 0x38, 0x3c).into()));
}

#[test]
fn panel_colour_is_composited() {
    assert_eq!(
        builder(&Tokens::default(), true).primary_container_bg,
        Some(Color::rgba(0x23, 0x24, 0x28, 0xb3).into())
    );
}

#[test]
fn an_opaque_page_hides_the_desktop() {
    let mut t = Tokens::default();
    t.dark.page_opacity = 1.0;
    let b = builder(&t, true);
    assert_eq!(b.bg_color, Some(Color::rgb(0x17, 0x18, 0x1c).into()));
    assert_eq!(b.primary_container_bg, Some(Color::rgb(0x23, 0x24, 0x28).into()));
}

#[test]
fn radii_and_spacing_come_from_tokens() {
    let mut t = Tokens::default();
    t.radius.panel = 20;
    let b = builder(&t, true);
    assert_eq!(b.corner_radii.radius_m, [20.0; 4]);
    assert_eq!(b.corner_radii.radius_l, [24.0; 4]);
    assert_eq!(
        (b.spacing.space_xxs, b.spacing.space_xs, b.spacing.space_s),
        (8, 12, 16)
    );
}

#[test]
fn font_family_token_sets_interface_font() {
    let mut t = Tokens::default();
    t.font.family = None;
    assert_eq!(builder(&t, true).font.family, ThemeBuilder::dark().font.family);
    t.font.family = Some("Inter".into());
    assert_eq!(builder(&t, true).font.family, "Inter");
}

#[test]
fn builder_sets_text_and_mono_fonts() {
    let b = builder(&Tokens::default(), true);
    assert_eq!(b.font.family, "DM Sans");
    assert_eq!(b.mono_font.family, "Geist Mono");
}

#[test]
fn cosmic_theme_follows_dark_flag() {
    assert!(cosmic_theme(&Tokens::default(), true).cosmic().is_dark);
    assert!(!cosmic_theme(&Tokens::default(), false).cosmic().is_dark);
}
