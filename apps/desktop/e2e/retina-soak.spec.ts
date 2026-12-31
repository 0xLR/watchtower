import { test, expect } from '@playwright/test';

test('native frozen picture reconnects without refreshing the grid', async ({ page }) => {
  test.skip(process.env.WATCHTOWER_TEST_ENGINE !== 'retina' || !process.env.WATCHTOWER_REAL_MEDIA, 'Requires native RTSP fixture');
  test.setTimeout(75000);
  let negotiations = 0;
  page.on('request', request => { if (request.method() === 'POST' && request.url().endsWith('/whep')) negotiations++; });
  await page.goto('/e2e/harness.html?count=3');
  await expect(page.locator('.video-readout')).toHaveCount(3, { timeout: 30000 });
  const before = negotiations;
  await page.locator('.camera-tile video').first().evaluate(node => {
    const video = node as HTMLVideoElement;
    const quality = video.getVideoPlaybackQuality();
    // Reproduce a stuck picture with a running media clock and low readyState.
    Object.defineProperty(video, 'getVideoPlaybackQuality', { value: () => quality });
    Object.defineProperty(video, 'readyState', { get: () => 0 });
    Object.defineProperty(video, 'currentTime', { get: () => performance.now() / 1000 });
    video.srcObject instanceof MediaStream && video.srcObject.getVideoTracks().forEach(track => track.stop());
  });
  await expect.poll(() => negotiations, { timeout: 45000 }).toBe(before + 1);
  await expect(page.locator('.video-readout')).toHaveCount(3, { timeout: 15000 });
  const video = page.locator('.camera-tile video').first();
  const frames = await video.evaluate(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames);
  await expect.poll(() => video.evaluate(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames)).toBeGreaterThan(frames);
});

test('native grid stays decoded and receives RTCP reports beyond startup', async ({ page }) => {
  test.skip(process.env.WATCHTOWER_TEST_ENGINE !== 'retina' || !process.env.WATCHTOWER_REAL_MEDIA, 'Requires native RTSP fixture');
  test.setTimeout(100000);
  let negotiations = 0;
  page.on('request', request => { if (request.method() === 'POST' && request.url().endsWith('/whep')) negotiations++; });
  await page.addInitScript(() => {
    const peers: RTCPeerConnection[] = [];
    Object.assign(window, { __soakPeers: peers });
    const Native = window.RTCPeerConnection;
    window.RTCPeerConnection = class extends Native {
      constructor(config?: RTCConfiguration) { super(config); peers.push(this); }
    };
  });
  // Keep every tile visible when asserting presented-frame counters.
  await page.setViewportSize({ width: 1440, height: 1600 });
  await page.goto('/e2e/harness.html?count=9');
  await expect(page.locator('.video-readout')).toHaveCount(9, { timeout: 30000 });
  const initialNegotiations = negotiations;
  const counters = () => page.locator('.camera-tile video').evaluateAll(videos => videos.map(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames));
  let before = await counters();
  for (let interval = 0; interval < 6; interval++) {
    await page.waitForTimeout(10000);
    const after = await counters();
    expect(after).toHaveLength(9);
    expect(after.every((frames, index) => frames > before[index])).toBe(true);
    before = after;
  }
  expect(negotiations).toBe(initialNegotiations);
  const reports = await page.evaluate(async () => {
    const peers = (window as unknown as { __soakPeers: RTCPeerConnection[] }).__soakPeers;
    return Promise.all(peers.filter(peer => peer.connectionState === 'connected').map(async peer => {
      const stats = await peer.getStats();
      let reports = 0;
      stats.forEach(stat => { if (stat.type === 'remote-outbound-rtp') reports += stat.reportsSent ?? 1; });
      return reports;
    }));
  });
  expect(reports).toHaveLength(9);
  expect(reports.every(count => count > 0)).toBe(true);
});

test('native off-screen video does not reconnect for intentionally held frame counters', async ({ page }) => {
  test.skip(process.env.WATCHTOWER_TEST_ENGINE !== 'retina' || !process.env.WATCHTOWER_REAL_MEDIA, 'Requires native RTSP fixture');
  test.setTimeout(50000);
  let negotiations = 0;
  page.on('request', request => { if (request.method() === 'POST' && request.url().endsWith('/whep')) negotiations++; });
  await page.goto('/e2e/harness.html?count=1');
  await expect(page.locator('.video-readout')).toHaveCount(1, { timeout: 25000 });
  const before = negotiations;
  await page.locator('.camera-tile video').evaluate(node => {
    const video = node as HTMLVideoElement; const quality = video.getVideoPlaybackQuality();
    Object.defineProperty(video, 'getVideoPlaybackQuality', { configurable: true, value: () => quality });
    Object.defineProperty(video, 'currentTime', { configurable: true, get: () => performance.now() / 1000 });
    (document.querySelector('.camera-grid') as HTMLElement).style.marginTop = '2000px';
  });
  await page.waitForTimeout(16000);
  expect(negotiations).toBe(before);
  await expect(page.locator('.video-readout')).toHaveCount(1);
  await page.locator('.camera-tile video').evaluate(node => {
    Reflect.deleteProperty(node, 'getVideoPlaybackQuality'); Reflect.deleteProperty(node, 'currentTime');
    (document.querySelector('.camera-grid') as HTMLElement).style.marginTop = '';
  });
  const frames = await page.locator('video').evaluate(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames);
  await expect.poll(() => page.locator('video').evaluate(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames)).toBeGreaterThan(frames);
});
