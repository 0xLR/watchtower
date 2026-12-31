import { describe, expect, it } from 'vitest';
import { PlaybackWatchdog } from '../player/watchdog';

describe('live video progress', () => {
  it('detects frozen frames even when the WebRTC clock advances', () => {
    const watchdog = new PlaybackWatchdog();
    expect(watchdog.stalled({ time: 1, frames: 30 }, 0)).toBe(false);
    expect(watchdog.stalled({ time: 14, frames: 30 }, 13000)).toBe(true);
  });
  it('continues checking after playback loses readyState and recovers on new frames', () => {
    const watchdog = new PlaybackWatchdog();
    watchdog.stalled({ time: 2, frames: 45 }, 0);
    expect(watchdog.stalled({ time: 2, frames: 45 }, 12000)).toBe(true);
    expect(watchdog.stalled({ time: 3, frames: 46 }, 12001)).toBe(false);
  });
  it('does not mistake off-screen rendering suppression for a frozen camera', () => {
    const watchdog = new PlaybackWatchdog();
    watchdog.stalled({ time: 0, frames: 30, visible: false }, 0);
    expect(watchdog.stalled({ time: 13, frames: 30, visible: false }, 13000)).toBe(false);
    expect(watchdog.stalled({ time: 14, frames: 30, visible: true }, 14000)).toBe(false);
    expect(watchdog.stalled({ time: 27, frames: 30, visible: true }, 27000)).toBe(true);
  });
  it('uses playback time when frame counters are unavailable', () => {
    const watchdog = new PlaybackWatchdog();
    watchdog.stalled({ time: 1 }, 0);
    expect(watchdog.stalled({ time: 2 }, 11000)).toBe(false);
    expect(watchdog.stalled({ time: 2 }, 23000)).toBe(true);
  });
});
