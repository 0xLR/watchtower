//! Native RTSP/H.264 + optional PCMA to WebRTC. No transcoding, helper executable or source files.
use crate::native_audio::{pcma_duration, supports_pcma, AudioAvailability};
use crate::{Backend, MediaError};
#[path = "native_peer.rs"]
mod peer;
use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, post},
    Router,
};
use bytes::Bytes;
use futures_util::StreamExt;
use peer::create_peer;
use retina::{
    client::{Credentials, Demuxed, Session, SessionOptions, SetupOptions},
    codec::{CodecItem, FrameFormat},
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    sync::{broadcast, watch, Mutex, RwLock},
    task::JoinHandle,
    time::timeout,
};
use watchtower_core::{MediaEngine, Playback, StreamBackend, StreamStatus};
use webrtc::peer_connection::RTCPeerConnection;

#[derive(Clone)]
struct Frame {
    data: Bytes,
    ticks: i64,
    key: bool,
    generation: u64,
    audio: bool,
}
struct Source {
    url: String,
    audio: watch::Sender<Option<AudioAvailability>>,
    frames: broadcast::Sender<Frame>,
    reader: Mutex<Option<JoinHandle<()>>>,
    bytes: AtomicU64,
    cancelled: watch::Sender<bool>,
}
impl Source {
    fn new(url: &str) -> Self {
        let (frames, _) = broadcast::channel(256);
        let (audio, _) = watch::channel(None);
        let (cancelled, _) = watch::channel(false);
        Self {
            url: url.into(),
            audio,
            frames,
            reader: Mutex::new(None),
            bytes: AtomicU64::new(0),
            cancelled,
        }
    }
    async fn subscribe(self: &Arc<Self>) -> broadcast::Receiver<Frame> {
        let receiver = self.frames.subscribe();
        let mut reader = self.reader.lock().await;
        if reader.as_ref().is_none_or(JoinHandle::is_finished) {
            let source = self.clone();
            *reader = Some(tokio::spawn(async move {
                let mut cancel = source.cancelled.subscribe();
                let mut idle = tokio::time::interval(Duration::from_secs(1));
                let mut generation = 0u64;
                'reader: loop {
                    if *cancel.borrow() || source.frames.receiver_count() == 0 {
                        break;
                    }
                    let opened = tokio::select! {
                        _ = cancel.changed() => break,
                        opened = timeout(Duration::from_secs(12), open(&source.url)) => opened,
                    };
                    if let Ok(Ok(opened)) = opened {
                        source.audio.send_replace(Some(opened.audio));
                        let mut session = opened.session;
                        generation = generation.wrapping_add(1);
                        // Keep this deadline outside select: the idle tick must not
                        // reset it when the camera stops supplying video.
                        let deadline = tokio::time::sleep(Duration::from_secs(8));
                        tokio::pin!(deadline);
                        loop {
                            tokio::select! {
                                _ = cancel.changed() => break 'reader,
                                _ = idle.tick() => if source.frames.receiver_count() == 0 { break 'reader; },
                                _ = &mut deadline => break,
                                item = session.next() => match item {
                                    Some(Ok(CodecItem::VideoFrame(frame))) => {
                                        deadline.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(8));
                                        let ticks = frame.timestamp().elapsed();
                                        let key = frame.is_random_access_point();
                                        let data = Bytes::from(frame.into_data());
                                        source.bytes.fetch_add(data.len() as u64, Ordering::Relaxed);
                                        let _ = source.frames.send(Frame { data, ticks, key, generation, audio: false });
                                    },
                                    Some(Ok(CodecItem::AudioFrame(frame))) => {
                                        if pcma_duration(frame.data().len()).is_some() {
                                            let _ = source.frames.send(Frame { data: Bytes::copy_from_slice(frame.data()), ticks: frame.timestamp().elapsed(), key: false, generation, audio: true });
                                        }
                                    },
                                    Some(Ok(_)) => {},
                                    _ => break,
                                }
                            }
                        }
                    }
                    // Retry in the same shared reader so existing viewers resume.
                    // Errors and source URLs never leave this task.
                    tokio::select! {
                        _ = cancel.changed() => break,
                        _ = tokio::time::sleep(Duration::from_secs(1)) => {},
                    }
                }
            }));
        }
        receiver
    }
    async fn stop(&self) {
        let _ = self.cancelled.send(true);
        if let Some(reader) = self.reader.lock().await.take() {
            reader.abort();
        }
    }
}
struct Opened {
    session: Demuxed,
    audio: AudioAvailability,
}
async fn open(source: &str) -> Result<Opened, MediaError> {
    let mut url = url::Url::parse(source).map_err(|_| MediaError::Connection)?;
    let decode = |value: &str| {
        percent_encoding::percent_decode_str(value)
            .decode_utf8()
            .map(|v| v.into_owned())
            .map_err(|_| MediaError::Connection)
    };
    let creds = if url.username().is_empty() {
        None
    } else {
        Some(Credentials {
            username: decode(url.username())?,
            password: decode(url.password().unwrap_or(""))?,
        })
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    let mut session = Session::describe(
        url,
        SessionOptions::default()
            .creds(creds)
            .user_agent("Watchtower Retina".into()),
    )
    .await
    .map_err(|e| crate::probe_error::classify(&e.to_string()))?;
    let video = session
        .streams()
        .iter()
        .position(|s| s.media() == "video" && s.encoding_name() == "h264")
        .ok_or(MediaError::Unsupported)?;
    let audio = session.streams().iter().position(|stream| {
        stream.media() == "audio"
            && supports_pcma(
                stream.encoding_name(),
                stream.clock_rate_hz(),
                stream.channels().map(|value| value.get()),
            )
    });
    let mut availability = if audio.is_some() {
        AudioAvailability::Pcma
    } else if session
        .streams()
        .iter()
        .any(|stream| stream.media() == "audio")
    {
        AudioAvailability::Unsupported
    } else {
        AudioAvailability::None
    };
    session
        .setup(
            video,
            SetupOptions::default().frame_format(FrameFormat::SIMPLE),
        )
        .await
        .map_err(|_| MediaError::SetupRejected)?;
    if let Some(audio) = audio {
        if session
            .setup(
                audio,
                SetupOptions::default().frame_format(FrameFormat::SIMPLE),
            )
            .await
            .is_err()
        {
            availability = AudioAvailability::Unavailable;
        }
    }
    let session = session
        .play(Default::default())
        .await
        .map_err(|_| MediaError::Connection)?
        .demuxed()
        .map_err(|_| MediaError::Connection)?;
    Ok(Opened {
        session,
        audio: availability,
    })
}
struct Peer {
    pc: Arc<RTCPeerConnection>,
    task: JoinHandle<()>,
}
struct Shared {
    sources: RwLock<HashMap<String, Arc<Source>>>,
    peers: Mutex<HashMap<String, Peer>>,
    origin: String,
    cancelled: watch::Sender<bool>,
}
pub(crate) struct Native {
    shared: Arc<Shared>,
    server: JoinHandle<()>,
}
impl Drop for Native {
    fn drop(&mut self) {
        self.server.abort();
        let _ = self.shared.cancelled.send(true);
    }
}
impl Native {
    pub async fn launch() -> Result<Self, MediaError> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| MediaError::Unavailable)?;
        let origin = format!(
            "http://127.0.0.1:{}/{}",
            listener
                .local_addr()
                .map_err(|_| MediaError::Unavailable)?
                .port(),
            uuid::Uuid::new_v4().simple()
        );
        let token = origin.rsplit('/').next().unwrap();
        let (cancelled, _) = watch::channel(false);
        let shared = Arc::new(Shared {
            sources: RwLock::new(HashMap::new()),
            peers: Mutex::new(HashMap::new()),
            origin: origin.clone(),
            cancelled,
        });
        let router = Router::new()
            .route(
                &format!("/{token}/{{id}}/whep"),
                post(offer).options(preflight),
            )
            .route(
                &format!("/{token}/sessions/{{id}}"),
                delete(close).options(preflight),
            )
            .with_state(shared.clone());
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Ok(Self { shared, server })
    }
}
fn cors(mut response: Response, headers: &HeaderMap) -> Response {
    if let Some(origin) = headers.get("origin") {
        response
            .headers_mut()
            .insert("access-control-allow-origin", origin.clone());
    }
    for (key, value) in [
        ("access-control-allow-methods", "POST, DELETE, OPTIONS"),
        ("access-control-allow-headers", "Content-Type"),
        (
            "access-control-expose-headers",
            "Location, X-Watchtower-Audio",
        ),
        ("cache-control", "no-store"),
    ] {
        response
            .headers_mut()
            .insert(key, axum::http::HeaderValue::from_static(value));
    }
    response
}
async fn preflight(headers: HeaderMap) -> Response {
    if !crate::gateway::allowed_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    cors(StatusCode::NO_CONTENT.into_response(), &headers)
}
async fn close(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if !crate::gateway::allowed_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Some(peer) = shared.peers.lock().await.remove(&id) {
        let _ = peer.pc.close().await;
        peer.task.abort();
    }
    cors(StatusCode::NO_CONTENT.into_response(), &headers)
}
async fn offer(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    sdp: String,
) -> Response {
    if !crate::gateway::allowed_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if sdp.len() > 131_072 {
        return cors(StatusCode::PAYLOAD_TOO_LARGE.into_response(), &headers);
    }
    let source = shared.sources.read().await.get(&id).cloned();
    let Some(source) = source else {
        return cors(StatusCode::NOT_FOUND.into_response(), &headers);
    };
    let result = create_peer(shared.clone(), source, sdp).await;
    match result {
        Ok((answer, id, audio)) => {
            let mut response = (
                StatusCode::CREATED,
                [("content-type", "application/sdp")],
                answer,
            )
                .into_response();
            response.headers_mut().insert(
                "location",
                format!("{}/sessions/{id}", shared.origin).parse().unwrap(),
            );
            response
                .headers_mut()
                .insert("x-watchtower-audio", audio.header().parse().unwrap());
            cors(response, &headers)
        }
        Err(_) => cors(
            (StatusCode::BAD_GATEWAY, "WebRTC connection failed").into_response(),
            &headers,
        ),
    }
}
fn sample_duration(previous: Option<i64>, current: i64) -> Duration {
    let ticks = previous
        .map(|p| current.saturating_sub(p))
        .filter(|d| *d > 0 && *d < 90000)
        .unwrap_or(3000);
    Duration::from_nanos(ticks as u64 * 1_000_000_000 / 90000)
}
#[async_trait::async_trait]
impl StreamBackend for Native {
    async fn add_stream(&self, id: &str, source: &str) -> Result<(), String> {
        if let Some(old) = self
            .shared
            .sources
            .write()
            .await
            .insert(id.into(), Arc::new(Source::new(source)))
        {
            old.stop().await;
        }
        Ok(())
    }
    async fn update_stream(&self, id: &str, source: &str) -> Result<(), String> {
        self.add_stream(id, source).await
    }
    async fn remove_stream(&self, id: &str) -> Result<(), String> {
        if let Some(source) = self.shared.sources.write().await.remove(id) {
            source.stop().await;
        }
        Ok(())
    }
    async fn stream_status(&self, id: &str) -> Result<StreamStatus, String> {
        let source = self.shared.sources.read().await.get(id).cloned();
        let Some(source) = source else {
            return Ok(StreamStatus::Idle);
        };
        let active = source
            .reader
            .lock()
            .await
            .as_ref()
            .is_some_and(|r| !r.is_finished());
        Ok(if active && source.bytes.load(Ordering::Relaxed) > 0 {
            StreamStatus::Live
        } else {
            StreamStatus::Idle
        })
    }
}
#[async_trait::async_trait]
impl Backend for Native {
    fn playback(&self, id: &str) -> Playback {
        Playback {
            engine: MediaEngine::Retina,
            transports: vec!["webrtc".into()],
            whep_url: Some(format!("{}/{id}/whep", self.shared.origin)),
            websocket_url: String::new(),
            hls_url: String::new(),
        }
    }
    async fn test_stream(&self, id: &str) -> Result<(), MediaError> {
        let source = self
            .shared
            .sources
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or(MediaError::Connection)?;
        // Audio may arrive before the first video frame. Reuse any subscribed
        // reader, including one still starting, rather than opening a second RTSP session.
        if source.frames.receiver_count() > 0 {
            // A camera may allow only one active RTSP session. Verify fresh
            // frames from the shared reader instead of opening another session.
            let mut frames = source.subscribe().await;
            return timeout(Duration::from_secs(12), async {
                loop {
                    match frames.recv().await {
                        Ok(frame) if !frame.audio => return Ok(()),
                        Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(_) => return Err(MediaError::Connection),
                    }
                }
            })
            .await
            .map_err(|_| MediaError::Timeout)?;
        }
        timeout(Duration::from_secs(12), async {
            let mut session = open(&source.url).await?.session;
            while let Some(item) = session.next().await {
                match item {
                    Ok(CodecItem::VideoFrame(_)) => return Ok(()),
                    Ok(_) => {}
                    Err(_) => return Err(MediaError::Connection),
                }
            }
            Err(MediaError::Connection)
        })
        .await
        .map_err(|_| MediaError::Timeout)?
    }
    async fn received_bytes(&self, id: &str) -> Result<Option<u64>, String> {
        let sources = self.shared.sources.read().await;
        Ok(sources
            .get(id)
            .map(|s| s.bytes.load(Ordering::Relaxed))
            .filter(|b| *b > 0))
    }
    async fn shutdown(&self) {
        let _ = self.shared.cancelled.send(true);
        self.server.abort();
        for source in self.shared.sources.read().await.values() {
            source.stop().await;
        }
        for (_, peer) in self.shared.peers.lock().await.drain() {
            let _ = peer.pc.close().await;
            peer.task.abort();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires synthetic PCMA RTSP fixture"]
    async fn native_pcma_shared_reader_receives_both_tracks() {
        if std::env::var("WATCHTOWER_TEST_AUDIO").as_deref() != Ok("1") {
            return;
        }
        let source = Arc::new(Source::new("rtsp://127.0.0.1:8554/watchtower-test"));
        let mut frames = source.subscribe().await;
        let result = timeout(Duration::from_secs(8), async {
            let mut audio = Vec::new();
            let mut video = 0;
            while audio.len() < 3 || video < 2 {
                let frame = frames.recv().await.unwrap();
                if frame.audio {
                    audio.push((frame.ticks, frame.data.len()));
                } else {
                    video += 1;
                }
            }
            assert!(audio.windows(2).all(|pair| pair[1].0 > pair[0].0));
            assert!(audio.iter().all(|(_, size)| pcma_duration(*size).is_some()));
            assert_eq!(*source.audio.borrow(), Some(AudioAvailability::Pcma));
            let reader = source.reader.lock().await.as_ref().unwrap().id();
            let _other_viewer = source.subscribe().await;
            assert_eq!(source.reader.lock().await.as_ref().unwrap().id(), reader);
        })
        .await;
        source.stop().await;
        assert!(
            result.is_ok(),
            "shared reader did not deliver PCMA and H.264"
        );
    }
    async fn recovers_existing_viewer(silent: bool) {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let attempts = Arc::new(AtomicU64::new(0));
        let observed = attempts.clone();
        let (interrupt, mut interrupted) = tokio::sync::oneshot::channel::<()>();
        let proxy = tokio::spawn(async move {
            let mut tasks = tokio::task::JoinSet::new();
            let (mut camera, _) = listener.accept().await.unwrap();
            observed.fetch_add(1, Ordering::SeqCst);
            let mut fixture = tokio::net::TcpStream::connect(("127.0.0.1", 8554))
                .await
                .unwrap();
            tasks.spawn(async move {
                tokio::select! {
                    _ = tokio::io::copy_bidirectional(&mut camera, &mut fixture) => {},
                    _ = &mut interrupted => {
                        if silent { std::future::pending::<()>().await; }
                    }
                }
            });
            loop {
                let (mut camera, _) = listener.accept().await.unwrap();
                observed.fetch_add(1, Ordering::SeqCst);
                tasks.spawn(async move {
                    let mut fixture = tokio::net::TcpStream::connect(("127.0.0.1", 8554))
                        .await
                        .unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut camera, &mut fixture).await;
                });
            }
        });
        let source = Arc::new(Source::new(&format!(
            "rtsp://127.0.0.1:{port}/watchtower-test"
        )));
        let mut viewer = source.subscribe().await;
        timeout(Duration::from_secs(6), viewer.recv())
            .await
            .unwrap()
            .unwrap();
        interrupt.send(()).unwrap();
        let recovered = timeout(Duration::from_secs(18), async {
            while attempts.load(Ordering::SeqCst) < 2 {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            while viewer.try_recv().is_ok() {}
            viewer.recv().await.unwrap();
        })
        .await;
        source.stop().await;
        proxy.abort();
        assert!(
            recovered.is_ok(),
            "existing viewer did not resume after RTSP interruption"
        );
    }
    #[tokio::test]
    #[ignore = "requires local synthetic RTSP fixture"]
    async fn reconnects_existing_viewer_after_rtsp_disconnect() {
        recovers_existing_viewer(false).await;
    }
    #[tokio::test]
    #[ignore = "requires local synthetic RTSP fixture"]
    async fn reconnects_existing_viewer_after_rtsp_silence() {
        recovers_existing_viewer(true).await;
    }
    #[test]
    fn timestamps_do_not_create_unbounded_or_negative_durations() {
        assert_eq!(sample_duration(Some(0), 9000), Duration::from_millis(100));
        assert_eq!(sample_duration(Some(100), 90), sample_duration(None, 0));
    }

    #[tokio::test]
    #[ignore = "requires local synthetic RTSP fixture"]
    async fn readers_are_shared_and_stop_after_the_last_viewer_leaves() {
        let source = Arc::new(Source::new("rtsp://127.0.0.1:8554/watchtower-test"));
        let mut first = source.subscribe().await;
        timeout(Duration::from_secs(6), first.recv())
            .await
            .unwrap()
            .unwrap();
        let reader_id = source.reader.lock().await.as_ref().unwrap().id();
        let mut second = source.subscribe().await;
        assert_eq!(source.reader.lock().await.as_ref().unwrap().id(), reader_id);
        drop(first);
        timeout(Duration::from_secs(2), second.recv())
            .await
            .unwrap()
            .unwrap();
        drop(second);
        tokio::time::sleep(Duration::from_millis(2200)).await;
        assert!(source.reader.lock().await.as_ref().unwrap().is_finished());
        let bytes = source.bytes.load(Ordering::Relaxed);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(source.bytes.load(Ordering::Relaxed), bytes);
    }

    #[tokio::test]
    #[ignore = "requires local synthetic RTSP fixture"]
    async fn testing_a_live_stream_does_not_open_a_second_camera_connection() {
        use std::sync::atomic::AtomicUsize;
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let attempts = Arc::new(AtomicUsize::new(0));
        let observed = attempts.clone();
        let proxy = tokio::spawn(async move {
            let mut tasks = tokio::task::JoinSet::new();
            loop {
                let (mut camera, _) = listener.accept().await.unwrap();
                let number = observed.fetch_add(1, Ordering::SeqCst);
                if number > 0 {
                    drop(camera);
                    continue;
                }
                tasks.spawn(async move {
                    let mut fixture = tokio::net::TcpStream::connect(("127.0.0.1", 8554))
                        .await
                        .unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut camera, &mut fixture).await;
                });
            }
        });
        let media = Native::launch().await.unwrap();
        media
            .add_stream("live", &format!("rtsp://127.0.0.1:{port}/watchtower-test"))
            .await
            .unwrap();
        let source = media.shared.sources.read().await["live"].clone();
        let mut viewer = source.subscribe().await;
        timeout(Duration::from_secs(6), viewer.recv())
            .await
            .unwrap()
            .unwrap();
        // Model an audio-first startup before the first video byte counter update.
        source.bytes.store(0, Ordering::Relaxed);
        let result = media.test_stream("live").await;
        media.shutdown().await;
        proxy.abort();
        assert!(result.is_ok());
        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }
}
