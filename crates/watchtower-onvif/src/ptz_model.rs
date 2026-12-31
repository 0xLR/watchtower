use crate::{ptz::PtzError, xml};
use roxmltree::{Document, Node};
use watchtower_core::PtzDirection;
pub(crate) const PAN_SPACE: &str =
    "http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace";
pub(crate) const ZOOM_SPACE: &str =
    "http://www.onvif.org/ver10/tptz/ZoomSpaces/VelocityGenericSpace";
pub(crate) struct RawProfile {
    pub token: String,
    pub configuration: String,
    pub name: String,
}
#[derive(Clone, Copy)]
pub(crate) struct Range {
    min: f32,
    max: f32,
}
pub(crate) struct Options {
    pub pan_tilt: Option<(Range, Range)>,
    pub zoom: Option<Range>,
    pub timeout: f64,
}

pub(crate) fn document<'a>(text: &'a str, response: &str) -> Result<Document<'a>, PtzError> {
    if text.len() > 65536 {
        return Err(PtzError::Response);
    }
    let doc = Document::parse(text).map_err(|_| PtzError::Response)?;
    if doc.descendants().any(|node| {
        node.has_tag_name("Fault") || node.is_element() && node.tag_name().name() == "Fault"
    }) || !doc
        .descendants()
        .any(|node| node.is_element() && node.tag_name().name() == response)
    {
        return Err(PtzError::Response);
    }
    Ok(doc)
}
fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name().eq_ignore_ascii_case(name))
}
fn text<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<&'a str> {
    child(node, name)?
        .text()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}
