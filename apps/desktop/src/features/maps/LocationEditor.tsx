import { useMemo, useState } from 'react';
import type { Coordinates } from '../../../../../packages/ipc-types/Coordinates';
import { saveCameraLocation, message } from '../../lib/client';
import { Button, Field } from '../../design/primitives';
import { MapControls } from './MapControls';
import { MapCanvas } from './MapViewport';
export function LocationEditor({ id, name, location, onSaved }: { id: string; name: string; location: Coordinates | null; onSaved: () => void }) {
  const [latitude, setLatitude] = useState(location?.latitude.toString() ?? '');
  const [longitude, setLongitude] = useState(location?.longitude.toString() ?? '');
  const [busy, setBusy] = useState(false); const [error, setError] = useState(''); const [saved, setSaved] = useState(false);
  const lat = Number(latitude), lng = Number(longitude);
  const valid = latitude.trim() !== '' && longitude.trim() !== '' && Number.isFinite(lat) && Number.isFinite(lng) && Math.abs(lat) <= 90 && Math.abs(lng) <= 180;
  const points = useMemo(() => valid ? [{ id, name, location: { latitude: lat, longitude: lng } }] : [], [valid, id, name, lat, lng]);
  const change = () => { setSaved(false); setError(''); };
  const save = async (value: Coordinates | null) => {
    setError(''); if (value && !valid) { setError('Enter latitude from -90 to 90 and longitude from -180 to 180.'); return; }
    setBusy(true);
    try { await saveCameraLocation(id, value); if (!value) { setLatitude(''); setLongitude(''); } setSaved(true); onSaved(); }
    catch (error) { setError(message(error)); } finally { setBusy(false); }
  };
  return <section className="stack" aria-label="Camera location">
    <p className="eyebrow">CAMERA / LOCATION</p>
    <p className="field-help">Click the map to choose a point, or enter coordinates. Location is optional and saved separately from stream settings. No device GPS is requested.</p>
    <MapControls />
    <MapCanvas points={points} onPick={point => { if (busy) return; setLatitude(point.latitude.toFixed(6)); setLongitude(point.longitude.toFixed(6)); change(); }} />
    <div className="field-row"><Field label="Latitude" value={latitude} inputMode="decimal" disabled={busy} onChange={event => { setLatitude(event.target.value); change(); }} /><Field label="Longitude" value={longitude} inputMode="decimal" disabled={busy} onChange={event => { setLongitude(event.target.value); change(); }} /></div>
    {error && <p role="alert" className="error-line">{error}</p>}{saved && <p role="status">Location saved.</p>}
    <div className="actions"><Button type="button" disabled={busy} onClick={() => void save({ latitude: lat, longitude: lng })}>Save location</Button><Button type="button" disabled={busy || !location} onClick={() => void save(null)}>Remove location</Button></div>
  </section>;
}
