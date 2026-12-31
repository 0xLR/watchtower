import { useEffect, useRef, useState } from 'react';
import L from 'leaflet';
import { offlineOverview } from './offline';
import { frameLocations } from './geometry';
import { useMaps } from './MapProvider';
import 'leaflet/dist/leaflet.css';
import type { Coordinates } from '../../../../../packages/ipc-types/Coordinates';
export type MapPoint = { id: string; name: string; location: Coordinates };
export function MapCanvas({ points, onPick, onSelect, selectedId }: { selectedId?: string; points: MapPoint[]; onPick?: (point: Coordinates) => void; onSelect?: (id: string) => void }) {
  const { preferences } = useMaps();
  const [tileError, setTileError] = useState(false);
  const [retry, setRetry] = useState(0);
  const element = useRef<HTMLDivElement>(null);
  const map = useRef<L.Map | undefined>(undefined);
  const markers = useRef(new Map<string, L.Marker>());
  const pick = useRef(onPick); pick.current = onPick;
  const select = useRef(onSelect); select.current = onSelect;
  useEffect(() => {
    const instance = L.map(element.current!, { worldCopyJump: true, minZoom: 1, maxZoom: 20 }).setView([20, 0], 2);
    map.current = instance;
    instance.attributionControl.setPrefix('<a href="https://leafletjs.com">Leaflet</a>');
    const removeOverview = offlineOverview(instance);
    instance.on('click', (event: L.LeafletMouseEvent) => pick.current?.({ latitude: event.latlng.lat, longitude: ((event.latlng.lng + 180) % 360 + 360) % 360 - 180 }));
    const observer = new ResizeObserver(() => instance.invalidateSize()); observer.observe(element.current!);
    return () => { observer.disconnect(); removeOverview(); instance.remove(); map.current = undefined; };
  }, []);
  useEffect(() => {
    const instance = map.current!;
    // A fresh layer resets failures and preserves the map's center and zoom.
    let active = true; const timer = setTimeout(() => setTileError(false), 0);
    if (!preferences.enabled) return () => { active = false; clearTimeout(timer); };
    const satellite = preferences.style === 'satellite';
    const layer = L.tileLayer(satellite ? 'https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}' : 'https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
      maxNativeZoom: satellite ? 16 : 19, maxZoom: 20, keepBuffer: 0, updateWhenIdle: true,
      attribution: satellite ? '<a href="https://www.usgs.gov/programs/national-geospatial-program/national-map">USGS The National Map</a> · USDA NAIP · NASA Blue Marble · USGS Landsat' : '© <a href="https://www.openstreetmap.org/copyright">OpenStreetMap contributors</a>',
    }).addTo(instance);
    layer.on('tileerror', () => { if (active) setTileError(true); });
    return () => { active = false; clearTimeout(timer); layer.remove(); };
  }, [preferences.enabled, preferences.style, retry]);
  useEffect(() => {
    const instance = map.current!;
    const group = L.layerGroup().addTo(instance);
    const frame = frameLocations(points.map(point => point.location));
    points.forEach((point, index) => {
      const position: L.LatLngExpression = [Math.max(-85.05112878, Math.min(85.05112878, point.location.latitude)), frame!.longitudes[index]];
      const marker = L.marker(position, { title: point.name, alt: point.name, icon: L.divIcon({ className: 'camera-map-marker', html: '<span aria-hidden="true">+</span>', iconSize: [28, 28], iconAnchor: [14, 14] }) }).addTo(group);
      const label = document.createElement('span'); label.textContent = point.name; marker.bindTooltip(label);
      marker.getElement()?.setAttribute('aria-label', `Camera location: ${point.name}`);
      markers.current.set(point.id, marker);
      marker.on('click', event => { L.DomEvent.stopPropagation(event); select.current?.(point.id); });
    });

    const currentMarkers = markers.current;
    return () => { group.remove(); currentMarkers.clear(); };
  }, [points]);
  useEffect(() => {
    const frame = frameLocations(points.map(point => point.location));
    if (frame) map.current?.fitBounds(frame.bounds, { maxZoom: preferences.enabled ? 16 : 4, padding: [35, 35] });
  }, [points, preferences.enabled]);
  useEffect(() => {
    for (const [id, marker] of markers.current) marker.getElement()?.classList.toggle('is-selected', id === selectedId);
    if (selectedId) { const marker = markers.current.get(selectedId); if (marker) map.current?.panTo(marker.getLatLng()); }
  }, [selectedId, points]);
  return <div className="stack"><div ref={element} className={`camera-map${preferences.enabled && !tileError ? ' is-online' : ''}`} role="region" aria-label={onPick ? 'Choose camera location on map' : 'Camera locations map'} />{!preferences.enabled && <p className="field-help" role="status">Offline coordinate grid. Bundled world overview; street and satellite detail require Online maps. <button type="button" className="text-button" onClick={() => map.current?.fitBounds([[-60, -180], [80, 180]], { animate: false })}>World overview</button></p>}{tileError && <div className="field-help" role="status">Some map tiles are unavailable. Locations and coordinate editing still work. <button type="button" className="text-button" onClick={() => setRetry(value => value + 1)}>Retry tiles</button></div>}</div>;
}
