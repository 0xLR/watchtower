use watchtower_core::{MapPreferences, MapStyle};
#[test]
fn maps_default_offline_and_accept_only_known_styles() {
    let prefs = MapPreferences::default();
    assert!(!prefs.enabled);
    assert_eq!(prefs.style, MapStyle::Street);
    assert_eq!(
        serde_json::from_str::<MapStyle>("\"satellite\"").unwrap(),
        MapStyle::Satellite
    );
    assert!(serde_json::from_str::<MapStyle>("\"custom-url\"").is_err());
}
