import { describe, expect, it } from 'vitest';
import { frameLocations } from '../features/maps/geometry';
describe('global camera framing', () => {
  it('handles empty, identical and polar locations', () => {
    expect(frameLocations([])).toBeNull();
    const frame = frameLocations([{ latitude: 90, longitude: 0 }, { latitude: 90, longitude: 0 }])!;
    expect(frame.bounds[0][0]).toBeLessThan(86); expect(frame.bounds[1][0]).toBeLessThan(86);
    expect(frame.longitudes).toEqual([0, 0]);
  });
  it('frames the shortest interval across the date line', () => {
    const frame = frameLocations([{ latitude: 0, longitude: 179 }, { latitude: 10, longitude: -179 }])!;
    expect(frame.bounds[1][1] - frame.bounds[0][1]).toBe(2);
    expect(Math.abs(frame.longitudes[1] - frame.longitudes[0])).toBe(2);
  });
  it('keeps ordinary longitudes and clamps only the map display', () => {
    const frame = frameLocations([{ latitude: -90, longitude: -75 }, { latitude: 40, longitude: -70 }])!;
    expect(frame.bounds[1][1] - frame.bounds[0][1]).toBe(5);
    expect(frame.bounds[0][0]).toBeGreaterThan(-86);
  });
});
