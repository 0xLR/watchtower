use watchtower_core::{parse_address, redact, CameraIdentity, CameraInput, Settings};
use watchtower_secrets::{MemorySecrets, SecretStore};
use watchtower_store::Store;

#[tokio::test]
async fn migration_preserves_implicit_go2rtc_for_existing_cameras() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory =
        std::env::temp_dir().join(format!("watchtower-legacy-{}-{nonce}", std::process::id()));
    let migrations = directory.join("migrations");
    std::fs::create_dir_all(&migrations).unwrap();
    let initial = migrations.join("0001_initial.sql");
    std::fs::write(&initial, include_bytes!("../migrations/0001_initial.sql")).unwrap();
    let path = directory.join("legacy.sqlite");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true),
        )
        .await
        .unwrap();
    sqlx::migrate::Migrator::new(migrations.as_path())
        .await
        .unwrap()
        .run(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO cameras(id,name,created_at,sort_order,host,port,path_main,username,source_kind,is_local) VALUES('legacy','Legacy',1,0,'127.0.0.1',8554,'/stream1','','rtsp',1)").execute(&pool).await.unwrap();
    pool.close().await;
    let store = Store::open(&path).await.unwrap();
    assert_eq!(
        store.settings().await.unwrap().media_engine,
        watchtower_core::MediaEngine::Go2rtc
    );
    assert!(store.cameras().await.unwrap()[0].media_engine.is_none());
    assert_eq!(store.cameras().await.unwrap()[0].onvif_port, None);
    assert_eq!(store.identity("legacy").await.unwrap().ptz_supported, None);
    store.close().await;
    std::fs::remove_file(initial).unwrap();
    std::fs::remove_dir(migrations).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(directory).unwrap();
}
#[tokio::test]
async fn persistence_identity_order_and_secret_boundary() {
    let directory =
        std::env::temp_dir().join(format!("watchtower-store-test-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("test.sqlite");
    let store = Store::open(&path).await.unwrap();
    let secret = "unique-watchtower-secret-p@ss";
    let input = CameraInput {
        onvif_port: Some(9090),
        media_engine: Some(watchtower_core::MediaEngine::Retina),
        id: None,
        name: "Front".into(),
        address: "rtsp://viewer:unique-watchtower-secret-p%40ss@192.168.1.30/live".into(),
        username: "".into(),
        password: None,
        path_main: None,
        path_sub: None,
        source_kind: None,
    };
    let parsed = parse_address(&input).unwrap();
    let secrets = MemorySecrets::default();
    secrets
        .set("camera-a", parsed.password.as_deref().unwrap())
        .unwrap();
    let camera = parsed.into_camera("camera-a".into(), "Front".into(), 1, 0);
    let identity = CameraIdentity {
        camera_id: camera.id.clone(),
        mac: Some("aa:bb:cc:dd:ee:ff".into()),
        ..Default::default()
    };
    store.save(&camera, &identity).await.unwrap();
    store.record_onvif(&camera.id, 9090, true).await.unwrap();
    let location = watchtower_core::Coordinates {
        latitude: 45.125,
        longitude: -75.25,
    };
    store
        .set_location(&camera.id, Some(location))
        .await
        .unwrap();
    assert!(store.set_location("missing", Some(location)).await.is_err());
    assert!(store
        .set_location(
            &camera.id,
            Some(watchtower_core::Coordinates {
                latitude: f64::NAN,
                longitude: 0.0
            })
        )
        .await
        .is_err());
    assert_eq!(
        store
            .rename_camera(&camera.id, "Front", "  North entrance  ")
            .await
            .unwrap(),
        "North entrance"
    );
    assert!(store
        .rename_camera(&camera.id, "Front", "Stale")
        .await
        .is_err());
    assert!(store
        .rename_camera("missing", "Front", "Missing")
        .await
        .is_err());
    assert!(store
        .rename_camera(&camera.id, "North entrance", "")
        .await
        .is_err());
    let mut renamed = camera.clone();
    renamed.name = "North entrance".into();
    assert_eq!(store.cameras().await.unwrap()[0], renamed);
    let mut second = camera.clone();
    second.id = "camera-b".into();
    second.name = "Back".into();
    second.sort_order = 1;
    store
        .save(
            &second,
            &CameraIdentity {
                camera_id: second.id.clone(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert!(store
        .reorder(&[camera.id.clone(), camera.id.clone()])
        .await
        .is_err());
    store
        .reorder(&[second.id.clone(), camera.id.clone()])
        .await
        .unwrap();
    let settings = Settings {
        background_sweep: true,
        ..Default::default()
    };
    store.save_settings(&settings).await.unwrap();
    assert!(!store.map_preferences().await.unwrap().enabled);
    store
        .save_map_preferences(&watchtower_core::MapPreferences {
            enabled: true,
            style: watchtower_core::MapStyle::Satellite,
        })
        .await
        .unwrap();
    store.close().await;
    let reopened = Store::open(&path).await.unwrap();
    let cameras = reopened.cameras().await.unwrap();
    assert_eq!(
        cameras[1].media_engine,
        Some(watchtower_core::MediaEngine::Retina)
    );
    assert_eq!(reopened.location(&camera.id).await.unwrap(), Some(location));
    reopened
        .set_location(&second.id, Some(location))
        .await
        .unwrap();
    reopened.set_location(&second.id, None).await.unwrap();
    assert_eq!(reopened.location(&second.id).await.unwrap(), None);
    assert_eq!(cameras[1].name, "North entrance");
    assert_eq!(cameras[1].onvif_port, Some(9090));
    let detected = reopened.identity(&camera.id).await.unwrap();
    assert_eq!(detected.onvif_port, Some(9090));
    assert_eq!(detected.ptz_supported, Some(true));
    assert_eq!(cameras[0].id, second.id);
    assert_eq!(cameras[1].host, "192.168.1.30");
    assert_eq!(
        reopened.identity(&camera.id).await.unwrap().mac,
        identity.mac
    );
    assert!(reopened.settings().await.unwrap().background_sweep);
    let maps = reopened.map_preferences().await.unwrap();
    assert!(maps.enabled);
    assert_eq!(maps.style, watchtower_core::MapStyle::Satellite);
    assert_eq!(secrets.get(&camera.id).unwrap().as_deref(), Some(secret));
    reopened.delete(&camera.id).await.unwrap();
    assert_eq!(reopened.location(&camera.id).await.unwrap(), None);
    assert!(reopened.identity(&camera.id).await.unwrap().mac.is_none());
    reopened.close().await;
    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    for forbidden in [secret, "p%40ss", "rtsp://"] {
        assert!(!text.contains(forbidden), "secret leaked into DB");
    }
    let log = redact(&format!("camera connection failed {}", input.address));
    assert!(!log.contains(secret));
    assert!(!log.contains("rtsp://"));
    assert!(!log.contains("p%40ss"));
    // Delete only this test's explicitly created file and empty directory.
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&directory).unwrap();
}
