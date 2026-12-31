use watchtower_core::PtzDirection;

#[test]
fn ptz_directions_have_bounded_vectors_and_stable_ipc_names() {
    for (name, expected) in [
        ("up", (0.0, 1.0, 0.0)),
        ("down", (0.0, -1.0, 0.0)),
        ("left", (-1.0, 0.0, 0.0)),
        ("right", (1.0, 0.0, 0.0)),
        ("up_left", (-1.0, 1.0, 0.0)),
        ("down_right", (1.0, -1.0, 0.0)),
        ("zoom_in", (0.0, 0.0, 1.0)),
        ("zoom_out", (0.0, 0.0, -1.0)),
    ] {
        let direction: PtzDirection = serde_json::from_value(serde_json::json!(name)).unwrap();
        assert_eq!(direction.vector(), expected);
        assert_eq!(serde_json::to_value(direction).unwrap(), name);
    }
    assert!(serde_json::from_value::<PtzDirection>(serde_json::json!("arbitrary-motion")).is_err());
}