pub(crate) fn endpoint(value: &str, host: &str) -> Result<reqwest::Url, PtzError> {
    let url = reqwest::Url::parse(value).map_err(|_| PtzError::Response)?;
    let address = url.host_str().and_then(|value| {
        value
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .ok()
    });
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || address.is_none()
        || address != host.trim_matches(['[', ']']).parse().ok()
        || url.port_or_known_default() == Some(0)
    {
        return Err(PtzError::Response);
    }
    Ok(url)
}
pub(crate) fn parse_endpoints(
    text: &str,
    host: &str,
) -> Result<Option<(reqwest::Url, reqwest::Url)>, PtzError> {
    let doc = document(text, "GetCapabilitiesResponse")?;
    let capabilities = doc
        .descendants()
        .find(|node| node.is_element() && node.tag_name().name() == "Capabilities")
        .ok_or(PtzError::Response)?;
    let Some(ptz) = child(capabilities, "PTZ") else {
        return Ok(None);
    };
    let Some(media) = child(capabilities, "Media") else {
        return Ok(None);
    };
    Ok(Some((
        endpoint(self::text(media, "XAddr").ok_or(PtzError::Response)?, host)?,
        endpoint(self::text(ptz, "XAddr").ok_or(PtzError::Response)?, host)?,
    )))
}
pub(crate) fn parse_profiles(value: &str) -> Result<Vec<RawProfile>, PtzError> {
    let doc = document(value, "GetProfilesResponse")?;
    let mut profiles = Vec::<RawProfile>::new();
    for node in doc
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "Profiles")
        .take(32)
    {
        let Some(configuration) = child(node, "PTZConfiguration")
            .and_then(|node| node.attribute("token"))
            .filter(|value| !value.is_empty() && value.len() <= 256)
        else {
            continue;
        };
        let Some(token) = node
            .attribute("token")
            .filter(|value| !value.is_empty() && value.len() <= 256)
        else {
            continue;
        };
        if profiles
            .iter()
            .any(|profile| profile.configuration == configuration)
        {
            continue;
        }
        let name = text(node, "Name")
            .filter(|value| !value.contains("://") && !value.chars().any(char::is_control))
            .map(|value| value.chars().take(80).collect())
            .unwrap_or_else(|| format!("PTZ profile {}", profiles.len() + 1));
        profiles.push(RawProfile {
            token: token.into(),
            configuration: configuration.into(),
            name,
        });
    }
    Ok(profiles)
}
pub(crate) fn duration(value: &str) -> Option<f64> {
    let value = value.strip_prefix('P')?;
    let (days, time) = if let Some((date, time)) = value.split_once('T') {
        (date, time)
    } else {
        (value, "")
    };
    let mut total = if days.is_empty() {
        0.
    } else {
        days.strip_suffix('D')?.parse::<u32>().ok()? as f64 * 86400.
    };
    let mut number = String::new();
    let mut order = 0;
    let mut units = !days.is_empty();
    for character in time.chars() {
        if character.is_ascii_digit() || character == '.' {
            number.push(character);
            continue;
        }
        let (next, multiplier) = match character {
            'H' => (1, 3600.),
            'M' => (2, 60.),
            'S' => (3, 1.),
            _ => return None,
        };
        if next <= order || number.is_empty() || next < 3 && number.contains('.') {
            return None;
        }
        let value = number.parse::<f64>().ok()?;
        if !value.is_finite() || value < 0. {
            return None;
        }
        total += value * multiplier;
        number.clear();
        order = next;
        units = true;
    }
    (units && number.is_empty() && total.is_finite()).then_some(total)
}
fn range(node: Node<'_, '_>, name: &str) -> Option<Range> {
    let node = child(node, name)?;
    let min = text(node, "Min")?.parse::<f32>().ok()?;
    let max = text(node, "Max")?.parse::<f32>().ok()?;
    (min.is_finite() && max.is_finite() && min < 0. && max > 0.).then_some(Range {
        min: min.max(-1.),
        max: max.min(1.),
    })
}
pub(crate) fn parse_options(value: &str) -> Result<Options, PtzError> {
    let doc = document(value, "GetConfigurationOptionsResponse")?;
    let node = doc
        .descendants()
        .find(|node| node.is_element() && node.tag_name().name() == "PTZConfigurationOptions")
        .ok_or(PtzError::Response)?;
    let timeout = child(node, "PTZTimeout").ok_or(PtzError::Unsupported)?;
    let min = duration(text(timeout, "Min").ok_or(PtzError::Unsupported)?)
        .ok_or(PtzError::Unsupported)?;
    let max = duration(text(timeout, "Max").ok_or(PtzError::Unsupported)?)
        .ok_or(PtzError::Unsupported)?;
    if min > 1. || max < min || max <= 0. {
        return Err(PtzError::Unsupported);
    }
    let timeout = 0.75f64.max(min).min(max).min(1.);
    let space = |name, uri| {
        node.descendants().find(|node| {
            node.is_element()
                && node.tag_name().name() == name
                && text(*node, "URI").or_else(|| text(*node, "SpaceURI")) == Some(uri)
        })
    };
    let pan_tilt = space("ContinuousPanTiltVelocitySpace", PAN_SPACE)
        .and_then(|node| Some((range(node, "XRange")?, range(node, "YRange")?)));
    let zoom =
        space("ContinuousZoomVelocitySpace", ZOOM_SPACE).and_then(|node| range(node, "XRange"));
    Ok(Options {
        pan_tilt,
        zoom,
        timeout,
    })
}
pub(crate) fn move_body(
    token: &str,
    options: &Options,
    direction: PtzDirection,
) -> Result<String, PtzError> {
    let (x, y, z) = direction.vector();
    let velocity = |direction: f32, range: Range| {
        if direction < 0. {
            range.min * 0.35
        } else if direction > 0. {
            range.max * 0.35
        } else {
            0.
        }
    };
    let component = if z != 0. {
        let range = options.zoom.ok_or(PtzError::Unsupported)?;
        format!(
            r#"<tt:Zoom x="{}" space="{ZOOM_SPACE}"/>"#,
            velocity(z, range)
        )
    } else {
        let (pan, tilt) = options.pan_tilt.ok_or(PtzError::Unsupported)?;
        format!(
            r#"<tt:PanTilt x="{}" y="{}" space="{PAN_SPACE}"/>"#,
            velocity(x, pan),
            velocity(y, tilt)
        )
    };
    Ok(format!("<p:ProfileToken>{}</p:ProfileToken><p:Velocity>{component}</p:Velocity><p:Timeout>PT{}S</p:Timeout>", xml(token), options.timeout))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    #[test]
    fn endpoints_never_send_camera_credentials_to_another_host() {
        assert!(endpoint("http://192.168.1.20:2020/ptz", "192.168.1.20").is_ok());
        for value in [
            "http://192.168.1.21/ptz",
            "http://user:pass@192.168.1.20/ptz",
            "http://192.168.1.20/ptz?secret=x",
            "file:///ptz",
            "http://192.168.1.20/ptz#x",
        ] {
            assert!(endpoint(value, "192.168.1.20").is_err());
        }
    }
    #[test]
    fn profiles_require_ptz_configuration_and_deduplicate_encoding_profiles() {
        let profiles = parse_profiles(r#"<GetProfilesResponse><Profiles token="main"><Name>Main</Name><PTZConfiguration token="ptz"/></Profiles><Profiles token="sub"><PTZConfiguration token="ptz"/></Profiles><Profiles token="fixed"/></GetProfilesResponse>"#).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].token, "main");
        assert_eq!(profiles[0].configuration, "ptz");
        assert!(parse_profiles("<Fault>denied</Fault>").is_err());
    }
    #[test]
    fn duration_ranges_are_bounded_and_malformed_values_are_rejected() {
        assert_eq!(duration("PT0.5S"), Some(0.5));
        assert_eq!(duration("PT0H1M2S"), Some(62.));
        for value in ["PTNaNS", "-PT1S", "PT", "P1Y", "PT1Sgarbage"] {
            assert!(duration(value).is_none());
        }
    }
    #[test]
    fn generic_spaces_and_timeouts_control_supported_actions() {
        let xml = options_xml("PT0S", "PT30S");
        let options = parse_options(&xml).unwrap();
        assert!(options.pan_tilt.is_some());
        assert!(options.zoom.is_some());
        assert!(options.timeout > 0. && options.timeout <= 1.);
        let body = move_body("profile<&", &options, watchtower_core::PtzDirection::Left).unwrap();
        assert!(body.contains("profile&lt;&amp;"));
        assert!(body.contains("x=\"-0.35\""));
        assert!(body.contains("<p:Timeout>PT"));
        assert!(parse_options(&options_xml("PT2S", "PT30S")).is_err());
        assert!(
            parse_options(&xml.replace("<Min>-1</Min>", "<Min>NaN</Min>"))
                .unwrap()
                .pan_tilt
                .is_none()
        );
        let zoom_only =
            parse_options(&xml.replace("ContinuousPanTiltVelocitySpace", "NotSupported")).unwrap();
        assert!(move_body("p", &zoom_only, watchtower_core::PtzDirection::Up).is_err());
        assert!(move_body("p", &zoom_only, watchtower_core::PtzDirection::ZoomIn).is_ok());
    }
    pub(crate) fn options_xml(min: &str, max: &str) -> String {
        format!(
            r#"<GetConfigurationOptionsResponse><PTZConfigurationOptions><Spaces><ContinuousPanTiltVelocitySpace><URI>{PAN_SPACE}</URI><XRange><Min>-1</Min><Max>1</Max></XRange><YRange><Min>-1</Min><Max>1</Max></YRange></ContinuousPanTiltVelocitySpace><ContinuousZoomVelocitySpace><URI>{ZOOM_SPACE}</URI><XRange><Min>-1</Min><Max>1</Max></XRange></ContinuousZoomVelocitySpace></Spaces><PTZTimeout><Min>{min}</Min><Max>{max}</Max></PTZTimeout></PTZConfigurationOptions></GetConfigurationOptionsResponse>"#
        )
    }
}
