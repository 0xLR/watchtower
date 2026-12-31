//! Camera-scoped ONVIF PTZ. Credentials and service/profile tokens stay in Rust.
use crate::{ptz_model::*, soap::SoapClient};
use std::time::Duration;
use watchtower_core::{PtzCapabilities, PtzDirection, PtzProfile};

#[derive(Debug, thiserror::Error)]
pub enum PtzError {
    #[error("ONVIF PTZ could not connect. Enable ONVIF and check its port and camera account.")]
    Connection,
    #[error("The camera rejected ONVIF access. Check the saved camera account, PTZ permissions, and camera clock.")]
    Authentication,
    #[error("The camera returned an unsupported ONVIF PTZ response.")]
    Response,
    #[error("This camera profile does not support that bounded PTZ movement.")]
    Unsupported,
}

const DEVICE: &str = "http://www.onvif.org/ver10/device/wsdl";
const MEDIA: &str = "http://www.onvif.org/ver10/media/wsdl";
const PTZ: &str = "http://www.onvif.org/ver20/ptz/wsdl";
struct Profile {
    id: String,
    raw: RawProfile,
    options: Options,
}
pub struct PtzSession {
    port: u16,
    id: String,
    soap: SoapClient,
    endpoint: reqwest::Url,
    profiles: Vec<Profile>,
}
pub struct PtzDiscovery {
    pub port: u16,
    pub session: Option<PtzSession>,
}
impl PtzSession {
    /// Read capabilities only. This function never moves the camera.
    pub async fn discover(
        host: &str,
        ports: &[u16],
        username: &str,
        password: Option<&str>,
    ) -> Result<Option<Self>, PtzError> {
        Ok(Self::discover_with_port(host, ports, username, password)
            .await?
            .session)
    }
    pub async fn discover_with_port(
        host: &str,
        ports: &[u16],
        username: &str,
        password: Option<&str>,
    ) -> Result<PtzDiscovery, PtzError> {
        if !watchtower_core::is_private(host) && host != "127.0.0.1" && host != "::1" {
            return Err(PtzError::Connection);
        }
        let soap = SoapClient::new(host, username, password)?;
        let mut failure = PtzError::Connection;
        for port in ports.iter().copied().filter(|port| *port > 0).take(5) {
            let address = endpoint(
                &format!(
                    "http://{}:{port}/onvif/device_service",
                    if host.contains(':') {
                        format!("[{host}]")
                    } else {
                        host.into()
                    }
                ),
                host,
            )?;
            let text = match soap
                .call(
                    &address,
                    DEVICE,
                    "GetCapabilities",
                    "<p:Category>All</p:Category>",
                )
                .await
            {
                Ok(text) => text,
                Err(error) => {
                    if matches!(error, PtzError::Authentication) {
                        failure = error;
                    }
                    continue;
                }
            };
            let Some((media, ptz)) = parse_endpoints(&text, host)? else {
                return Ok(PtzDiscovery {
                    port,
                    session: None,
                });
            };
            let text = soap.call(&media, MEDIA, "GetProfiles", "").await?;
            let mut profiles = Vec::new();
            for raw in parse_profiles(&text)? {
                let text = soap
                    .call(
                        &ptz,
                        PTZ,
                        "GetConfigurationOptions",
                        &format!(
                            "<p:ConfigurationToken>{}</p:ConfigurationToken>",
                            crate::xml(&raw.configuration)
                        ),
                    )
                    .await?;
                let options = match parse_options(&text) {
                    Ok(options) => options,
                    Err(PtzError::Unsupported) => continue,
                    Err(error) => return Err(error),
                };
                if options.pan_tilt.is_some() || options.zoom.is_some() {
                    profiles.push(Profile {
                        id: uuid::Uuid::new_v4().to_string(),
                        raw,
                        options,
                    });
                }
            }
            return Ok(PtzDiscovery {
                port,
                session: Some(Self {
                    port,
                    id: uuid::Uuid::new_v4().to_string(),
                    soap,
                    endpoint: ptz,
                    profiles,
                }),
            });
        }
        Err(failure)
    }
    pub fn capabilities(&self) -> PtzCapabilities {
        PtzCapabilities {
            onvif_port: Some(self.port),
            session_id: self.id.clone(),
            profiles: self
                .profiles
                .iter()
                .map(|profile| PtzProfile {
                    id: profile.id.clone(),
                    name: profile.raw.name.clone(),
                    pan_tilt: profile.options.pan_tilt.is_some(),
                    zoom: profile.options.zoom.is_some(),
                })
                .collect(),
        }
    }
    fn profile(&self, id: &str) -> Result<&Profile, PtzError> {
        self.profiles
            .iter()
            .find(|profile| profile.id == id)
            .ok_or(PtzError::Unsupported)
    }
    pub async fn nudge(&self, id: &str, direction: PtzDirection) -> Result<(), PtzError> {
        let profile = self.profile(id)?;
        let body = move_body(&profile.raw.token, &profile.options, direction)?;
        let moved = self
            .soap
            .call(&self.endpoint, PTZ, "ContinuousMove", &body)
            .await;
        if moved.is_ok() {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        // Also attempt Stop after a failed/ambiguous move response.
        let stopped = self.stop(id).await;
        moved?;
        stopped
    }
    pub async fn stop(&self, id: &str) -> Result<(), PtzError> {
        let profile = self.profile(id)?;
        let body = format!(
            "<p:ProfileToken>{}</p:ProfileToken><p:PanTilt>{}</p:PanTilt><p:Zoom>{}</p:Zoom>",
            crate::xml(&profile.raw.token),
            profile.options.pan_tilt.is_some(),
            profile.options.zoom.is_some()
        );
        self.soap.call(&self.endpoint, PTZ, "Stop", &body).await?;
        Ok(())
    }
}
