use crate::{ptz::Controller, state::AppState};
use std::sync::Arc;
use tauri::Emitter;
use tauri::State;
use watchtower_core::{PtzCapabilities, PtzDirection};

#[tauri::command]
pub async fn ptz_capabilities(
    state: State<'_, Arc<AppState>>,
    ptz: State<'_, Arc<Controller>>,
    app: tauri::AppHandle,
    id: String,
) -> Result<PtzCapabilities, String> {
    let result = ptz.capabilities(&state, &id).await?;
    let _ = app.emit("camera:onvif-updated", &id);
    Ok(result)
}
#[tauri::command]
pub async fn check_onvif(
    state: State<'_, Arc<AppState>>,
    ptz: State<'_, Arc<Controller>>,
    app: tauri::AppHandle,
    id: String,
) -> Result<PtzCapabilities, String> {
    let result = ptz.inspect(&state, &id).await?;
    let _ = app.emit("camera:onvif-updated", &id);
    let _ = app.emit("camera:onvif-settings-changed", &id);
    Ok(result)
}
#[tauri::command]
pub async fn ptz_move(
    state: State<'_, Arc<AppState>>,
    ptz: State<'_, Arc<Controller>>,
    id: String,
    session: String,
    profile: String,
    direction: PtzDirection,
) -> Result<(), String> {
    ptz.nudge(&state, &id, &session, &profile, direction).await
}
#[tauri::command]
pub async fn ptz_stop(
    ptz: State<'_, Arc<Controller>>,
    id: String,
    session: String,
    profile: String,
) -> Result<(), String> {
    ptz.stop(&id, &session, &profile).await
}
#[tauri::command]
pub async fn ptz_release(
    ptz: State<'_, Arc<Controller>>,
    id: String,
    session: String,
) -> Result<(), String> {
    ptz.release(&id, &session).await;
    Ok(())
}
