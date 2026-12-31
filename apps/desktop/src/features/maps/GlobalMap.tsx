import { useMemo, useState } from 'react';
import type { CameraView } from '../../../../../packages/ipc-types/CameraView';
import { Button } from '../../design/primitives';
import { MapCanvas } from './MapViewport';
import { MapControls } from './MapControls';
export function GlobalMap({ cameras, onOpen, onEdit, onAdd }: { onAdd: () => void; cameras: CameraView[]; onOpen: (id: string) => void; onEdit: (id: string) => void }) {
  const [selectedId, setSelectedId] = useState<string>();
  const points = useMemo(() => cameras.flatMap(view => view.location ? [{ id: view.camera.id, name: view.camera.name, location: view.location }] : []), [cameras]);
  const selected = cameras.find(view => view.camera.id === selectedId && view.location);
  const unassigned = cameras.filter(view => !view.location);
  return <section className="stack" aria-label="Global camera map">
    <div className="section-heading"><div><p className="eyebrow">LOCATIONS / WORLD</p><h1>Camera map</h1></div><div className="actions"><p className="supporting">{points.length} located / {cameras.length} cameras</p><Button onClick={onAdd}>+ Add camera</Button></div></div>
    <MapControls />
    {!cameras.length && <p className="supporting" role="status">No cameras yet. Add a camera, then assign its location in camera settings.</p>}
    {!!cameras.length && !points.length && <p className="supporting" role="status">No camera locations assigned. Choose a camera below to place it on the map.</p>}
    <div className="global-map-layout"><div className="global-camera-map"><MapCanvas points={points} selectedId={selected?.camera.id} onSelect={setSelectedId} /></div>
      <aside className="stack map-camera-list" aria-label="Map camera details">
        {selected ? <section className="stack map-selection" aria-label="Selected camera"><p className="eyebrow">SELECTED CAMERA</p><h2>{selected.camera.name}</h2><p className="coordinate-readout">{selected.location!.latitude.toFixed(6)}, {selected.location!.longitude.toFixed(6)}</p><p className="supporting">{selected.status}</p><Button onClick={() => onOpen(selected.camera.id)}>Open live camera</Button><Button onClick={() => onEdit(selected.camera.id)}>Edit camera location</Button></section> : <p className="field-help">Select a marker or a camera below to identify it and open its live video.</p>}
        <section className="stack" aria-label="Located cameras"><h2>Located cameras</h2>{points.length ? points.map(point => <button key={point.id} className="button map-camera-button" aria-pressed={point.id === selected?.camera.id} onClick={() => setSelectedId(point.id)}>{point.name}</button>) : <p className="field-help">No assigned locations.</p>}</section>
        <section className="stack" aria-label="Unassigned cameras"><h2>Without a location ({unassigned.length})</h2>{unassigned.length ? unassigned.map(view => <Button key={view.camera.id} onClick={() => onEdit(view.camera.id)} aria-label={`Assign location to ${view.camera.name}`}>{view.camera.name} · Assign location</Button>) : <p className="field-help">All cameras have locations.</p>}</section>
      </aside>
    </div>
  </section>;
}
