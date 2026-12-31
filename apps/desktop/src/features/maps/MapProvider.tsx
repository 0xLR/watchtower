import { createContext, useCallback, useContext, useEffect, useState, type PropsWithChildren } from 'react';
import { listen } from '@tauri-apps/api/event';
import type { MapPreferences } from '../../../../../packages/ipc-types/MapPreferences';
import { getMapConfiguration, saveMapConfiguration, message } from '../../lib/client';
const offline: MapPreferences = { enabled: false, style: 'street' };
const Context = createContext<{ preferences: MapPreferences; error: string; busy: boolean; save: (value: MapPreferences) => Promise<void> }>({ preferences: offline, error: '', busy: false, save: async () => {} });
export const useMaps = () => useContext(Context);
export function MapProvider({ children }: PropsWithChildren) {
  const [preferences, setPreferences] = useState(offline); const [error, setError] = useState(''); const [busy, setBusy] = useState(false);
  const refresh = useCallback(async () => { try { setPreferences((await getMapConfiguration()).preferences); setError(''); } catch { setError('Map preferences could not be loaded. The coordinate grid remains available.'); } }, []);
  useEffect(() => { let disposed = false; let unlisten: (() => void) | undefined; void refresh(); void listen('maps:updated', () => void refresh()).then(cleanup => { if (disposed) cleanup(); else unlisten = cleanup; }); return () => { disposed = true; unlisten?.(); }; }, [refresh]);
  const save = async (value: MapPreferences) => { setBusy(true); setError(''); try { await saveMapConfiguration(value); setPreferences(value); } catch (error) { setError(message(error)); } finally { setBusy(false); } };
  return <Context.Provider value={{ preferences, error, busy, save }}>{children}</Context.Provider>;
}
