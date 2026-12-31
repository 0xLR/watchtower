// Test-only entrypoint. Excluded from Vite's production build.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import type { CameraView } from '../../../packages/ipc-types/CameraView';
import type { CameraInput } from '../../../packages/ipc-types/CameraInput';
import type { Settings } from '../../../packages/ipc-types/Settings';
import type { Playback } from '../../../packages/ipc-types/Playback';
const count = Number(new URL(location.href).searchParams.get('count') ?? 0);
const makeCamera = (index: number): CameraView => ({ location: null, camera: { id: `fixture-${index}`, name: `Test camera ${String(index + 1).padStart(2, '0')}`, created_at: 1, sort_order: index, host: '127.0.0.1', port: 8554, path_main: '/watchtower-test', path_sub: new URL(location.href).searchParams.has('no_sub') ? null : '/watchtower-sub', username: '', source_kind: 'rtsp', onvif_port: null, is_local: false }, identity: { camera_id: `fixture-${index}`, mac: null, onvif_endpoint_uuid: null, serial: null, model: null, onvif_port: null, ptz_supported: null, last_seen_at: null, last_seen_host: null }, tracking: false, status: 'idle' });
let cameras = Array.from({ length: count }, (_, index) => makeCamera(index));
if (new URL(location.href).searchParams.has('locations')) cameras.forEach((view, index) => { if (index < 2) view.location = { latitude: 40 + index, longitude: index ? -179 : 179 }; });
let settings: Settings = { media_engine: 'go2rtc', layout: 'auto', default_substream: true, background_sweep: false, selected_interfaces: [] };
let mapPreferences = { enabled: false, style: 'street' };
let tested: CameraInput | undefined;
let minimized = false;
const cameraRequests: string[] = [];
const credentialActions: string[] = [];
Object.assign(window, { __cameraRequests: cameraRequests, __credentialActions: credentialActions });
const ptzRequests: { command: string; payload: Record<string, unknown> }[] = [];
Object.assign(window, { __ptzRequests: ptzRequests });
let streams: { main: Playback; sub: Playback; unsupported?: Playback } | undefined;
try { const response = await fetch('/e2e/playback.json'); if (response.ok) streams = await response.json(); } catch { /* UI-only tests can run without media */ }
settings.media_engine = streams?.main.engine ?? 'go2rtc';
Object.assign(window, { __setMinimized: (value: boolean) => { minimized = value; }, __lastPlayback: null, __hasMedia: !!streams });
mockWindows('main');
mockIPC((command, args) => {
  const payload = args as Record<string, unknown>;
  cameraRequests.push(command);
  switch (command) {
    case 'map_configuration': return { preferences: mapPreferences };
    case 'save_map_configuration': mapPreferences = payload.preferences as typeof mapPreferences; return;
    case 'snapshot': return { available_engines: new URL(location.href).searchParams.has('native_only') ? ['retina'] : ['retina', 'go2rtc', 'mediamtx'], cameras: structuredClone(cameras), settings: structuredClone(settings), media_ready: true, warning: null };
    case 'app_info': return { version: '0.1.0' };
    case 'playback': Object.assign(window, { __lastPlayback: payload }); return (new URL(location.href).searchParams.has('audio_fixture') && streams ? (payload.id === 'fixture-1' ? streams.sub : payload.id === 'fixture-2' && streams.unsupported ? streams.unsupported : streams.main) : streams?.[payload.main ? 'main' : 'sub']) ?? { websocket_url: 'ws://127.0.0.1:1/unavailable', hls_url: 'http://127.0.0.1:1/unavailable' };
    case 'rename_camera': {
      const view = cameras.find(view => view.camera.id === payload.id);
      if (!view || view.camera.name !== payload.previousName) throw 'Camera changed. Refresh and try again.';
      const name = (payload.name as string).trim(); if (!name || name.includes('://')) throw 'Enter a valid camera name.';
      view.camera.name = name; tested = undefined; return name;
    }
    case 'test_camera': {
      tested = undefined;
      const input = payload.input as CameraInput;
      credentialActions.push(input.password === null ? 'keep' : input.password === '' ? 'empty' : 'replace');
      if (new URL(location.href).searchParams.has('test_error') || input.username === 'rejected') throw 'Camera connection failed. Check connection and credentials.';
      tested = structuredClone(input); return 'connection-receipt';
    }
    case 'save_camera': {
      if (!tested || payload.token !== 'connection-receipt') throw new Error('Test required');
      const existing = cameras.find(view => view.camera.id === tested!.id);
      const view = existing ?? makeCamera(cameras.length);
      const address = new URL(tested.address.includes('://') ? tested.address : `rtsp://${tested.address}`);
      view.camera.host = address.hostname.replace(/^\[|\]$/g, ''); view.camera.port = Number(address.port || 554); view.camera.username = tested.username;
      view.camera.path_main = tested.path_main ?? (address.pathname || '/stream1'); view.camera.path_sub = tested.path_sub || null;
      view.camera.name = tested.name; view.camera.media_engine = tested.media_engine; view.camera.onvif_port = tested.onvif_port;
      view.identity.onvif_port = tested.onvif_port ?? 2020; view.identity.ptz_supported = new URL(location.href).searchParams.get('ptz') === 'both';
      if (!existing) cameras.push(view); tested = undefined; return view.camera.id;
    }
    case 'clone_camera': {
      if (new URL(location.href).searchParams.has('clone_error')) throw 'The OS credential store is unavailable or locked. Unlock it and try again.';
      const source = cameras.find(view => view.camera.id === payload.id);
      if (!source) throw 'Camera not found';
      let number = 1; let name;
      do { name = `${source.camera.name} (copy${number === 1 ? '' : ` ${number}`})`; number++; } while (cameras.some(view => view.camera.name === name));
      const id = `clone-${crypto.randomUUID()}`;
      cameras.push({ ...source, location: null, camera: { ...source.camera, id, name, sort_order: cameras.length }, identity: { ...source.identity, camera_id: id } });
      return id;
    }
    case 'check_onvif':
    case 'ptz_capabilities': {
      ptzRequests.push({ command, payload });
      const mode = new URL(location.href).searchParams.get('ptz');
      if (mode === 'auth') throw 'The camera rejected ONVIF access. Check the saved camera account, PTZ permissions, and camera clock.';
      const profiles = !mode || mode === 'none' ? [] : [{ id: 'profile-main', name: 'Main controls', pan_tilt: mode !== 'zoom', zoom: mode === 'both' || mode === 'zoom' }];
      if (mode === 'multi') profiles.push({ ...profiles[0], id: 'profile-secondary', name: 'Second camera channel' });
      const camera = cameras.find(view => view.camera.id === payload.id);
      const port = camera?.camera.onvif_port ?? 2020;
      if (camera) { camera.identity.onvif_port = port; camera.identity.ptz_supported = profiles.length > 0; }
      const result = { onvif_port: port, session_id: command === 'check_onvif' ? '' : 'session-main', profiles };
      return mode === 'late' ? new Promise(resolve => setTimeout(() => resolve(result), 700)) : result;
    }
    case 'ptz_move':
    case 'ptz_stop':
    case 'ptz_release': {
      ptzRequests.push({ command, payload });
      return command === 'ptz_move' ? new Promise(resolve => setTimeout(resolve, 500)) : undefined;
    }
    case 'save_camera_location': { const view = cameras.find(view => view.camera.id === payload.id); if (!view) throw 'Camera not found'; view.location = payload.location as CameraView['location']; return; }
    case 'delete_camera': cameras = cameras.filter(view => view.camera.id !== payload.id); return;
    case 'save_settings': settings = payload.settings as Settings; return;
    case 'reorder_cameras': cameras = (payload.ids as string[]).map(id => cameras.find(view => view.camera.id === id)!); return;
    case 'network_interfaces': return [{ id: 'test', name: 'Test Ethernet', address: '192.168.1.10', prefix: 24, virtual_hint: false }];
    case 'scan_cameras': return { devices: new URL(location.href).searchParams.has('found') && !cameras.some(view => view.camera.host === '127.0.0.1') ? [{ host: '127.0.0.1', port: 8554, name: 'Discovered test', model: null, serial: null, mac: null, endpoint_uuid: null, onvif_port: null }] : [], warnings: [] };
    case 'plugin:window|is_minimized': return minimized;
    case 'plugin:window|is_visible': return true;
    case 'plugin:event|listen': return 1;
    default: return null;
  }
}, { shouldMockEvents: true });
await import('../src/main');
