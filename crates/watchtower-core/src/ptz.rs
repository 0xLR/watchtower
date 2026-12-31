use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Serialize, Deserialize, TS, Debug, PartialEq, Eq)]
#[ts(export, export_to = "../../../packages/ipc-types/PtzDirection.ts")]
#[serde(rename_all = "snake_case")]
pub enum PtzDirection {
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
    ZoomIn,
    ZoomOut,
}
impl PtzDirection {
    pub fn vector(self) -> (f32, f32, f32) {
        match self {
            Self::Up => (0., 1., 0.),
            Self::Down => (0., -1., 0.),
            Self::Left => (-1., 0., 0.),
            Self::Right => (1., 0., 0.),
            Self::UpLeft => (-1., 1., 0.),
            Self::UpRight => (1., 1., 0.),
            Self::DownLeft => (-1., -1., 0.),
            Self::DownRight => (1., -1., 0.),
            Self::ZoomIn => (0., 0., 1.),
            Self::ZoomOut => (0., 0., -1.),
        }
    }
}
#[derive(Clone, Serialize, TS)]
#[ts(export, export_to = "../../../packages/ipc-types/PtzProfile.ts")]
pub struct PtzProfile {
    pub id: String,
    pub name: String,
    pub pan_tilt: bool,
    pub zoom: bool,
}
#[derive(Clone, Serialize, TS)]
#[ts(export, export_to = "../../../packages/ipc-types/PtzCapabilities.ts")]
pub struct PtzCapabilities {
    pub onvif_port: Option<u16>,
    pub session_id: String,
    pub profiles: Vec<PtzProfile>,
}

/// Manual overrides are exclusive; automatic checks prefer discovery hints,
/// then the last confirmed service port, then standard camera ports.
pub fn onvif_ports(
    manual: Option<u16>,
    detected: Option<u16>,
    advertised: Option<u16>,
) -> Vec<u16> {
    if let Some(port) = manual {
        return if port == 0 { vec![] } else { vec![port] };
    }
    let mut ports = Vec::new();
    for port in [advertised, detected, Some(2020), Some(80), Some(8080)]
        .into_iter()
        .flatten()
    {
        if port > 0 && !ports.contains(&port) {
            ports.push(port);
        }
    }
    ports
}
