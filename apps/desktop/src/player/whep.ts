import type { AudioStatus } from './audio';
// WHEP keeps engine-specific signalling outside the player and UI.
export function connectWhep(video: HTMLVideoElement, url: string, failed: () => void, audio: (status: AudioStatus) => void = () => {}): () => void {
  const peer = new RTCPeerConnection({ iceServers: [], bundlePolicy: 'max-bundle' });
  const abort = new AbortController();
  let disposed = false;
  let session: string | undefined;
  const stream = new MediaStream();
  let audioStatus: AudioStatus = 'checking';
  peer.addTransceiver('video', { direction: 'recvonly' });
  peer.addTransceiver('audio', { direction: 'recvonly' });
  peer.ontrack = event => {
    if (disposed) return;
    if (!stream.getTracks().some(track => track.id === event.track.id)) stream.addTrack(event.track);
    video.srcObject = stream;
    if (event.track.kind === 'audio' && audioStatus === 'checking') audio('available');
    event.track.addEventListener('ended', () => { if (!disposed && event.track.kind === 'audio') audio('unavailable'); });
    void video.play().catch(() => {});
  };
  peer.onconnectionstatechange = () => { if (!disposed && ['failed', 'disconnected'].includes(peer.connectionState)) failed(); };
  void (async () => {
    try {
      await peer.setLocalDescription(await peer.createOffer());
      if (peer.iceGatheringState !== 'complete') {
        await new Promise<void>((resolve, reject) => {
          const timer = setTimeout(() => { cleanup(); reject(new Error('ICE gathering timed out')); }, 4000);
          const gathered = () => { if (peer.iceGatheringState === 'complete') { cleanup(); resolve(); } };
          const cancelled = () => { cleanup(); reject(new Error('Playback cancelled')); };
          const cleanup = () => { clearTimeout(timer); peer.removeEventListener('icegatheringstatechange', gathered); abort.signal.removeEventListener('abort', cancelled); };
          peer.addEventListener('icegatheringstatechange', gathered); abort.signal.addEventListener('abort', cancelled, { once: true }); gathered();
        });
      }
      if (disposed) return;
      const response = await fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/sdp' }, body: peer.localDescription?.sdp, signal: abort.signal });
      if (!response.ok) throw new Error('WebRTC negotiation failed');
      const advertised = response.headers.get('X-Watchtower-Audio');
      if (advertised && ['pcma', 'none', 'unsupported', 'unavailable'].includes(advertised)) { audioStatus = advertised as AudioStatus; if (!disposed) audio(audioStatus); }
      const location = response.headers.get('Location');
      if (location) { const endpoint = new URL(location, url); if (endpoint.origin === new URL(url).origin) session = endpoint.href; }
      const answer = await response.text();
      if (!disposed) {
        await peer.setRemoteDescription({ type: 'answer', sdp: answer });
        if (audioStatus === 'checking') audio(stream.getAudioTracks().length ? 'available' : 'none');
      }
    } catch { if (!disposed) failed(); }
  })();
  return () => {
    disposed = true; abort.abort(); peer.close(); video.pause(); video.srcObject = null;
    if (session) void fetch(session, { method: 'DELETE', keepalive: true }).catch(() => {});
    video.remove();
  };
}
