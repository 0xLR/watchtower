export type AudioStatus = 'checking' | 'pcma' | 'available' | 'none' | 'unsupported' | 'unavailable' | 'unknown';
export const audioAvailable = (status: AudioStatus) => status === 'pcma' || status === 'available';
export const audioLabel = (status: AudioStatus): string => ({ checking: 'Checking audio…', pcma: 'PCMA · 8 kHz · mono', available: 'Audio available', none: 'No audio track', unsupported: 'Unsupported audio codec', unavailable: 'Camera audio unavailable', unknown: 'Audio unavailable in this transport' })[status];
