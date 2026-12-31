//! A single native receive-only viewer, with independent RTP/RTCP per track.
use super::*;
use crate::native_audio::{accepts_pcma, pcma_gap};
use webrtc::{
    api::{
        interceptor_registry::register_default_interceptors, media_engine::MediaEngine as RtcMedia,
        setting_engine::SettingEngine, APIBuilder,
    },
    ice::{mdns::MulticastDnsMode, network_type::NetworkType},
    interceptor::registry::Registry,
    media::Sample,
    peer_connection::{
        configuration::RTCConfiguration, peer_connection_state::RTCPeerConnectionState,
        sdp::session_description::RTCSessionDescription,
    },
    rtp_transceiver::rtp_codec::{RTCRtpCodecCapability, RTCRtpCodecParameters, RTPCodecType},
    track::track_local::{track_local_static_sample::TrackLocalStaticSample, TrackLocal},
};
pub(super) async fn create_peer(
    shared: Arc<Shared>,
    source: Arc<Source>,
    sdp: String,
) -> Result<(String, String, AudioAvailability), MediaError> {
    let wants_audio = accepts_pcma(&sdp);
    let offer = RTCSessionDescription::offer(sdp).map_err(|_| MediaError::Connection)?;
    let mut frames = source.subscribe().await;
    let mut audio_info = source.audio.subscribe();
    let source_audio = timeout(Duration::from_secs(14), async {
        loop {
            let value = *audio_info.borrow();
            if let Some(value) = value {
                return Ok(value);
            }
            audio_info
                .changed()
                .await
                .map_err(|_| MediaError::Connection)?;
        }
    })
    .await
    .map_err(|_| MediaError::Timeout)??;
    let delivered_audio = if source_audio == AudioAvailability::Pcma && !wants_audio {
        AudioAvailability::Unavailable
    } else {
        source_audio
    };
    let mut media = RtcMedia::default();
    media
        .register_default_codecs()
        .map_err(|_| MediaError::Connection)?;
    let mut settings = SettingEngine::default();
    settings.set_include_loopback_candidate(true);
    settings.set_ip_filter(Box::new(|ip| ip.is_loopback()));
    settings.set_network_types(vec![NetworkType::Udp4]);
    settings.set_ice_multicast_dns_mode(MulticastDnsMode::Disabled);
    settings.set_ice_timeouts(
        Some(Duration::from_secs(3)),
        Some(Duration::from_secs(5)),
        Some(Duration::from_secs(1)),
    );
    let registry = register_default_interceptors(Registry::new(), &mut media)
        .map_err(|_| MediaError::Connection)?;
    let api = APIBuilder::new()
        .with_interceptor_registry(registry)
        .with_media_engine(media)
        .with_setting_engine(settings)
        .build();
    let pc = Arc::new(
        api.new_peer_connection(RTCConfiguration::default())
            .await
            .map_err(|_| MediaError::Connection)?,
    );
    let video_track = Arc::new(TrackLocalStaticSample::new(
        RTCRtpCodecCapability {
            mime_type: "video/H264".into(),
            clock_rate: 90000,
            sdp_fmtp_line: "level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42e01f"
                .into(),
            ..Default::default()
        },
        "video".into(),
        "watchtower".into(),
    ));
    let pcma = RTCRtpCodecCapability {
        mime_type: "audio/PCMA".into(),
        clock_rate: 8000,
        channels: 1,
        ..Default::default()
    };
    let mut audio_track = (delivered_audio == AudioAvailability::Pcma).then(|| {
        Arc::new(TrackLocalStaticSample::new(
            pcma.clone(),
            "audio".into(),
            "watchtower".into(),
        ))
    });
    let result = async {
        let sender = pc.add_track(video_track.clone() as Arc<dyn TrackLocal + Send + Sync>).await.map_err(|_| MediaError::Connection)?;
        let audio_sender = if let Some(track) = &audio_track {
            let sender = pc.add_track(track.clone() as Arc<dyn TrackLocal + Send + Sync>).await.map_err(|_| MediaError::Connection)?;
            for transceiver in pc.get_transceivers().await {
                if transceiver.kind() == RTPCodecType::Audio {
                    transceiver.set_codec_preferences(vec![RTCRtpCodecParameters { capability: pcma, payload_type: 8, ..Default::default() }]).await.map_err(|_| MediaError::Connection)?;
                    break;
                }
            }
            Some(sender)
        } else { None };
        pc.set_remote_description(offer).await.map_err(|_| MediaError::Connection)?;
        let mut gathering = pc.gathering_complete_promise().await;
        let answer = pc.create_answer(None).await.map_err(|_| MediaError::Connection)?;
        pc.set_local_description(answer).await.map_err(|_| MediaError::Connection)?;
        timeout(Duration::from_secs(5), gathering.recv()).await.map_err(|_| MediaError::Timeout)?;
        let answer = pc.local_description().await.ok_or(MediaError::Connection)?.sdp;
        let peer = pc.clone(); let mut cancelled = shared.cancelled.subscribe(); let mut source_cancelled = source.cancelled.subscribe();
        let session_id = uuid::Uuid::new_v4().simple().to_string(); let finished_id = session_id.clone(); let weak = Arc::downgrade(&shared);
        let task = tokio::spawn(async move {
            let rtcp = tokio::spawn(async move { while sender.read_rtcp().await.is_ok() {} });
            let audio_rtcp = audio_sender.map(|sender| tokio::spawn(async move { while sender.read_rtcp().await.is_ok() {} }));
            let mut audio_end: Option<i64> = None;
            let mut previous = None; let mut key_required = true; let mut generation = None; let started = tokio::time::Instant::now();
            let mut health = tokio::time::interval(Duration::from_secs(1));
            loop {
                tokio::select! {
                    _ = cancelled.changed() => break,
                    _ = source_cancelled.changed() => break,
                    _ = health.tick() => {
                        if matches!(peer.connection_state(), RTCPeerConnectionState::Closed | RTCPeerConnectionState::Failed | RTCPeerConnectionState::Disconnected)
                            || started.elapsed() > Duration::from_secs(15) && peer.connection_state() != RTCPeerConnectionState::Connected { break; }
                        if source.audio.borrow().is_some_and(|audio| audio != source_audio) { break; }
                    },
                    frame = frames.recv() => match frame {
                        Ok(frame) => {
                            if peer.connection_state() != RTCPeerConnectionState::Connected { continue; }
                            if generation != Some(frame.generation) { generation = Some(frame.generation); key_required = true; previous = None; audio_end = None; }
                            if frame.audio {
                                // Begin both tracks at the first decodable video frame.
                                if !key_required {
                                    if let Some(track) = &audio_track {
                                        let mut failed = false;
                                        if audio_end.is_some_and(|end| frame.ticks < end) { continue; }
                                        if let Some(gap) = pcma_gap(audio_end, frame.ticks) {
                                            let _ = track.write_sample(&Sample { duration: gap, ..Default::default() }).await;
                                        }
                                        audio_end = Some(frame.ticks.saturating_add(frame.data.len() as i64));
                                        for chunk in frame.data.chunks(160) {
                                            if let Some(duration) = pcma_duration(chunk.len()) {
                                                if track.write_sample(&Sample { data: Bytes::copy_from_slice(chunk), duration, ..Default::default() }).await.is_err() { failed = true; break; }
                                            }
                                        }
                                        if failed { audio_track = None; }
                                    }
                                }
                                continue;
                            }
                            if key_required && !frame.key { continue; } key_required = false;
                            let duration = sample_duration(previous, frame.ticks); previous = Some(frame.ticks);
                            if video_track.write_sample(&Sample { data: frame.data, duration, ..Default::default() }).await.is_err() { break; }
                        },
                        Err(broadcast::error::RecvError::Lagged(_)) => { key_required = true; previous = None; audio_end = None; },
                        Err(_) => break,
                    }
                }
            }
            rtcp.abort(); if let Some(audio_rtcp) = audio_rtcp { audio_rtcp.abort(); }
            let _ = peer.close().await;
            if let Some(shared) = weak.upgrade() { shared.peers.lock().await.remove(&finished_id); }
        });
        shared.peers.lock().await.insert(session_id.clone(), Peer { pc: pc.clone(), task });
        Ok((answer, session_id, delivered_audio))
    }.await;
    if result.is_err() {
        let _ = pc.close().await;
    }
    result
}
