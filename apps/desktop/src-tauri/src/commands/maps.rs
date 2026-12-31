use crate::state::AppState;
use std::sync::Arc;
use tauri::{Emitter, State};
use watchtower_core::{MapConfiguration, MapPreferences};
#[tauri::command]
pub async fn map_configuration(
    state: State<'_, Arc<AppState>>,
) -> Result<MapConfiguration, String> {
    Ok(MapConfiguration {
        preferences: state
            .store
            .map_preferences()
            .await
            .map_err(|e| e.to_string())?,
    })
}
#[tauri::command]
pub async fn save_map_configuration(
    state: State<'_, Arc<AppState>>,
    app: tauri::AppHandle,
    preferences: MapPreferences,
) -> Result<(), String> {
    let _operation = state.operation.lock().await;
    state
        .store
        .save_map_preferences(&preferences)
        .await
        .map_err(|e| e.to_string())?;
    let _ = app.emit("maps:updated", ());
    Ok(())
}
