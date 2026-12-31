use crate::state::{now, AppState};
use watchtower_core::{cloned_configuration, StreamStatus};

impl AppState {
    pub async fn clone_camera(&self, id: &str) -> Result<String, String> {
        let _guard = self.operation.lock().await;
        let cameras = self
            .store
            .cameras()
            .await
            .map_err(|error| error.to_string())?;
        let original = cameras
            .iter()
            .find(|camera| camera.id == id)
            .ok_or("Camera not found")?;
        let identity = self
            .store
            .identity(id)
            .await
            .map_err(|error| error.to_string())?;
        let password = self.password(id).await?;
        let (camera, identity) = cloned_configuration(
            original,
            &identity,
            &cameras,
            uuid::Uuid::new_v4().to_string(),
            now(),
        );
        if let Some(password) = &password {
            if let Err(error) = self.set_password(&camera.id, Some(password.clone())).await {
                let _ = self.set_password(&camera.id, None).await;
                return Err(error);
            }
        }
        if let Err(error) = self.store.save(&camera, &identity).await {
            if password.is_some() {
                let _ = self.set_password(&camera.id, None).await;
            }
            return Err(error.to_string());
        }
        // Like a tested save, a persisted clone remains saved if media is offline.
        // Playback reconciles it later; shared URLs reuse the media registration.
        if self
            .register_with(&camera, password.as_deref())
            .await
            .is_err()
        {
            self.statuses
                .write()
                .await
                .insert(camera.id.clone(), StreamStatus::Unreachable);
        }
        Ok(camera.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Arc};
    use tokio::sync::{Mutex, RwLock};
    use watchtower_core::*;
    use watchtower_secrets::{MemorySecrets, SecretError, SecretStore};
    use watchtower_store::Store;

    async fn fixture() -> (AppState, Arc<MemorySecrets>) {
        let secrets = Arc::new(MemorySecrets::default());
        let store = Store::open(std::path::Path::new(":memory:")).await.unwrap();
        let input = CameraInput {
            onvif_port: None,
            media_engine: Some(MediaEngine::Retina),
            id: None,
            name: "Porch".into(),
            address: "192.168.1.20".into(),
            username: "viewer".into(),
            password: None,
            path_main: None,
            path_sub: None,
            source_kind: None,
        };
        let camera = parse_address(&input)
            .unwrap()
            .into_camera("source".into(), input.name, 1, 0);
        store
            .save(
                &camera,
                &CameraIdentity {
                    camera_id: camera.id.clone(),
                    serial: Some("PORCH-123".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        secrets.set(&camera.id, "synthetic-clone-password").unwrap();
        (
            AppState {
                store,
                secrets: secrets.clone(),
                media: Err("Media unavailable in offline test".into()),
                active_streams: RwLock::new(HashMap::new()),
                scan_lock: Mutex::new(()),
                observations: RwLock::new(Vec::new()),
                tested: Mutex::new(HashMap::new()),
                operation: Mutex::new(()),
                statuses: RwLock::new(HashMap::new()),
            },
            secrets,
        )
    }

    #[tokio::test]
    async fn clone_is_independent_preserves_credentials_and_works_offline() {
        let (state, secrets) = fixture().await;
        let id = state.clone_camera("source").await.unwrap();
        let cameras = state.store.cameras().await.unwrap();
        assert_eq!(cameras.len(), 2);
        assert_ne!(id, "source");
        assert_eq!(cameras[1].name, "Porch (copy)");
        assert_eq!(cameras[1].path_main, cameras[0].path_main);
        assert_eq!(cameras[1].media_engine, cameras[0].media_engine);
        assert_eq!(
            state.store.identity(&id).await.unwrap().serial.as_deref(),
            Some("PORCH-123")
        );
        assert_eq!(secrets.get(&id).unwrap(), secrets.get("source").unwrap());
        let snapshot = serde_json::to_string(&state.snapshot().await.unwrap()).unwrap();
        assert!(!snapshot.contains("synthetic-clone-password"));
        assert!(!snapshot.contains("rtsp://"));
        secrets.set(&id, "changed-copy-only").unwrap();
        state.set_password(&id, None).await.unwrap();
        state.store.delete(&id).await.unwrap();
        assert_eq!(
            secrets.get("source").unwrap().as_deref(),
            Some("synthetic-clone-password")
        );
        assert_eq!(state.store.cameras().await.unwrap().len(), 1);
    }

    struct LockedAll;
    impl SecretStore for LockedAll {
        fn get(&self, _: &str) -> Result<Option<String>, SecretError> {
            Err(SecretError)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
            Err(SecretError)
        }
        fn delete(&self, _: &str) -> Result<(), SecretError> {
            Err(SecretError)
        }
    }
    #[tokio::test]
    async fn rename_works_offline_with_locked_credentials_and_preserves_clone_and_location() {
        let (mut state, secrets) = fixture().await;
        let copy = state.clone_camera("source").await.unwrap();
        let original = state.store.cameras().await.unwrap()[0].clone();
        let identity = state.store.identity("source").await.unwrap();
        let location = Coordinates {
            latitude: 40.0,
            longitude: -75.0,
        };
        state
            .store
            .set_location("source", Some(location))
            .await
            .unwrap();
        state.tested.lock().await.insert(
            "old-receipt".into(),
            crate::state::Tested {
                previous: Some(original.clone()),
                camera: original.clone(),
                password: None,
                expires: std::time::Instant::now() + std::time::Duration::from_secs(60),
            },
        );
        state.secrets = Arc::new(LockedAll);
        assert_eq!(
            state
                .rename_camera("source", "Porch", " New porch ")
                .await
                .unwrap(),
            "New porch"
        );
        assert!(state.tested.lock().await.is_empty());
        let mut expected = original;
        expected.name = "New porch".into();
        assert_eq!(state.store.cameras().await.unwrap()[0], expected);
        assert_eq!(state.store.identity("source").await.unwrap(), identity);
        assert_eq!(
            state.store.location("source").await.unwrap(),
            Some(location)
        );
        assert_eq!(state.store.cameras().await.unwrap()[1].name, "Porch (copy)");
        assert_eq!(secrets.get("source").unwrap(), secrets.get(&copy).unwrap());
        assert!(state
            .rename_camera("source", "Porch", "Stale")
            .await
            .is_err());
    }

    #[tokio::test]
    async fn saved_edit_receipts_preserve_replace_and_explicitly_clear_only_the_selected_credential(
    ) {
        let (state, secrets) = fixture().await;
        let copy = state.clone_camera("source").await.unwrap();
        let identity = state.store.identity("source").await.unwrap();
        let mut local = state.store.cameras().await.unwrap()[0].clone();
        // Loopback/non-local fixture avoids physical network identity capture.
        local.host = "127.0.0.1".into();
        local.is_local = false;
        state.store.save(&local, &identity).await.unwrap();
        for (password, expected) in [
            (None, "synthetic-clone-password"),
            (Some("synthetic-replacement"), "synthetic-replacement"),
            (Some(""), ""),
        ] {
            let previous = state
                .store
                .cameras()
                .await
                .unwrap()
                .into_iter()
                .find(|camera| camera.id == "source")
                .unwrap();
            let mut edited = previous.clone();
            edited.username = format!("viewer-{}", expected.len());
            state.tested.lock().await.insert(
                "edit-receipt".into(),
                crate::state::Tested {
                    previous: Some(previous),
                    camera: edited,
                    password: password.map(str::to_owned),
                    expires: std::time::Instant::now() + std::time::Duration::from_secs(60),
                },
            );
            state.save_camera("edit-receipt").await.unwrap();
            assert_eq!(secrets.get("source").unwrap().as_deref(), Some(expected));
            assert_eq!(
                secrets.get(&copy).unwrap().as_deref(),
                Some("synthetic-clone-password")
            );
            assert!(state.save_camera("edit-receipt").await.is_err());
        }
    }

    struct LockedWrites(Arc<MemorySecrets>);
    #[tokio::test]
    async fn credential_free_camera_clone_needs_no_password() {
        let (state, secrets) = fixture().await;
        state.set_password("source", None).await.unwrap();
        let id = state.clone_camera("source").await.unwrap();
        assert!(secrets.get(&id).unwrap().is_none());
        assert_eq!(state.store.cameras().await.unwrap().len(), 2);
    }
    impl SecretStore for LockedWrites {
        fn get(&self, id: &str) -> Result<Option<String>, SecretError> {
            self.0.get(id)
        }
        fn set(&self, _: &str, _: &str) -> Result<(), SecretError> {
            Err(SecretError)
        }
        fn delete(&self, id: &str) -> Result<(), SecretError> {
            self.0.delete(id)
        }
    }
    #[tokio::test]
    async fn failed_credential_copy_and_missing_source_create_no_camera() {
        let (mut state, secrets) = fixture().await;
        state.secrets = Arc::new(LockedWrites(secrets.clone()));
        assert!(state.clone_camera("source").await.is_err());
        assert!(state.clone_camera("missing").await.is_err());
        assert_eq!(state.store.cameras().await.unwrap().len(), 1);
        assert!(secrets.get("source").unwrap().is_some());
    }

    struct CloseDatabaseOnWrite {
        secrets: Arc<MemorySecrets>,
        store: Store,
        new_id: Arc<std::sync::Mutex<Option<String>>>,
    }
    impl SecretStore for CloseDatabaseOnWrite {
        fn get(&self, id: &str) -> Result<Option<String>, SecretError> {
            self.secrets.get(id)
        }
        fn set(&self, id: &str, password: &str) -> Result<(), SecretError> {
            self.secrets.set(id, password)?;
            *self.new_id.lock().unwrap() = Some(id.into());
            tokio::runtime::Handle::current().block_on(self.store.close());
            Ok(())
        }
        fn delete(&self, id: &str) -> Result<(), SecretError> {
            self.secrets.delete(id)
        }
    }
    #[tokio::test]
    async fn database_failure_removes_only_the_new_credential() {
        let (mut state, secrets) = fixture().await;
        let new_id = Arc::new(std::sync::Mutex::new(None));
        state.secrets = Arc::new(CloseDatabaseOnWrite {
            secrets: secrets.clone(),
            store: state.store.clone(),
            new_id: new_id.clone(),
        });
        assert!(state.clone_camera("source").await.is_err());
        let id = new_id.lock().unwrap().clone().unwrap();
        assert!(secrets.get(&id).unwrap().is_none());
        assert!(secrets.get("source").unwrap().is_some());
    }
}
