import { useMaps } from './MapProvider';
import type { MapStyle } from '../../../../../packages/ipc-types/MapStyle';
export function MapControls() {
  const { preferences, busy, error, save } = useMaps();
  return <div className="stack map-preferences">
    <div className="actions"><label className="check-field"><input type="checkbox" checked={preferences.enabled} disabled={busy} onChange={event => void save({ ...preferences, enabled: event.target.checked })} />Online maps</label><label className="field"><span>Basemap</span><select aria-label="Basemap" value={preferences.style} disabled={busy} onChange={event => void save({ ...preferences, style: event.target.value as MapStyle })}><option value="street">Street map</option><option value="satellite">Satellite / aerial</option></select></label></div>
    <p className="field-help">Online maps send the viewed area and your IP to OpenStreetMap (street) or USGS (imagery). No account or key. Locations stay on this computer. Turn off for the bundled offline world overview and coordinate grid.</p>
    {preferences.style === 'satellite' && <p className="field-help">USGS imagery: detailed U.S. coverage; coarser global imagery. Close-up coverage outside the U.S. is limited.</p>}
    {error && <p className="error-line" role="alert">{error}</p>}
  </div>;
}
