# ADR 0013: Native PCMA camera listening

Accepted 2026-12-31 after the user identified their camera's RTSP audio as G.711
A-law/PCMA, 8 kHz, 8-bit samples. Decoded PCM S16 LE in VLC describes decoder output,
not the transmitted codec. M8/M13 remain queued; this audio follow-up is explicitly
authorized. No new dependency, helper executable or schema migration is needed.

Retina 0.4.20 already depacketizes PCMA. Select a mono/8 kHz PCMA audio track alongside
H.264 in the same RTSP session. Other audio codecs are not SETUP. An optional audio
SETUP failure reports unavailable audio and attempts video playback. The shared
reader publishes encoded audio and video through the same bounded broadcast;
video alone resets its silence deadline and satisfies fresh-video checks. Audio
metadata is fixed enums, never raw SDP or camera-supplied diagnostic text.

The native WHEP answer reports audio availability via the CORS-exposed
X-Watchtower-Audio header: pcma, none, unsupported or unavailable. Wait for shared
reader metadata before negotiating, without opening another RTSP connection per
viewer. Preserve receive-only video clients: only attach PCMA when offered. Each
viewer has an independent PCMA RTP track with 8 kHz clock and its own RTCP reader.
Constrain audio codec negotiation to PCMA. Start audio at the first decodable
video keyframe. Repacketize existing encoded bytes into <=20 ms samples, preserving
bounded source timestamp gaps without decoding/re-encoding. Restart negotiation
if the source's audio capability changes after an RTSP reconnect. Keep existing
interceptors, video keyframe gating and reconnect protections.

The WHEP client requests receive-only audio plus video and merges both into one
MediaStream, including streamless track events. Replacing srcObject per track
would lose a track. It never requests a microphone. PCMA is decoded by the webview.
Grid streams start muted. Choosing Listen or opening a camera's full view enables
supported audio; both actions call play during the user gesture. Changing
volume/mute does not recreate the peer or RTSP session.
CameraGrid holds one listening ID in memory; another Listen selection mutes the
previous camera. Opening full view selects that camera; collapsing, changing
visibility or switching workspace clears it. Mute remains
available for an already selected camera during a transient stream failure.

Controls show missing/unsupported audio separately from video state. A video-only
substream suggests expanding to check main-stream audio. Audio volume and listening
selection are session-only. Legacy websocket/MSE/HLS controls remain unavailable;
other WHEP engines can use their negotiated audio track, but native PCMA is the
verified target of this change. AAC conversion, other codecs, talkback, microphone
permissions, recording and multi-camera audio mixing remain outside this scope.

Pinned source APIs were checked locally (Retina AudioFrame::data/frame_length,
Stream::encoding_name/clock_rate_hz/channels; webrtc 0.14 PCMA codec registration,
G.711 packetizer and TrackLocalStaticSample duration/empty-sample clock advance).
Current upstream references checked:
- https://docs.rs/retina/latest/retina/codec/struct.AudioFrame.html
- https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/WebRTC_codecs
- https://developer.mozilla.org/en-US/docs/Web/API/RTCPeerConnection/track_event
- https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Autoplay

Tests use local diagnostic white noise encoded as PCMA (never musical material or
home-camera recordings), plus video-only and AAC fixtures. FFmpeg/MediaMTX are
existing development fixtures only, not runtime dependencies or release bundles.


The audio toolbar can push grid rows outside the viewport. Chromium may suppress
presenting muted off-screen video frames; a fixed presented-frame watchdog then
incorrectly reconnects a live stream. Use playback-clock progress for off-screen
video and frame progress for visible video. Reset the comparison naturally on
visibility transitions. A tests-first pure regression and off-screen browser test
cover this while retaining the visible frozen-picture recovery test. The sustained
decoding test uses a viewport large enough to keep all nine video tiles visible.

Fresh-video tests reuse any already subscribed RTSP reader, including startup
where audio has arrived but the first video frame has not. Audio-first startup
must not cause a second connection to a camera with a one-session limit.
