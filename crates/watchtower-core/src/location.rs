use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../packages/ipc-types/Coordinates.ts")]
pub struct Coordinates {
    pub latitude: f64,
    pub longitude: f64,
}
impl Coordinates {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.latitude.is_finite()
            && self.longitude.is_finite()
            && (-90.0..=90.0).contains(&self.latitude)
            && (-180.0..=180.0).contains(&self.longitude)
        {
            Ok(())
        } else {
            Err("Latitude must be between -90 and 90 and longitude between -180 and 180.")
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "../../../packages/ipc-types/MapStyle.ts")]
pub enum MapStyle {
    #[default]
    Street,
    Satellite,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../../packages/ipc-types/MapPreferences.ts")]
pub struct MapPreferences {
    pub enabled: bool,
    pub style: MapStyle,
}
#[derive(Serialize, TS)]
#[ts(export, export_to = "../../../packages/ipc-types/MapConfiguration.ts")]
pub struct MapConfiguration {
    pub preferences: MapPreferences,
}
