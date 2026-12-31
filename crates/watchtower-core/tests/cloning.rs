use watchtower_core::*;

fn camera() -> Camera {
    let input = CameraInput {
        onvif_port: Some(9090),
        media_engine: Some(MediaEngine::Retina),
        id: None,
        name: "Porch".into(),
        address: "192.168.1.20".into(),
        username: "viewer".into(),
        password: None,
        path_main: Some("/stream1".into()),
        path_sub: Some("/stream2".into()),
        source_kind: Some("onvif_discovered".into()),
    };
    parse_address(&input)
        .unwrap()
        .into_camera("porch".into(), input.name, 1, 7)
}

#[test]
fn clone_preserves_connection_and_identity_with_new_id_and_append_position() {
    let original = camera();
    let identity = CameraIdentity {
        camera_id: original.id.clone(),
        mac: Some("aa:bb:cc:11:22:33".into()),
        onvif_port: Some(9090),
        ptz_supported: Some(true),
        ..Default::default()
    };
    let (copy, copied_identity) = cloned_configuration(
        &original,
        &identity,
        std::slice::from_ref(&original),
        "new-id".into(),
        20,
    );
    let mut expected = original.clone();
    expected.id = "new-id".into();
    expected.name = "Porch (copy)".into();
    expected.created_at = 20;
    expected.sort_order = 8;
    assert_eq!(copy, expected);
    assert_eq!(copied_identity.camera_id, copy.id);
    assert_eq!(copied_identity.mac, identity.mac);
    assert_eq!(copied_identity.onvif_port, Some(9090));
    assert_eq!(copied_identity.ptz_supported, Some(true));
    assert_eq!(original.id, "porch");
}

#[test]
fn clone_names_are_unique_and_bounded_without_splitting_utf8() {
    let mut original = camera();
    original.name = "庭".repeat(40);
    let identity = CameraIdentity::default();
    let (first, _) = cloned_configuration(
        &original,
        &identity,
        std::slice::from_ref(&original),
        "one".into(),
        2,
    );
    let (second, _) = cloned_configuration(
        &original,
        &identity,
        &[original.clone(), first.clone()],
        "two".into(),
        3,
    );
    assert!(first.name.len() <= 120);
    assert!(first.name.ends_with(" (copy)"));
    assert!(second.name.len() <= 120);
    assert!(second.name.ends_with(" (copy 2)"));
    assert_ne!(first.name, second.name);
    assert_eq!(second.sort_order, first.sort_order + 1);
}

#[test]
fn clone_name_avoids_case_insensitive_collisions() {
    let original = camera();
    let mut existing = original.clone();
    existing.name = "PORCH (COPY)".into();
    let (copy, _) = cloned_configuration(
        &original,
        &CameraIdentity::default(),
        &[original.clone(), existing],
        "copy".into(),
        2,
    );
    assert_eq!(copy.name, "Porch (copy 2)");
}
