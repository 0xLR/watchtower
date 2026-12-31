use crate::state::AppState;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::Emitter;
use tokio::sync::{Mutex, RwLock};
use watchtower_core::{onvif_ports, Camera, PtzCapabilities, PtzDirection};
use watchtower_onvif::ptz::{PtzDiscovery, PtzSession};

struct Context {
    camera: Camera,
    password: Option<String>,
    session: PtzSession,
    loaded: Instant,
    movement: Mutex<()>,
    revision: AtomicU64,
    active: std::sync::Mutex<Option<String>>,
}
impl Context {
    async fn cancel(&self) {
        self.revision.fetch_add(1, Ordering::SeqCst);
        let active = self
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        if let Some(profile) = active {
            let _ = self.session.stop(&profile).await;
        }
    }
}
pub struct Controller {
    sessions: RwLock<HashMap<String, Arc<Context>>>,
    checks: RwLock<HashMap<String, Arc<Mutex<()>>>>,
    discovery: tokio::sync::Semaphore,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            checks: RwLock::new(HashMap::new()),
            discovery: tokio::sync::Semaphore::new(4),
        }
    }
}
impl Controller {
    pub fn schedule_probe(
        self: &Arc<Self>,
        state: Arc<AppState>,
        app: tauri::AppHandle,
        id: String,
    ) {
        let controller = self.clone();
        tauri::async_runtime::spawn(async move {
            let _ = controller.discover(&state, &id).await;
            let _ = app.emit("camera:onvif-updated", &id);
            let _ = app.emit("camera:onvif-settings-changed", &id);
        });
    }
    pub async fn inspect(&self, state: &AppState, id: &str) -> Result<PtzCapabilities, String> {
        let (_, _, discovered) = self.discover(state, id).await?;
        let mut capabilities = discovered
            .session
            .as_ref()
            .map(PtzSession::capabilities)
            .unwrap_or(PtzCapabilities {
                session_id: String::new(),
                onvif_port: Some(discovered.port),
                profiles: vec![],
            });
        // A settings check returns observations, never a movement session.
        capabilities.session_id.clear();
        Ok(capabilities)
    }
    async fn discover(
        &self,
        state: &AppState,
        id: &str,
    ) -> Result<(Camera, Option<String>, PtzDiscovery), String> {
        let initial = camera(state, id).await?;
        if !initial.is_local || !watchtower_core::is_private(&initial.host) {
            return Err("PTZ requires a local camera with ONVIF enabled.".into());
        }
        let check = self
            .checks
            .write()
            .await
            .entry(id.into())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone();
        let _check = check.lock().await;
        let _slot = self
            .discovery
            .acquire()
            .await
            .map_err(|_| "ONVIF discovery is unavailable.")?;
        let camera = camera(state, id).await?;
        if !camera.is_local || !watchtower_core::is_private(&camera.host) {
            return Err("PTZ requires a local camera with ONVIF enabled.".into());
        }
        let password = state.password(id).await?;
        let identity = state
            .store
            .identity(id)
            .await
            .map_err(|error| error.to_string())?;
        let advertised = state
            .observations
            .read()
            .await
            .iter()
            .find(|device| device.host == camera.host)
            .and_then(|device| device.onvif_port);
        let ports = onvif_ports(camera.onvif_port, identity.onvif_port, advertised);
        let discovered = tokio::time::timeout(
            Duration::from_secs(25),
            PtzSession::discover_with_port(
                &camera.host,
                &ports,
                &camera.username,
                password.as_deref(),
            ),
        )
        .await
        .map_err(|_| "ONVIF PTZ check timed out. Check the port and camera account.")?
        .map_err(|error| error.to_string())?;
        let _operation = state.operation.lock().await;
        let current = self::camera(state, id).await?;
        let current_password = state.password(id).await?;
        if !target_unchanged(
            &camera,
            &current,
            password.as_deref(),
            current_password.as_deref(),
        ) {
            return Err(
                "Camera settings changed during ONVIF discovery. Check again after saving.".into(),
            );
        }
        let supported = discovered
            .session
            .as_ref()
            .is_some_and(|session| !session.capabilities().profiles.is_empty());
        state
            .store
            .record_onvif(id, discovered.port, supported)
            .await
            .map_err(|error| error.to_string())?;
        Ok((camera, password, discovered))
    }
    pub async fn capabilities(
        &self,
        state: &AppState,
        id: &str,
    ) -> Result<PtzCapabilities, String> {
        let previous = self.sessions.write().await.remove(id);
        if let Some(previous) = previous {
            previous.cancel().await;
        }
        let (camera, password, discovered) = self.discover(state, id).await?;
        let Some(session) = discovered.session else {
            return Ok(PtzCapabilities {
                onvif_port: Some(discovered.port),
                session_id: String::new(),
                profiles: vec![],
            });
        };
        let capabilities = session.capabilities();
        let context = Arc::new(Context {
            camera,
            password,
            session,
            loaded: Instant::now(),
            movement: Mutex::new(()),
            revision: AtomicU64::new(0),
            active: std::sync::Mutex::new(None),
        });
        let mut sessions = self.sessions.write().await;
        sessions.retain(|_, context| context.loaded.elapsed() < Duration::from_secs(600));
        if sessions.len() >= 64 {
            return Err("Close unused PTZ panels before checking another camera.".into());
        }
        sessions.insert(id.into(), context);
        Ok(capabilities)
    }
    async fn context(&self, id: &str, session: &str) -> Result<Arc<Context>, String> {
        self.sessions
            .read()
            .await
            .get(id)
            .filter(|context| context.session.capabilities().session_id == session)
            .cloned()
            .ok_or_else(|| "PTZ controls expired. Check controls again.".into())
    }
    pub async fn nudge(
        &self,
        state: &AppState,
        id: &str,
        session: &str,
        profile: &str,
        direction: PtzDirection,
    ) -> Result<(), String> {
        let context = self.context(id, session).await?;
        let revision = context.revision.load(Ordering::SeqCst);
        let _movement = context
            .movement
            .try_lock()
            .map_err(|_| "A PTZ movement is already in progress.")?;
        let _operation = state.operation.lock().await;
        // Re-read saved configuration and credentials so stale panels cannot keep
        // actuating after an edit, removal, or address recovery.
        let camera = camera(state, id).await?;
        let password = state.password(id).await?;
        if !target_unchanged(
            &context.camera,
            &camera,
            context.password.as_deref(),
            password.as_deref(),
        ) || context.loaded.elapsed() >= Duration::from_secs(600)
        {
            return Err(
                "Camera settings changed or PTZ controls expired. Check controls again.".into(),
            );
        }
        if revision != context.revision.load(Ordering::SeqCst) {
            return Err("PTZ movement canceled.".into());
        }
        *context
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = Some(profile.into());
        let result = context
            .session
            .nudge(profile, direction)
            .await
            .map_err(|error| error.to_string());
        context
            .active
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        result
    }
    pub async fn stop(&self, id: &str, session: &str, profile: &str) -> Result<(), String> {
        let context = self.context(id, session).await?;
        context.revision.fetch_add(1, Ordering::SeqCst);
        context
            .session
            .stop(profile)
            .await
            .map_err(|error| error.to_string())
    }
    pub async fn release(&self, id: &str, session: &str) {
        let context = {
            let mut sessions = self.sessions.write().await;
            if sessions
                .get(id)
                .is_some_and(|context| context.session.capabilities().session_id == session)
            {
                sessions.remove(id)
            } else {
                None
            }
        };
        if let Some(context) = context {
            context.cancel().await;
        }
    }
    pub async fn shutdown(&self) {
        let contexts = std::mem::take(&mut *self.sessions.write().await);
        for context in contexts.into_values() {
            context.cancel().await;
        }
    }
}
async fn camera(state: &AppState, id: &str) -> Result<Camera, String> {
    state
        .store
        .cameras()
        .await
        .map_err(|error| error.to_string())?
        .into_iter()
        .find(|camera| camera.id == id)
        .ok_or_else(|| "Camera not found.".into())
}
fn target_unchanged(
    previous: &Camera,
    current: &Camera,
    previous_password: Option<&str>,
    password: Option<&str>,
) -> bool {
    current.is_local
        && current.id == previous.id
        && current.host == previous.host
        && current.port == previous.port
        && current.onvif_port == previous.onvif_port
        && current.path_main == previous.path_main
        && current.path_sub == previous.path_sub
        && current.username == previous.username
        && previous_password == password
}

