import { test, expect, type Page } from '@playwright/test';

async function open(page: Page, mode: string) {
  await page.goto(`/e2e/harness.html?count=1&ptz=${mode}`);
  await expect(page.getByRole('region', { name: 'PTZ controls' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Expand Test camera 01', exact: true }).click();
  await expect(page.getByRole('region', { name: 'PTZ controls' })).toBeVisible();
}
const requests = (page: Page, command: string) => page.evaluate(command => (window as unknown as { __ptzRequests: { command: string; payload: Record<string, unknown> }[] }).__ptzRequests.filter(request => request.command === command), command);

test('PTZ sidebar checks availability automatically and Stop remains available', async ({ page }) => {
  await open(page, 'both');
  await expect.poll(() => requests(page, 'ptz_capabilities')).toHaveLength(1);
  await expect(page.getByRole('button', { name: 'Zoom in', exact: true })).toBeEnabled();
  const videoBox = await page.locator('.video-stage').boundingBox();
  const controlsBox = await page.getByRole('region', { name: 'PTZ controls' }).boundingBox();
  expect(controlsBox!.x).toBeGreaterThanOrEqual(videoBox!.x + videoBox!.width);
  if (process.env.WATCHTOWER_REAL_MEDIA) {
    expect(await page.evaluate(() => (window as unknown as { __hasMedia: boolean }).__hasMedia)).toBe(true);
    await expect(page.locator('.video-readout')).toContainText('WEBRTC', { timeout: 25000 });
    await page.screenshot({ path: '../../docs/screenshots/ptz-controls.png', fullPage: true });
  }
  await page.getByRole('button', { name: 'Pan left', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Pan left', exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Stop camera movement', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Stop camera movement', exact: true }).click();
  await expect.poll(() => requests(page, 'ptz_stop')).toHaveLength(1);
  expect((await requests(page, 'ptz_move'))[0].payload.direction).toBe('left');
  await expect(page.getByRole('button', { name: 'Pan left', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
  await expect.poll(() => requests(page, 'ptz_move')).toHaveLength(2);
  await page.keyboard.press('Escape');
  await expect.poll(() => requests(page, 'ptz_release')).toHaveLength(1);
});

test('unsupported and unauthorized cameras show clear states without movement', async ({ page }) => {
  for (const mode of ['none', 'auth']) {
    await open(page, mode);
    if (mode === 'none') await expect(page.getByText(/No compatible ONVIF PTZ controls/)).toBeVisible();
    else await expect(page.getByRole('alert')).toContainText('camera rejected ONVIF');
    await expect(page.getByRole('button', { name: 'Pan left', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Zoom in', exact: true })).toBeDisabled();
    await expect(page.getByRole('button', { name: 'Stop camera movement', exact: true })).toBeDisabled();
    expect(await requests(page, 'ptz_move')).toHaveLength(0);
    await expect(page.locator('.camera-tile')).toHaveCount(1);
  }
});

test('pan-only capabilities and profile selection are respected', async ({ page }) => {
  await open(page, 'multi');
  await expect(page.getByLabel('ONVIF port (optional)', { exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Check controls', exact: true })).toHaveCount(0);
  await page.getByLabel('PTZ profile', { exact: true }).selectOption('profile-secondary');
  await expect(page.getByRole('button', { name: 'Pan left', exact: true })).toBeEnabled();
  await expect(page.getByRole('button', { name: 'Zoom in', exact: true })).toBeDisabled();
});

test('camera settings validate and remember ONVIF overrides and check saved controls', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1&ptz=both');
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  const port = page.getByLabel('ONVIF port (optional)', { exact: true });
  await expect(port).toHaveValue('');
  await port.fill('0');
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('1 to 65535');
  await port.fill('9090');
  await expect(page.getByRole('button', { name: 'Check controls', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  await page.getByRole('button', { name: 'Save camera', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  await expect(port).toHaveValue('9090');
  await expect(page.getByText('Detected ONVIF port: 9090', { exact: false })).toBeVisible();
  await page.getByRole('button', { name: 'Check controls', exact: true }).click();
  await expect.poll(() => requests(page, 'check_onvif')).toHaveLength(1);
  expect(await requests(page, 'ptz_move')).toHaveLength(0);
  await page.getByRole('button', { name: 'Clone camera', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01 (copy)', exact: true }).click();
  await expect(port).toHaveValue('9090');
});

test('late capability responses are released after leaving the expanded view', async ({ page }) => {
  await open(page, 'late');
  await expect.poll(() => requests(page, 'ptz_capabilities')).toHaveLength(1);
  await expect(page.getByRole('button', { name: 'Pan left', exact: true })).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('region', { name: 'PTZ controls' })).toHaveCount(0);
  await expect.poll(() => requests(page, 'ptz_release')).toHaveLength(1);
  expect(await requests(page, 'ptz_move')).toHaveLength(0);
});

test('PTZ sidebar stacks below the video in narrow windows', async ({ page }) => {
  await page.setViewportSize({ width: 800, height: 900 });
  await open(page, 'none');
  await expect(page.getByText(/No compatible ONVIF PTZ controls/)).toBeVisible();
  const videoBox = await page.locator('.video-stage').boundingBox();
  const controlsBox = await page.getByRole('region', { name: 'PTZ controls' }).boundingBox();
  expect(controlsBox!.y).toBeGreaterThan(videoBox!.y + videoBox!.height);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});
