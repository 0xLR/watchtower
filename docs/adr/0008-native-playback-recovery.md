# ADR 0008: Recover stalled native playback without a page refresh

Accepted 2026-12-30.

The user reports grid pictures freezing after roughly ten seconds and resuming
after Ctrl+R. Code inspection found three concrete gaps: native peers omitted
the standard WebRTC interceptor registry; the shared RTSP reader exited on an
upstream error without waking existing viewers; and its per-read timeout was
recreated every second by an idle select branch, preventing silence detection.
The frontend also relied on currentTime and readyState, which can fail to detect
a frozen MediaStream picture. These findings do not establish which camera-side
event initially interrupts the user's home streams.

Register the existing webrtc-rs default interceptors for sender/receiver timing
reports and packet-loss handling, matching the upstream Retina proxy example.
Keep one shared reader alive while it has subscribers. After an RTSP error,
closure, or eight seconds without video, reopen after a one-second delay. Keep
the video deadline outside select so health ticks cannot reset it. Opening a
session retains a twelve-second timeout. Cancellation and last-viewer cleanup
still stop the reader. Reopened sessions identify a new generation; each peer
waits for its next keyframe and resets its input timestamp delta.

The frontend watchdog prefers delivered-frame counts (total minus dropped),
with currentTime only as a fallback for browsers without quality counters.
After playback begins it keeps checking even if readyState falls. Twelve seconds
without picture progress enters the existing transport/retry path, retaining its
bounded fifteen-second retry delay. Pausing and disposal cancel the watchdog.

No new dependencies, transcoding, camera configuration changes, or diagnostics
containing source addresses or credentials are introduced.

Recovery checks that rediscover the same saved address now remain silent. Remove
the dedicated same-address event and its frontend listener. Actual address changes
still commit through the existing sink and emit `camera:address-changed`; stream
failures continue to appear in the affected tile. Routine network checks should
not produce a global transient warning about credentials.

Upstream references checked against the pinned crate source and current docs:

- [Retina WebRTC proxy](https://github.com/scottlamb/retina/blob/main/examples/webrtc-proxy/src/main.rs)
  explicitly builds and registers default interceptors for each peer.
- [webrtc-rs 0.14 interceptor registry](https://github.com/webrtc-rs/webrtc/blob/v0.14.0/webrtc/src/api/interceptor_registry/mod.rs)
  configures NACK, RTCP reports, and transport feedback.
- [Video playback quality](https://developer.mozilla.org/en-US/docs/Web/API/HTMLVideoElement/getVideoPlaybackQuality)
  exposes total/dropped frame counters independently of the media clock.
