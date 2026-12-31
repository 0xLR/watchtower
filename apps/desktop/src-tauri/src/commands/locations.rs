use crate::state::AppState;
use std::sync::Arc;
use tauri::{Emitter, State};
use watchtower_core::Coordinates;
#[tauri::command]
pub async fn save_camera_location(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    id: String,
    location: Option<Coordinates>,
) -> Result<(), String> {
    let _operation = state.operation.lock().await;
    state
        .store
        .set_location(&id, location)
        .await
        .map_err(|e| e.to_string())?;
    let _ = app.emit("camera:location-updated", &id);
    Ok(())
}
