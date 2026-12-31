/** About six evenly spaced grid lines, without enumerating unbounded ranges. */
export function coordinateGrid(min: number, max: number): number[] {
  const span = max - min;
  if (!Number.isFinite(min) || !Number.isFinite(max) || !Number.isFinite(span) || span <= 0) return [];
  const scale = 10 ** Math.floor(Math.log10(span / 6));
  if (!Number.isFinite(scale) || scale <= 0) return [];
  const step = [1, 2, 5, 10].find(value => value * scale >= span / 6)! * scale;
  const first = Math.ceil(min / step) * step;
  const count = Math.max(0, Math.min(12, Math.floor((max - first) / step + 1e-8) + 1));
  return Array.from({ length: count }, (_, index) => Number((first + index * step).toPrecision(12)));
}
