import { useCallback, useEffect, useRef, useState } from 'react';
import type { PtzCapabilities } from '../../../../../packages/ipc-types/PtzCapabilities';
import type { PtzDirection } from '../../../../../packages/ipc-types/PtzDirection';
import { getPtzCapabilities, movePtz, stopPtz, releasePtz, message } from '../../lib/client';
import { listen } from '@tauri-apps/api/event';
import { Button } from '../../design/primitives';

export function PtzPanel({ id, paused }: { id: string; paused: boolean }) {
  const [capabilities, setCapabilities] = useState<PtzCapabilities>();
  const [profileId, setProfileId] = useState('');
  const [busy, setBusy] = useState(false);
  const [checking, setChecking] = useState(true);
  const [error, setError] = useState('');
  const current = useRef<PtzCapabilities | undefined>(undefined);
  const mounted = useRef(true);
  const selected = useRef(''); selected.current = profileId;
  const movement = useRef(false);
  const operation = useRef(0);
  const profile = capabilities?.profiles.find(profile => profile.id === profileId);
  useEffect(() => {
    mounted.current = true;
    const stop = () => {
      const cap = current.current;
      if (movement.current && cap && selected.current) void stopPtz(id, cap.session_id, selected.current).catch(() => {});
    };
    window.addEventListener('blur', stop);
    const hidden = () => { if (document.hidden) stop(); };
    document.addEventListener('visibilitychange', hidden);
    return () => {
      mounted.current = false; operation.current++;
      window.removeEventListener('blur', stop); document.removeEventListener('visibilitychange', hidden);
      const cap = current.current; current.current = undefined;
      if (cap?.session_id) void releasePtz(id, cap.session_id).catch(() => {});
    };
  }, [id]);
  useEffect(() => {
    if (paused && movement.current && current.current && selected.current) void stopPtz(id, current.current.session_id, selected.current).catch(() => {});
  }, [id, paused]);
  const check = useCallback(async () => {
    const request = ++operation.current;
    setChecking(true); setError(''); setCapabilities(undefined); setProfileId('');
    const previous = current.current; current.current = undefined;
    if (previous?.session_id) await releasePtz(id, previous.session_id).catch(() => {});
    try {
      const result = await getPtzCapabilities(id);
      if (!mounted.current || request !== operation.current) { if (result.session_id) void releasePtz(id, result.session_id).catch(() => {}); return; }
      current.current = result; setCapabilities(result);
      setProfileId(result.profiles.length === 1 ? result.profiles[0].id : '');
    } catch (error) { if (mounted.current && request === operation.current) setError(message(error)); }
    finally { if (mounted.current && request === operation.current) setChecking(false); }
  }, [id]);
  useEffect(() => {
    // Defer one turn so StrictMode's initial cleanup cancels the first check.
    const timer = setTimeout(() => void check(), 0);
    let disposed = false; let unlisten: (() => void) | undefined;
    void listen<string>('camera:onvif-settings-changed', event => { if (event.payload === id) void check(); }).then(cleanup => { if (disposed) cleanup(); else unlisten = cleanup; });
    return () => { clearTimeout(timer); disposed = true; unlisten?.(); };
  }, [check, id]);
  const move = async (direction: PtzDirection) => {
    if (!capabilities || !profile || busy || paused) return;
    setBusy(true); setError(''); movement.current = true;
    try { await movePtz(id, capabilities.session_id, profile.id, direction); }
    catch (error) { if (mounted.current) setError(message(error)); }
    finally { movement.current = false; if (mounted.current) setBusy(false); }
  };
  const stop = async () => {
    if (!capabilities || !profile) return;
    setError('');
    try { await stopPtz(id, capabilities.session_id, profile.id); }
    catch (error) { if (mounted.current) setError(message(error)); }
  };
  const directions: [PtzDirection, string, string][] = [
    ['up_left', '↖', 'Pan left and tilt up'], ['up', '↑', 'Tilt up'], ['up_right', '↗', 'Pan right and tilt up'],
    ['left', '←', 'Pan left'], ['right', '→', 'Pan right'],
    ['down_left', '↙', 'Pan left and tilt down'], ['down', '↓', 'Tilt down'], ['down_right', '↘', 'Pan right and tilt down'],
  ];
  return <section className="ptz-panel" aria-label="PTZ controls">
    <div><p className="eyebrow">CAMERA / PTZ</p><p className="field-help">ONVIF settings are in Cameras → Edit. Tap a direction for a short nudge; each move stops automatically.</p></div>
    {checking && <p className="field-help" role="status">Checking PTZ availability…</p>}
    {error && <p className="error-line" role="alert">{error}</p>}
    {capabilities?.profiles.length === 0 && <p className="supporting" role="status">No compatible ONVIF PTZ controls were advertised. Video playback is unaffected.</p>}
    {capabilities && capabilities.profiles.length > 1 && <label className="field"><span>PTZ profile</span><select aria-label="PTZ profile" value={profileId} disabled={busy} onChange={event => setProfileId(event.target.value)}><option value="">Choose the camera profile to control</option>{capabilities.profiles.map(profile => <option key={profile.id} value={profile.id}>{profile.name}</option>)}</select></label>}
    <div className="ptz-controls">
      <div className="ptz-pad">{directions.slice(0, 4).map(([direction, symbol, label]) => <Button key={direction} aria-label={label} disabled={busy || paused || checking || !profile?.pan_tilt} onClick={() => void move(direction)}>{symbol}</Button>)}<Button aria-label="Stop camera movement" disabled={checking || !profile} onClick={() => void stop()}>Stop</Button>{directions.slice(4).map(([direction, symbol, label]) => <Button key={direction} aria-label={label} disabled={busy || paused || checking || !profile?.pan_tilt} onClick={() => void move(direction)}>{symbol}</Button>)}</div>
      <div className="actions"><Button aria-label="Zoom in" disabled={busy || paused || checking || !profile?.zoom} onClick={() => void move('zoom_in')}>Zoom +</Button><Button aria-label="Zoom out" disabled={busy || paused || checking || !profile?.zoom} onClick={() => void move('zoom_out')}>Zoom −</Button></div>
    </div>
    {paused && <p className="field-help">Camera controls pause while the view is hidden.</p>}
  </section>;
}
