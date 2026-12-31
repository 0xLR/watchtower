use watchtower_core::*;

#[test]
fn manual_onvif_port_wins_and_auto_candidates_are_unique() {
    assert_eq!(onvif_ports(Some(9090), Some(2020), Some(80)), vec![9090]);
    assert_eq!(
        onvif_ports(None, Some(2020), Some(9090)),
        vec![9090, 2020, 80, 8080]
    );
    assert_eq!(onvif_ports(None, Some(80), Some(80)), vec![80, 2020, 8080]);
    assert!(onvif_ports(Some(0), None, None).is_empty());
}

#[test]
fn old_inputs_default_to_auto_and_new_ports_survive_parsing() {
    let mut input: CameraInput = serde_json::from_value(serde_json::json!({
        "id":null,"name":"Camera","address":"192.168.1.20","username":"","password":null,
        "path_main":null,"path_sub":null,"source_kind":null
    }))
    .unwrap();
    assert_eq!(input.onvif_port, None);
    input.onvif_port = Some(9090);
    let camera = parse_address(&input)
        .unwrap()
        .into_camera("id".into(), input.name.clone(), 1, 0);
    assert_eq!(camera.onvif_port, Some(9090));
    input.onvif_port = Some(0);
    assert!(parse_address(&input).is_err());
}
