import { useEffect, useState, type FormEvent } from 'react';
import type { Camera } from '../../../../../packages/ipc-types/Camera';
import type { CameraIdentity } from '../../../../../packages/ipc-types/CameraIdentity';
import type { PtzCapabilities } from '../../../../../packages/ipc-types/PtzCapabilities';
import type { CameraInput } from '../../../../../packages/ipc-types/CameraInput';
import { testCamera, saveCamera, deleteCamera, cloneCamera, renameCamera, checkOnvif, message } from '../../lib/client';
import { Button, Field } from '../../design/primitives';
import { cameraAddress, connectionChanged } from './editing';
import { EnginePicker } from '../settings/EnginePicker';

export function CameraForm({ camera, initialHost, initialName, discovered, identity, onSaved, onCloned, onRenamed, onDirtyChange, onBusyChange, onCancel }: { camera?: Camera; initialHost?: string; initialName?: string; discovered?: boolean; identity?: CameraIdentity; onSaved: () => void; onRenamed?: () => void; onDirtyChange?: (dirty: boolean) => void; onBusyChange?: (busy: boolean) => void; onCloned?: () => void; onCancel: () => void }) {
  const [input, setInput] = useState<CameraInput>({ onvif_port: camera?.onvif_port ?? null, media_engine: camera?.media_engine ?? null, id: camera?.id ?? null, name: camera?.name ?? initialName ?? '', address: camera ? cameraAddress(camera) : initialHost ?? '', username: camera?.username ?? '', password: null, path_main: camera?.path_main ?? '/stream1', path_sub: camera ? camera.path_sub ?? '' : '/stream2', source_kind: camera?.source_kind ?? (discovered ? 'onvif_discovered' : null) });
  const [savedName, setSavedName] = useState(camera?.name ?? '');
  const [nameSaved, setNameSaved] = useState(false);
  const [onvifPort, setOnvifPort] = useState(camera?.onvif_port?.toString() ?? '');
  const [onvifResult, setOnvifResult] = useState<PtzCapabilities>();
  const [onvifError, setOnvifError] = useState('');
  const [checkingOnvif, setCheckingOnvif] = useState(false);
  const [emptyPassword, setEmptyPassword] = useState(false);
  const [token, setToken] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  useEffect(() => { onBusyChange?.(busy); }, [busy, onBusyChange]);
  const connectionEdits = !!camera && connectionChanged(camera, input);
  const nameOnlyEdit = !!camera && !connectionEdits && !!input.name.trim() && input.name.trim() !== savedName;
  const dirty = !!camera && (input.name.trim() !== savedName || connectionEdits);
  useEffect(() => { onDirtyChange?.(dirty); }, [dirty, onDirtyChange]);
  const rename = async () => {
    if (!camera) return; setBusy(true); setError(''); setNameSaved(false); setToken(undefined);
    try { const name = await renameCamera(camera.id, savedName, input.name); setSavedName(name); setInput(old => ({ ...old, name })); setNameSaved(true); onRenamed?.(); }
    catch (error) { setError(message(error)); } finally { setBusy(false); }
  };
  const change = (value: Partial<CameraInput>) => { setNameSaved(false); setInput(old => ({ ...old, ...value })); setToken(undefined); setError(''); setOnvifResult(undefined); setOnvifError(''); };
  const test = async (event: FormEvent) => {
    event.preventDefault();
    if (onvifPort && (!/^\d+$/.test(onvifPort) || Number(onvifPort) < 1 || Number(onvifPort) > 65535)) { setError('Enter an ONVIF port from 1 to 65535.'); return; }
    setBusy(true); setError(''); setToken(undefined);
    try { setToken(await testCamera(input)); } catch (error) { setError(message(error)); } finally { setBusy(false); }
  };
  const save = async () => {
    if (!token && !nameOnlyEdit) return; setBusy(true); setError('');
    try { if (nameOnlyEdit && camera) await renameCamera(camera.id, savedName, input.name); else if (token) await saveCamera(token); setInput(old => ({ ...old, password: null, address: '' })); onSaved(); } catch (error) { setError(message(error)); setToken(undefined); } finally { setBusy(false); }
  };
  const remove = async () => {
    if (!camera) return; setBusy(true);
    try { await deleteCamera(camera.id); onSaved(); } catch (error) { setError(message(error)); } finally { setBusy(false); }
  };
  const clone = async () => {
    if (!camera) return; setBusy(true); setError('');
    try { await cloneCamera(camera.id); (onCloned ?? onSaved)(); } catch (error) { setError(message(error)); } finally { setBusy(false); }
  };
  const savedTarget = !!camera && input.address === `${camera.host.includes(':') ? `[${camera.host}]` : camera.host}:${camera.port}` && input.username === camera.username && input.password === null && input.onvif_port === (camera.onvif_port ?? null);
  const inspectOnvif = async () => {
    if (!camera || !savedTarget) return;
    setCheckingOnvif(true); setOnvifError('');
    try { setOnvifResult(await checkOnvif(camera.id)); } catch (error) { setOnvifError(message(error)); } finally { setCheckingOnvif(false); }
  };
  const detectedPort = onvifResult?.onvif_port ?? identity?.onvif_port;
  const supported = onvifResult ? onvifResult.profiles.length > 0 : identity?.ptz_supported;
  return <form onSubmit={test} className="stack">
    <p className="supporting">Use the camera's local RTSP account. For Tapo, enable Camera Account in its advanced settings first.</p>
    <p className="eyebrow">CAMERA / NAME</p>
    <Field label="Camera name" required maxLength={120} autoFocus value={input.name} onChange={e => change({ name: e.target.value })} disabled={busy} placeholder="Front entrance" onKeyDown={event => { if (camera && event.key === 'Enter') { event.preventDefault(); if (!busy && !checkingOnvif && input.name.trim() && input.name.trim() !== savedName) void rename(); } }} />
    {camera && <><p className="field-help">Name-only edits can be saved with Save camera without testing. Save name applies only the name when you also have unsaved connection edits.</p><Button type="button" disabled={busy || checkingOnvif || !input.name.trim() || input.name.trim() === savedName} onClick={() => void rename()}>Save name</Button>{nameSaved && <p className="success-line" role="status">Camera name saved.</p>}</>}
    <p className="eyebrow">CAMERA / CONNECTION</p>
    {camera && <p className="field-help">Saved address: <span className="connection-readout">{cameraAddress(camera)}</span>. Connection changes require Test connection, then Save camera. A failed test leaves the saved camera unchanged.</p>}
    <EnginePicker inherit value={input.media_engine} onChange={media_engine => change({ media_engine })} disabled={busy} />
    <Field label="Camera address or full RTSP URL" required type="password" autoComplete="off" spellCheck={false} value={input.address} onChange={e => change({ address: e.target.value, ...(e.target.value.includes('://') ? { path_main: null, path_sub: null } : {}) })} disabled={busy} placeholder="192.168.1.30 or rtsp://…" />
    <p className="field-help">Masked because a pasted URL may contain credentials. A full URL uses only that stream; add an optional substream under Stream paths.</p>
    <div className="field-row"><Field label="Username" autoComplete="off" value={input.username} onChange={e => change({ username: e.target.value })} disabled={busy} /><Field label={camera ? 'Password (blank keeps saved value)' : 'Password'} type="password" autoComplete="new-password" value={input.password ?? ''} onChange={e => change({ password: e.target.value || null })} disabled={busy || emptyPassword} /></div>
    {camera && <label className="check-field"><input type="checkbox" checked={emptyPassword} disabled={busy} onChange={e => { setEmptyPassword(e.target.checked); change({ password: e.target.checked ? '' : null }); }} />Use an empty password</label>}
    <details><summary>Stream paths</summary><div className="stack"><Field label="Main stream path" value={input.path_main ?? ''} onChange={e => change({ path_main: e.target.value })} placeholder="From URL, or /stream1" disabled={busy} /><Field label="Substream path (empty uses main)" value={input.path_sub ?? ''} onChange={e => change({ path_sub: e.target.value })} placeholder="/stream2" disabled={busy} /></div></details>
    <section className="stack" aria-label="ONVIF settings">
      <p className="eyebrow">ONVIF / CAMERA CONTROLS</p>
      <Field label="ONVIF port (optional)" inputMode="numeric" value={onvifPort} onChange={event => { setOnvifPort(event.target.value); change({ onvif_port: event.target.value ? Number(event.target.value) : null }); }} disabled={busy || checkingOnvif} placeholder="Auto-discover" />
      <p className="field-help">Leave blank for automatic discovery. An override is saved with the camera and takes precedence. ONVIF/PTZ is checked automatically after saving; video can work even without ONVIF.</p>
      {detectedPort && <p className="field-help">Detected ONVIF port: {detectedPort}{supported == null ? '' : supported ? ' · PTZ available' : ' · No compatible PTZ controls advertised'}</p>}
      {camera ? <><Button type="button" disabled={busy || checkingOnvif || !savedTarget} onClick={() => void inspectOnvif()}>{checkingOnvif ? 'Checking controls…' : 'Check controls'}</Button>{!savedTarget && <p className="field-help">Save connection or port changes before checking controls with the saved camera account.</p>}</> : <p className="field-help">Control availability will be discovered after this camera is saved.</p>}
      {onvifError && <p className="error-line" role="alert">{onvifError}</p>}
    </section>
    {error && <p className="error-line" role="alert">{error}</p>}
    {token && <p className="success-line" role="status">Connection verified. Ready to save.</p>}
    {connectionEdits && !token && <p className="field-help" role="status">Unsaved connection changes — test this configuration before saving.</p>}
    <div className="actions"><Button type="submit" disabled={busy}>{busy ? 'Working…' : 'Test connection'}</Button><Button type="button" disabled={busy || checkingOnvif || (!token && !nameOnlyEdit)} onClick={() => void save()}>Save camera</Button><Button type="button" disabled={busy} onClick={onCancel}>Cancel</Button></div>
    {camera && <div><p className="field-help">Show this stream in another tile. Clones use the saved configuration and credentials; unsaved edits are not copied.</p><Button type="button" disabled={busy} onClick={() => void clone()}>Clone camera</Button></div>}
    {camera && <div className="danger-zone"><p>Remove this camera and its saved credentials.</p>{confirmDelete ? <div className="actions"><Button type="button" disabled={busy} onClick={() => void remove()}>Confirm removal</Button><Button type="button" onClick={() => setConfirmDelete(false)}>Keep camera</Button></div> : <button type="button" className="text-button fault" onClick={() => setConfirmDelete(true)}>Remove camera</button>}</div>}
  </form>;
}
