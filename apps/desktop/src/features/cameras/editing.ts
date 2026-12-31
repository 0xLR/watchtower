import type { Camera } from '../../../../../packages/ipc-types/Camera';
import type { CameraInput } from '../../../../../packages/ipc-types/CameraInput';
export const cameraAddress = (camera: Camera) => `${camera.host.includes(':') ? `[${camera.host}]` : camera.host}:${camera.port}`;
/** Conservative: equivalent pasted URLs still require a connection test. */
export function connectionChanged(camera: Camera, input: CameraInput): boolean {
  return input.address !== cameraAddress(camera) || input.username !== camera.username
    || input.password !== null || input.path_main !== camera.path_main
    || (input.path_sub || null) !== camera.path_sub || input.onvif_port !== camera.onvif_port
    || (input.media_engine ?? null) !== (camera.media_engine ?? null) || input.source_kind !== camera.source_kind;
}
