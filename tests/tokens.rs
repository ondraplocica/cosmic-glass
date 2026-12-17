use cosmic_glass::Color;
use cosmic_glass::tokens::{FontToken, Tempo, Tint, Tokens, parse};

#[test]
fn defaults_match_the_kit() {
    let t = Tokens::default();
    assert_eq!(t.dark.surface.to_hex(), "#17181c");
    assert_eq!(t.light.accent.to_hex(), "#3291ff");
    assert_eq!(t.light.well, Color::rgba(0, 0, 0, 0x0e));
    assert_eq!(t.dark.dialog_primary.to_hex(), "#0091ff");
    assert_eq!((t.row.lg, t.space.control, t.radius.dialog), (48, 8, 38));
}

#[test]
fn empty_object_gives_defaults() {
    assert_eq!(parse("{}").unwrap(), Tokens::default());
}

#[test]
fn partial_file_changes_only_its_keys() {
    let t = parse(r##"{"dark":{"accent":"#ff0000"}}"##).unwrap();
    assert_eq!(t.dark.accent, Color::rgb(255, 0, 0));
    assert_eq!(t.light.accent.to_hex(), "#3291ff");
    assert_eq!(t.dark.surface.to_hex(), "#17181c");
}

#[test]
fn unknown_key_is_an_error() {
    assert!(parse(r##"{"dark":{"acent":"#ff0000"}}"##).is_err());
}

#[test]
fn parse_error_names_the_key() {
    let e = parse(r#"{"dark":{"accent":"red"}}"#).unwrap_err().to_string();
    assert!(e.contains("dark.accent"), "{e}");
}

#[test]
fn not_an_object_is_an_error() {
    assert!(parse("{").is_err());
    assert!(parse("[]").is_err());
}

#[test]
fn defaults_round_trip_through_json() {
    let json = serde_json::to_string(&Tokens::default()).unwrap();
    assert_eq!(parse(&json).unwrap(), Tokens::default());
}

#[test]
fn tempo_reads_quick() {
    assert_eq!(
        parse(r#"{"motion":{"tempo":"quick"}}"#).unwrap().motion.tempo,
        Tempo::Quick
    );
}

#[test]
fn palette_picks_by_mode() {
    let t = Tokens::default();
    assert_eq!(t.palette(true).surface, t.dark.surface);
    assert_eq!(t.palette(false).surface, t.light.surface);
}

/// The track is translucent so it shows on rows lighter than the kit's page,
/// and on the page it is the kit's own grey.
#[test]
fn the_track_on_the_page_is_the_kits_grey() {
    let close = |a: Color, b: Color| {
        let d = |x: u8, y: u8| (i16::from(x) - i16::from(y)).abs();
        d(a.r, b.r) <= 3 && d(a.g, b.g) <= 3 && d(a.b, b.b) <= 3
    };
    let tokens = Tokens::default();
    let light = tokens.palette(false);
    let dark = tokens.palette(true);
    let on_light = light.track.over(light.surface);
    let on_dark = dark.track.over(dark.surface);
    assert!(close(on_light, Color::from_hex("#c6c5c9").unwrap()), "{on_light:?}");
    assert!(close(on_dark, Color::from_hex("#34353b").unwrap()), "{on_dark:?}");
}

/// Clear glass takes the wallpaper's colour unless the file says otherwise, and
/// the page's while the wallpaper's isn't known.
#[test]
fn clear_glass_is_tinted_by_the_wallpaper_unless_told_otherwise() {
    let tokens = Tokens::default();
    for dark in [false, true] {
        let palette = tokens.palette(dark);
        assert_eq!(palette.clear_tint, Tint::Wallpaper);
        assert_eq!(palette.clear_tint_amount, 0.6);
        assert_eq!(palette.wallpaper, None);
        assert_eq!(palette.glass_tint(), palette.surface);
    }
    let mut tokens = tokens;
    tokens.dark.wallpaper = Some(Color::rgb(1, 2, 3));
    assert_eq!(tokens.dark.glass_tint(), Color::rgb(1, 2, 3));

    let tokens = parse(r##"{ "dark": { "clearTint": "#282828" }, "light": { "surface": "#ffffff", "clearTint": "page" } }"##).unwrap();
    assert_eq!(tokens.palette(true).glass_tint(), Color::from_hex("#282828").unwrap());
    assert_eq!(tokens.palette(false).glass_tint(), Color::rgb(255, 255, 255));
}

/// Files written before the wallpaper tint said `null` for the page's colour.
#[test]
fn a_null_tint_is_the_page() {
    let tokens = parse(r#"{ "dark": { "clearTint": null, "clearTintAmount": 0.25 } }"#).unwrap();
    assert_eq!(tokens.dark.clear_tint, Tint::Page);
    assert_eq!(tokens.dark.clear_tint_amount, 0.25);
    assert_eq!(tokens.light.clear_tint, Tint::Wallpaper);
}

#[test]
fn a_wrong_tint_names_its_key() {
    let err = parse(r#"{ "dark": { "clearTint": "purple" } }"#).unwrap_err();
    let message = err.to_string();
    assert!(message.contains("dark.clearTint"), "{message}");
    assert!(message.contains("wallpaper"), "{message}");
}

#[test]
fn font_defaults_to_dm_sans_and_geist_mono() {
    assert_eq!(
        Tokens::default().font,
        FontToken { family: Some("DM Sans".into()), mono: Some("Geist Mono".into()) }
    );
}

#[test]
fn a_font_without_mono_still_parses() {
    let t = parse(r#"{"font": {"family": "Inter"}}"#).unwrap();
    assert_eq!(t.font.family.as_deref(), Some("Inter"));
    assert_eq!(t.font.mono.as_deref(), Some("Geist Mono"));
    let direct: FontToken = serde_json::from_str(r#"{"family": null}"#).unwrap();
    assert_eq!(direct.mono.as_deref(), Some("Geist Mono"));
}

/// The page lets the desktop through unless the file says otherwise.
#[test]
fn the_page_is_see_through_unless_told_otherwise() {
    let tokens = Tokens::default();
    assert_eq!(tokens.dark.page_opacity, 0.7);
    assert_eq!(tokens.light.page_opacity, 0.7);
    let tokens = parse(r##"{ "dark": { "pageOpacity": 1 } }"##).unwrap();
    assert_eq!(tokens.dark.page_opacity, 1.0);
    assert_eq!(tokens.light.page_opacity, 0.7);
}
