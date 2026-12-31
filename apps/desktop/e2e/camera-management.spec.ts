import { test, expect } from '@playwright/test';

test('discovery omits cameras that are already configured', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1&found=1');
  await page.getByRole('button', { name: 'Find cameras', exact: true }).first().click();
  await page.getByRole('checkbox', { name: /Test Ethernet/ }).check();
  await page.getByRole('dialog').getByRole('button', { name: 'Find cameras', exact: true }).click();
  await expect(page.getByRole('dialog').getByRole('status')).toHaveText('0 new cameras found');
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Add', exact: true })).toHaveCount(0);
  await expect(page.getByText('No new cameras found.', { exact: false })).toBeVisible();
});

test('clone from Cameras preserves settings and can be removed independently', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1');
  await page.getByRole('button', { name: 'Cameras', exact: true }).click();
  await page.getByRole('button', { name: 'Clone Test camera 01', exact: true }).click();
  await expect(page.locator('.camera-tile')).toHaveCount(2);
  await expect(page.locator('.camera-name').last()).toHaveText('Test camera 01 (copy)');
  if (await page.evaluate(() => (window as unknown as { __hasMedia: boolean }).__hasMedia)) {
    await expect(page.locator('.video-readout')).toHaveCount(2, { timeout: 25000 });
    const frames = await page.locator('.camera-tile video').evaluateAll(videos => videos.map(node => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames));
    await expect.poll(() => page.locator('.camera-tile video').evaluateAll((videos, before) => videos.every((node, index) => (node as HTMLVideoElement).getVideoPlaybackQuality().totalVideoFrames > before[index]), frames)).toBe(true);
  }
  await page.getByRole('button', { name: 'Edit Test camera 01 (copy)', exact: true }).click();
  await expect(page.getByLabel('Camera name', { exact: true })).toHaveValue('Test camera 01 (copy)');
  await expect(page.getByLabel('Camera address or full RTSP URL')).toHaveValue('127.0.0.1:8554');
  await expect(page.getByLabel('Password (blank keeps saved value)', { exact: true })).toHaveValue('');
  await page.getByText('Stream paths', { exact: true }).click();
  await expect(page.getByLabel('Main stream path', { exact: true })).toHaveValue('/watchtower-test');
  await expect(page.getByLabel('Substream path (empty uses main)', { exact: true })).toHaveValue('/watchtower-sub');
  await page.getByRole('button', { name: 'Remove camera', exact: true }).click();
  await page.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(page.locator('.camera-tile')).toHaveCount(1);
  await expect(page.locator('.camera-name')).toHaveText('Test camera 01');
});

test('cloning from edit copies saved values and generates distinct names', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1');
  for (const name of ['Test camera 01 (copy)', 'Test camera 01 (copy 2)']) {
    await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
    await page.getByLabel('Camera name', { exact: true }).fill('Unsaved draft');
    await page.getByRole('button', { name: 'Clone camera', exact: true }).click();
    await expect(page.locator('.camera-name').last()).toHaveText(name);
  }
  await expect(page.locator('.camera-tile')).toHaveCount(3);
  await expect(page.locator('.camera-name').first()).toHaveText('Test camera 01');
});

test('clone failure stays actionable without adding a tile', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1&clone_error=1');
  await page.getByRole('button', { name: 'Cameras', exact: true }).click();
  await page.getByRole('button', { name: 'Clone Test camera 01', exact: true }).click();
  await expect(page.getByRole('dialog').getByRole('alert')).toContainText('credential store');
  await expect(page.getByRole('button', { name: 'Clone Test camera 01', exact: true })).toBeEnabled();
  await expect(page.locator('.camera-tile')).toHaveCount(1);
});
