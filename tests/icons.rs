use cosmic_glass::icons::Icon;

#[test]
fn every_icon_is_a_line_drawing_in_the_text_colour() {
    for icon in Icon::ALL {
        let svg = std::str::from_utf8(icon.svg()).unwrap();
        assert!(svg.contains("<svg"), "{icon:?}");
        assert!(svg.contains(r#"stroke="currentColor""#), "{icon:?}");
        assert!(icon.handle().symbolic, "{icon:?}");
    }
}

#[test]
fn theme_names_find_the_kits_icons() {
    assert_eq!(Icon::for_name("go-next-symbolic"), Some(Icon::ChevronRight));
    assert_eq!(Icon::for_name("go-next"), Some(Icon::ChevronRight));
    assert_eq!(Icon::for_name("user-home-symbolic"), Some(Icon::House));
    assert_eq!(Icon::for_name("folder-download-symbolic"), Some(Icon::Download));
    assert_eq!(Icon::for_name("drive-harddisk-solidstate-symbolic"), Some(Icon::HardDrive));
    assert_eq!(Icon::for_name("drive-removable-media-usb-symbolic"), Some(Icon::Usb));
    assert_eq!(Icon::for_name("window-close-symbolic"), Some(Icon::X));
    assert_eq!(Icon::for_name("view-more-symbolic"), Some(Icon::EllipsisVertical));
    assert_eq!(Icon::for_name("audio-volume-high-symbolic"), None);
    assert_eq!(Icon::for_name(""), None);
}
