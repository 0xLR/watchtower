use watchtower_core::*;
use watchtower_netid::is_configured_device;

fn saved() -> (Camera, CameraIdentity) {
    let input = CameraInput {
        onvif_port: None,
        media_engine: None,
        id: None,
        name: "Porch".into(),
        address: "192.168.1.20".into(),
        username: String::new(),
        password: None,
        path_main: None,
        path_sub: None,
        source_kind: None,
    };
    (
        parse_address(&input)
            .unwrap()
            .into_camera("porch".into(), input.name, 1, 0),
        CameraIdentity {
            camera_id: "porch".into(),
            mac: Some("aa:bb:cc:11:22:33".into()),
            onvif_endpoint_uuid: Some("urn:uuid:porch".into()),
            serial: Some("PORCH-123".into()),
            ..Default::default()
        },
    )
}

#[test]
fn hides_saved_address_even_when_discovery_has_no_identity_or_different_port() {
    assert!(is_configured_device(
        &ObservedDevice {
            host: "192.168.1.20".into(),
            port: 2020,
            ..Default::default()
        },
        &[saved()]
    ));
}

#[test]
fn hides_stable_identity_after_an_address_change() {
    for device in [
        ObservedDevice {
            mac: Some("AA-BB-CC-11-22-33".into()),
            ..Default::default()
        },
        ObservedDevice {
            endpoint_uuid: Some("URN:UUID:PORCH".into()),
            ..Default::default()
        },
        ObservedDevice {
            serial: Some("porch-123".into()),
            ..Default::default()
        },
    ] {
        assert!(is_configured_device(
            &ObservedDevice {
                host: "192.168.1.21".into(),
                ..device
            },
            &[saved()]
        ));
    }
}

#[test]
fn keeps_unknown_and_conflicting_devices_visible() {
    assert!(!is_configured_device(
        &ObservedDevice {
            host: "192.168.1.21".into(),
            ..Default::default()
        },
        &[saved()]
    ));
    assert!(!is_configured_device(
        &ObservedDevice {
            host: "192.168.1.20".into(),
            mac: Some("aa:bb:cc:99:88:77".into()),
            ..Default::default()
        },
        &[saved()]
    ));
    assert!(!is_configured_device(
        &ObservedDevice {
            host: "192.168.1.21".into(),
            mac: Some("aa:bb:cc:11:22:33".into()),
            serial: Some("OTHER".into()),
            ..Default::default()
        },
        &[saved()]
    ));
}

#[test]
fn normalizes_saved_hostnames_and_ipv6_addresses() {
    for (saved_host, observed_host) in [
        ("PORCH.local.", "porch.local"),
        ("[fd00::1]", "fd00:0:0:0:0:0:0:1"),
    ] {
        let (mut camera, identity) = saved();
        camera.host = saved_host.into();
        assert!(is_configured_device(
            &ObservedDevice {
                host: observed_host.into(),
                ..Default::default()
            },
            &[(camera, identity)]
        ));
    }
}

#[test]
fn blank_identity_values_do_not_hide_unrelated_devices() {
    let (camera, mut identity) = saved();
    identity.serial = Some(String::new());
    identity.onvif_endpoint_uuid = Some(" ".into());
    assert!(!is_configured_device(
        &ObservedDevice {
            host: "192.168.1.99".into(),
            serial: Some(String::new()),
            endpoint_uuid: Some(String::new()),
            ..Default::default()
        },
        &[(camera, identity)]
    ));
}