#[cfg(test)]
mod tests {
    use super::*;
    use watchtower_core::{parse_address, CameraInput};
    #[test]
    fn camera_or_credential_changes_invalidate_controls_but_rename_does_not() {
        let input = CameraInput {
            onvif_port: None,
            media_engine: None,
            id: None,
            name: "Camera".into(),
            address: "192.168.1.20".into(),
            username: "viewer".into(),
            password: None,
            path_main: None,
            path_sub: None,
            source_kind: None,
        };
        let original =
            parse_address(&input)
                .unwrap()
                .into_camera("camera".into(), input.name, 1, 0);
        let mut renamed = original.clone();
        renamed.name = "Renamed".into();
        renamed.sort_order = 4;
        assert!(target_unchanged(
            &original,
            &renamed,
            Some("synthetic"),
            Some("synthetic")
        ));
        for field in [
            "host",
            "username",
            "path",
            "port",
            "onvif_port",
            "local",
            "id",
        ] {
            let mut changed = original.clone();
            match field {
                "host" => changed.host = "192.168.1.21".into(),
                "username" => changed.username = "other".into(),
                "path" => changed.path_main = "/other".into(),
                "port" => changed.port = 8554,
                "onvif_port" => changed.onvif_port = Some(9090),
                "local" => changed.is_local = false,
                _ => changed.id = "other".into(),
            }
            assert!(!target_unchanged(
                &original,
                &changed,
                Some("synthetic"),
                Some("synthetic")
            ));
        }
        assert!(!target_unchanged(
            &original,
            &original,
            Some("synthetic"),
            Some("changed")
        ));
    }
}
