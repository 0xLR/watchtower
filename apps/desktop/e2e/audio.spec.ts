import { test, expect } from '@playwright/test';

test('native PCMA audio decodes with video and Listen controls keep one camera audible', async ({ page }) => {
  test.skip(process.env.WATCHTOWER_TEST_ENGINE !== 'retina' || !process.env.WATCHTOWER_REAL_MEDIA || process.env.WATCHTOWER_TEST_AUDIO !== '1', 'Requires synthetic PCMA, video-only and unsupported-audio fixtures');
  test.setTimeout(120000);
  await page.addInitScript(() => {
    const peers: RTCPeerConnection[] = []; Object.assign(window, { __audioPeers: peers });
    const Original = window.RTCPeerConnection;
    window.RTCPeerConnection = class extends Original { constructor(config?: RTCConfiguration) { super(config); peers.push(this); } };
  });
  await page.goto('/e2e/harness.html?count=4&audio_fixture=1');
  await expect(page.locator('.video-readout')).toHaveCount(4, { timeout: 35000 });
  const tiles = page.locator('.camera-tile');
  await expect(tiles.nth(0).getByText('PCMA · 8 kHz · mono', { exact: true })).toBeVisible();
  await expect(tiles.nth(1).getByText('No audio track', { exact: true })).toBeVisible();
  await expect(tiles.nth(2).getByText('Unsupported audio codec', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Listen to Test camera 02', exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Listen to Test camera 03', exact: true })).toBeDisabled();
  const initialPeers = await page.evaluate(() => (window as unknown as { __audioPeers: RTCPeerConnection[] }).__audioPeers.length);
  const video = tiles.nth(0).locator('video');
  await expect.poll(() => video.evaluate(node => { const stream = (node as HTMLVideoElement).srcObject as MediaStream; return [stream.getVideoTracks().length, stream.getAudioTracks().length]; })).toEqual([1, 1]);
  expect(await video.evaluate(node => (node as HTMLVideoElement).muted)).toBe(true);
  await page.getByRole('button', { name: 'Listen to Test camera 01', exact: true }).click();
  await expect.poll(() => video.evaluate(node => (node as HTMLVideoElement).muted)).toBe(false);
  await expect.poll(() => page.evaluate(async () => {
    const peers = (window as unknown as { __audioPeers: RTCPeerConnection[] }).__audioPeers;
    let decoded = 0; let energy = 0; let packets = 0;
    for (const peer of peers.filter(peer => peer.connectionState === 'connected')) {
      const stats = await peer.getStats(); stats.forEach(stat => { if (stat.type === 'inbound-rtp' && (stat.kind === 'audio' || stat.mediaType === 'audio')) { decoded += stat.totalSamplesReceived ?? 0; energy += stat.totalAudioEnergy ?? 0; packets += stat.packetsReceived ?? 0; } });
    }
    return { packets: packets > 0, decoded: decoded > 0, energy: energy > 0 };
  }), { timeout: 20000 }).toEqual({ packets: true, decoded: true, energy: true });
  const audioCounters = () => page.evaluate(async () => {
    const currentVideo = document.querySelector('.camera-tile video') as HTMLVideoElement;
    const track = (currentVideo.srcObject as MediaStream).getAudioTracks()[0];
    const peer = (window as unknown as { __audioPeers: RTCPeerConnection[] }).__audioPeers.find(peer => peer.connectionState === 'connected' && peer.getReceivers().some(receiver => receiver.track === track));
    const result = { samples: 0, packets: 0, energy: 0 };
    if (peer) (await peer.getStats()).forEach(stat => { if (stat.type === 'inbound-rtp' && stat.kind === 'audio') { result.samples += stat.totalSamplesReceived ?? 0; result.packets += stat.packetsReceived ?? 0; result.energy += stat.totalAudioEnergy ?? 0; } });
    return result;
  });
  let beforeAudio = await audioCounters();
  // Cross several RTCP intervals; a negotiated track alone does not prove sustained sound.
  for (let interval = 0; interval < 3; interval++) {
    await page.waitForTimeout(8000);
    const afterAudio = await audioCounters();
    expect(afterAudio.samples).toBeGreaterThan(beforeAudio.samples);
    expect(afterAudio.packets).toBeGreaterThan(beforeAudio.packets);
    expect(afterAudio.energy).toBeGreaterThan(beforeAudio.energy);
    beforeAudio = afterAudio;
  }
  const volume = page.getByRole('slider', { name: 'Volume for Test camera 01', exact: true });
  await volume.press('Home');
  for (let step = 0; step < 3; step++) await volume.press('PageUp');
  await expect.poll(() => video.evaluate(node => (node as HTMLVideoElement).volume)).toBe(.3);
  await page.getByRole('button', { name: 'Listen to Test camera 04', exact: true }).click();
  await expect.poll(() => video.evaluate(node => (node as HTMLVideoElement).muted)).toBe(true);
  expect(await tiles.nth(3).locator('video').evaluate(node => (node as HTMLVideoElement).muted)).toBe(false);
  await page.getByRole('button', { name: 'Mute Test camera 04', exact: true }).click();
  await expect.poll(() => tiles.nth(3).locator('video').evaluate(node => (node as HTMLVideoElement).muted)).toBe(true);
  expect(await page.evaluate(() => (window as unknown as { __audioPeers: RTCPeerConnection[] }).__audioPeers.length)).toBe(initialPeers);
  await page.getByRole('button', { name: 'Listen to Test camera 04', exact: true }).click();
  await video.click();
  await expect(page.getByRole('button', { name: 'Mute Test camera 01', exact: true })).toBeEnabled({ timeout: 25000 });
  await expect.poll(() => page.locator('.camera-tile video').evaluate(node => (node as HTMLVideoElement).muted)).toBe(false);
  await page.getByRole('button', { name: 'Mute Test camera 01', exact: true }).click();
  await expect.poll(() => page.locator('.camera-tile video').evaluate(node => (node as HTMLVideoElement).muted)).toBe(true);
  await page.screenshot({ path: '../../docs/screenshots/native-audio.png', fullPage: true });
  await page.getByRole('button', { name: 'Map', exact: true }).click();
  await page.getByRole('button', { name: 'Live feeds', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Listen to Test camera 01', exact: true })).toBeEnabled({ timeout: 25000 });
  expect(await page.locator('.camera-tile video').evaluateAll(videos => videos.every(node => (node as HTMLVideoElement).muted))).toBe(true);
});
