import { describe, expect, it } from 'vitest';
import { cameraAddress, connectionChanged } from '../features/cameras/editing';
import type { Camera } from '../../../../packages/ipc-types/Camera';
import type { CameraInput } from '../../../../packages/ipc-types/CameraInput';
const camera: Camera = { id: 'camera', name: 'Porch', created_at: 1, sort_order: 0, host: '192.168.1.20', port: 554, username: 'viewer', path_main: '/stream1', path_sub: null, onvif_port: null, media_engine: null, source_kind: 'rtsp', is_local: true };
const input: CameraInput = { id: camera.id, name: camera.name, address: '192.168.1.20:554', username: camera.username, password: null, path_main: '/stream1', path_sub: '', onvif_port: null, media_engine: null, source_kind: 'rtsp' };
describe('camera edit workflow', () => {
  it('separates name-only edits and blank-preserved credentials from connection edits', () => {
    expect(connectionChanged(camera, { ...input, name: 'Renamed' })).toBe(false);
    for (const patch of [{ address: '192.168.1.21:554' }, { username: 'other' }, { password: '' }, { password: 'synthetic-replacement' }, { path_main: '/other' }, { path_sub: '/stream2' }, { media_engine: 'retina' as const }, { onvif_port: 2020 }]) {
      expect(connectionChanged(camera, { ...input, ...patch })).toBe(true);
    }
  });
  it('formats IPv6 addresses without embedding credentials', () => {
    expect(cameraAddress({ ...camera, host: 'fd00::1' })).toBe('[fd00::1]:554');
  });
});
