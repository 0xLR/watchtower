use crate::state::AppState;
use std::sync::Arc;
use tauri::State;
use watchtower_core::{Discoverer, NetworkInterface, ObservedDevice, ScanResult};
#[tauri::command]
pub async fn network_interfaces() -> Result<Vec<NetworkInterface>, String> {
    tokio::task::spawn_blocking(watchtower_discovery::interfaces)
        .await
        .map_err(|_| "Interface enumeration failed".to_string())?
}
#[tauri::command]
pub async fn scan_cameras(
    state: State<'_, Arc<AppState>>,
    interfaces: Vec<String>,
    sweep: bool,
) -> Result<ScanResult, String> {
    let _scan = state
        .scan_lock
        .try_lock()
        .map_err(|_| "A network scan is already running")?;
    let mut result = tokio::time::timeout(
        std::time::Duration::from_secs(55),
        watchtower_discovery::LocalNetwork.discover(&interfaces, sweep),
    )
    .await
    .map_err(|_| "Scan timed out. Try selecting fewer interfaces.")??;
    *state.observations.write().await = result.devices.clone();
    let mut saved = Vec::new();
    for camera in state.store.cameras().await.map_err(|e| e.to_string())? {
        let identity = state
            .store
            .identity(&camera.id)
            .await
            .map_err(|e| e.to_string())?;
        saved.push((camera, identity));
    }
    result
        .devices
        .retain(|device| !watchtower_netid::is_configured_device(device, &saved));
    Ok(result)
}
pub async fn capture_identity(
    state: &AppState,
    camera: &watchtower_core::Camera,
    password: Option<&str>,
) -> watchtower_core::CameraIdentity {
    use watchtower_core::NeighborTable;
    let previous = state
        .store
        .cameras()
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|c| c.id == camera.id);
    let reset_onvif = previous
        .as_ref()
        .is_some_and(|old| old.onvif_port != camera.onvif_port);
    let mut identity = if previous.as_ref().is_some_and(|old| old.host == camera.host) {
        state.store.identity(&camera.id).await.unwrap_or_default()
    } else {
        watchtower_core::CameraIdentity::default()
    };
    identity.camera_id = camera.id.clone();
    identity.ptz_supported = None;
    if reset_onvif {
        identity.onvif_port = None;
    }
    if !camera.is_local {
        return identity;
    }
    let _ = watchtower_discovery::probe(&camera.host, camera.port).await;
    let devices = watchtower_discovery::LocalNetwork
        .neighbors()
        .await
        .unwrap_or_default();
    if let Some(device) = devices.iter().find(|d| d.host == camera.host) {
        if device.mac.as_ref().is_some_and(|mac| {
            devices
                .iter()
                .filter(|d| d.mac.as_ref() == Some(mac))
                .count()
                == 1
        }) {
            identity.mac = device.mac.clone();
        }
    }
    let mut observed = state.observations.read().await.clone();
    let selected = state
        .store
        .settings()
        .await
        .map(|s| s.selected_interfaces)
        .unwrap_or_default();
    if !selected.is_empty() {
        if let Ok(Ok(scan)) = tokio::time::timeout(
            std::time::Duration::from_secs(15),
            watchtower_discovery::LocalNetwork.discover(&selected, false),
        )
        .await
        {
            observed.extend(scan.devices);
        }
    }
    if let Some(device) = observed
        .iter()
        .find(|d: &&ObservedDevice| d.host == camera.host)
    {
        identity.onvif_endpoint_uuid = device
            .endpoint_uuid
            .clone()
            .or(identity.onvif_endpoint_uuid);
        identity.serial = device.serial.clone().or(identity.serial);
        identity.model = device.model.clone().or(identity.model);
    }
    let discovered_port = observed
        .iter()
        .find(|d| d.host == camera.host)
        .and_then(|d| d.onvif_port);
    let ports =
        watchtower_core::onvif_ports(camera.onvif_port, identity.onvif_port, discovered_port);
    for port in ports {
        if let Ok(info) =
            watchtower_onvif::device_info(&camera.host, port, &camera.username, password).await
        {
            identity.onvif_port = Some(port);
            identity.serial = info.serial.or(identity.serial);
            identity.model = info.model.or(identity.model);
            break;
        }
    }
    identity.last_seen_at = Some(crate::state::now());
    identity.last_seen_host = Some(camera.host.clone());
    identity
}
