use watchtower_core::camera_name;
#[test]
fn camera_names_are_trimmed_bounded_and_safe_for_display() {
    assert_eq!(camera_name("  Front entrance  ").unwrap(), "Front entrance");
    assert_eq!(camera_name("庭のカメラ").unwrap(), "庭のカメラ");
    for value in [
        "".into(),
        "   ".into(),
        "a".repeat(121),
        "庭".repeat(41),
        "rtsp://viewer:secret@camera/stream".into(),
        "Front\nentrance".into(),
    ] {
        assert!(camera_name(&value).is_err());
    }
}
