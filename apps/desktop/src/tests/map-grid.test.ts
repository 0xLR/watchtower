import { describe, expect, it } from 'vitest';
import { coordinateGrid } from '../features/maps/grid';
describe('adaptive coordinate grid', () => {
  it('stays visible at both world and camera scales', () => {
    for (const span of [360, 5, .01, .0001]) {
      const lines = coordinateGrid(-span / 2, span / 2);
      expect(lines.length).toBeGreaterThanOrEqual(3);
      expect(lines.length).toBeLessThanOrEqual(12);
      expect(lines.some(value => value === 0)).toBe(true);
    }
  });
  it('is bounded and rejects invalid viewports', () => {
    expect(coordinateGrid(10, 10)).toEqual([]);
    expect(coordinateGrid(NaN, 10)).toEqual([]);
    expect(coordinateGrid(10, Infinity)).toEqual([]);
    expect(coordinateGrid(-179, 181).every(Number.isFinite)).toBe(true);
  });
});
