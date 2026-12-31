import { lazy, Suspense, type ComponentProps } from 'react';
import type { MapCanvas as CanvasType } from './MapCanvas';
const Canvas = lazy(() => import('./MapCanvas').then(module => ({ default: module.MapCanvas })));
export function MapCanvas(props: ComponentProps<typeof CanvasType>) {
  return <Suspense fallback={<p className="field-help" role="status">Loading map…</p>}><Canvas {...props} /></Suspense>;
}
