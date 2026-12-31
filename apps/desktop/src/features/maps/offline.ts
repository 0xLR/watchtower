import L from 'leaflet';
import land from './assets/ne_110m_land.geojson?raw';
import { coordinateGrid } from './grid';
const geography = JSON.parse(land) as NonNullable<Parameters<typeof L.geoJSON>[0]>;
/** Bundled public-domain geography; no requests or tile-cache dependency. */
export function offlineOverview(map: L.Map): () => void {
  map.createPane('offline-geography').style.zIndex = '150';
  const landLayers = [-360, 0, 360].map(offset => L.geoJSON(geography, {
    pane: 'offline-geography', interactive: false,
    style: { className: 'map-offline-land' },
    coordsToLatLng: coordinate => L.latLng(Math.max(-85.05112878, Math.min(85.05112878, coordinate[1])), coordinate[0] + offset),
    attribution: 'Made with <a href="https://www.naturalearthdata.com/">Natural Earth</a>',
  }).addTo(map));
  const grid = L.layerGroup().addTo(map);
  const label = (lat: number, lng: number, value: string) => L.marker([lat, lng], { interactive: false, keyboard: false,
    icon: L.divIcon({ className: 'map-grid-label', html: value, iconSize: [100, 18], iconAnchor: [0, 0] }),
  }).addTo(grid);
  const draw = () => {
    grid.clearLayers();
    const bounds = map.getBounds();
    const south = Math.max(-85, bounds.getSouth()), north = Math.min(85, bounds.getNorth());
    const west = bounds.getWest(), east = bounds.getEast();
    for (const lat of coordinateGrid(south, north)) {
      L.polyline([[lat, west], [lat, east]], { interactive: false, className: 'map-graticule' }).addTo(grid);
      label(lat, west + (east - west) * .02, `${Number(Math.abs(lat).toFixed(6))}°${lat < 0 ? 'S' : lat > 0 ? 'N' : ''}`);
    }
    for (const lng of coordinateGrid(west, east)) {
      L.polyline([[south, lng], [north, lng]], { interactive: false, className: 'map-graticule' }).addTo(grid);
      const normalized = ((lng + 180) % 360 + 360) % 360 - 180;
      label(north - (north - south) * .03, lng, `${Number(Math.abs(normalized).toFixed(6))}°${normalized < 0 ? 'W' : normalized > 0 ? 'E' : ''}`);
    }
  };
  map.on('moveend', draw); draw();
  return () => { map.off('moveend', draw); grid.remove(); landLayers.forEach(layer => layer.remove()); };
}
