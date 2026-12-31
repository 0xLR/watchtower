use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use watchtower_core::PtzDirection;
use watchtower_onvif::ptz::{PtzError, PtzSession};

async fn simulator(
    mode: &'static str,
) -> (u16, Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let requests = Arc::new(Mutex::new(Vec::new()));
    let observed = requests.clone();
    let task = tokio::spawn(async move {
        let mut tasks = tokio::task::JoinSet::new();
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let observed = observed.clone();
            tasks.spawn(async move {
                let mut request = Vec::new(); let mut buffer = [0u8; 4096];
                let end = loop {
                    let size = socket.read(&mut buffer).await.unwrap(); if size == 0 { return; }
                    request.extend_from_slice(&buffer[..size]);
                    if let Some(index) = request.windows(4).position(|value| value == b"\r\n\r\n") { break index + 4; }
                    assert!(request.len() < 32768);
                };
                let header = String::from_utf8_lossy(&request[..end]);
                let length = header.lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|value| value.trim().parse::<usize>().unwrap())).unwrap();
                while request.len() < end + length { let size = socket.read(&mut buffer).await.unwrap(); if size == 0 { return; } request.extend_from_slice(&buffer[..size]); }
                let request = String::from_utf8(request).unwrap();
                let operation = ["GetCapabilities", "GetProfiles", "GetConfigurationOptions", "ContinuousMove", "Stop"].into_iter().find(|operation| request.contains(&format!("<p:{operation}>"))).unwrap();
                observed.lock().unwrap().push(request.clone());
                let mut status = 200;
                let response = if mode == "auth" { status = 401; "denied".into() }
                else if operation == "GetCapabilities" {
                    if mode == "fixed" { "<GetCapabilitiesResponse><Capabilities/></GetCapabilitiesResponse>".into() }
                    else { format!("<GetCapabilitiesResponse><Capabilities><Media><XAddr>http://127.0.0.1:{port}/media</XAddr></Media><PTZ><XAddr>http://127.0.0.1:{port}/ptz</XAddr></PTZ></Capabilities></GetCapabilitiesResponse>") }
                } else if operation == "GetProfiles" { "<GetProfilesResponse><Profiles token=\"main\"><Name>Camera</Name><PTZConfiguration token=\"config\"/></Profiles></GetProfilesResponse>".into() }
                else if operation == "GetConfigurationOptions" { "<GetConfigurationOptionsResponse><PTZConfigurationOptions><Spaces><ContinuousPanTiltVelocitySpace><URI>http://www.onvif.org/ver10/tptz/PanTiltSpaces/VelocityGenericSpace</URI><XRange><Min>-1</Min><Max>1</Max></XRange><YRange><Min>-1</Min><Max>1</Max></YRange></ContinuousPanTiltVelocitySpace></Spaces><PTZTimeout><Min>PT0S</Min><Max>PT30S</Max></PTZTimeout></PTZConfigurationOptions></GetConfigurationOptionsResponse>".into() }
                else if operation == "ContinuousMove" && mode == "move_fault" { status = 500; "<Fault>upstream private details must not escape</Fault>".into() }
                else { format!("<{operation}Response/>") };
                let response = format!("HTTP/1.1 {status} Test\r\nContent-Type: application/soap+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len());
                socket.write_all(response.as_bytes()).await.unwrap();
            });
        }
    });
    (port, requests, task)
}

#[tokio::test]
async fn capabilities_are_read_only_and_each_nudge_has_timeout_and_stop() {
    let (port, requests, server) = simulator("normal").await;
    let session = PtzSession::discover(
        "127.0.0.1",
        &[port],
        "viewer<&",
        Some("synthetic-ptz-password"),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(requests.lock().unwrap().len(), 3);
    let capabilities = session.capabilities();
    assert_eq!(capabilities.onvif_port, Some(port));
    let profile = &capabilities.profiles[0];
    assert!(profile.pan_tilt);
    assert!(!profile.zoom);
    assert_ne!(profile.id, "main");
    assert!(session
        .nudge("untrusted-id", PtzDirection::Left)
        .await
        .is_err());
    assert!(session
        .nudge(&profile.id, PtzDirection::ZoomIn)
        .await
        .is_err());
    assert_eq!(requests.lock().unwrap().len(), 3);
    session
        .nudge(&profile.id, PtzDirection::Left)
        .await
        .unwrap();
    let requests = requests.lock().unwrap();
    assert!(requests[3].contains("<p:Timeout>PT0.75S</p:Timeout>"));
    assert!(requests[4].contains("<p:Stop>"));
    assert!(requests[4].contains("<p:Zoom>false</p:Zoom>"));
    assert!(requests
        .iter()
        .all(|request| !request.contains("synthetic-ptz-password")));
    assert!(requests[0].contains("viewer&lt;&amp;"));
    server.abort();
}

#[tokio::test]
async fn failed_move_still_attempts_stop_and_does_not_expose_upstream_text() {
    let (port, requests, server) = simulator("move_fault").await;
    let session = PtzSession::discover("127.0.0.1", &[port], "", None)
        .await
        .unwrap()
        .unwrap();
    let id = session.capabilities().profiles[0].id.clone();
    let error = session.nudge(&id, PtzDirection::Up).await.unwrap_err();
    assert!(!error.to_string().contains("private details"));
    assert!(requests
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .contains("<p:Stop>"));
    server.abort();
}

#[tokio::test]
async fn unsupported_and_authentication_failures_never_send_motion() {
    for mode in ["fixed", "auth"] {
        let (port, requests, server) = simulator(mode).await;
        let result = PtzSession::discover_with_port("127.0.0.1", &[port], "", None).await;
        if mode == "fixed" {
            let discovered = result.unwrap();
            assert_eq!(discovered.port, port);
            assert!(discovered.session.is_none());
        } else {
            assert!(matches!(result, Err(PtzError::Authentication)));
        }
        assert_eq!(requests.lock().unwrap().len(), 1);
        server.abort();
    }
}
