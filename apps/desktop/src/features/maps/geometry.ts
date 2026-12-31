import type { Coordinates } from '../../../../../packages/ipc-types/Coordinates';
export function frameLocations(points: Coordinates[]): { bounds: [[number, number], [number, number]]; longitudes: number[] } | null {
  if (!points.length) return null;
  const values = points.map(point => ((point.longitude % 360) + 360) % 360);
  const sorted = [...values].sort((a, b) => a - b);
  let gap = -1, start = sorted[0];
  for (let i = 0; i < sorted.length; i++) {
    const next = sorted[(i + 1) % sorted.length] + (i === sorted.length - 1 ? 360 : 0);
    if (next - sorted[i] > gap) { gap = next - sorted[i]; start = sorted[(i + 1) % sorted.length]; }
  }
  const unwrapped = values.map(value => value < start ? value + 360 : value);
  const west = Math.min(...unwrapped), east = Math.max(...unwrapped);
  const shift = (west + east) / 2 > 180 ? -360 : 0;
  const latitudes = points.map(point => Math.max(-85.05112878, Math.min(85.05112878, point.latitude)));
  return { bounds: [[Math.min(...latitudes), west + shift], [Math.max(...latitudes), east + shift]], longitudes: unwrapped.map(value => value + shift) };
}
