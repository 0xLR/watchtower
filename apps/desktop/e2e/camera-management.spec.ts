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

test('name-only saves work without a connection test and update map labels', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1&locations=1&test_error=1');
  if (process.env.WATCHTOWER_REAL_MEDIA) {
    await expect(page.locator('.video-readout')).toContainText('WEBRTC', { timeout: 25000 });
    await page.locator('.camera-tile video').evaluate(video => { (video as HTMLElement).dataset.renameProbe = 'same-video'; });
  }
  await page.getByRole('button', { name: 'Cameras', exact: true }).click();
  await page.getByRole('button', { name: 'Edit settings for Test camera 01', exact: true }).click();
  await page.getByLabel('Camera name', { exact: true }).fill('Front entrance');
  await expect(page.getByRole('button', { name: 'Save name', exact: true })).toBeEnabled();
  await page.getByLabel('Camera name', { exact: true }).press('Enter');
  await expect(page.getByText('Camera name saved.', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __cameraRequests: string[] }).__cameraRequests.filter(command => command === 'test_camera'))).toHaveLength(0);
  await expect(page.getByLabel('Password (blank keeps saved value)', { exact: true })).toHaveValue('');
  await page.getByRole('button', { name: 'Close panel', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Edit Front entrance', exact: true })).toHaveText('Edit');
  if (process.env.WATCHTOWER_REAL_MEDIA) await expect(page.locator('.camera-tile video')).toHaveAttribute('data-rename-probe', 'same-video');
  await page.getByRole('button', { name: 'Map', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Located cameras', exact: true })).toContainText('Front entrance');
});

test('failed connection edits keep the saved camera and discard prompts preserve drafts', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1');
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  await expect(page.getByText('Saved address:', { exact: false })).toContainText('127.0.0.1:8554');
  await expect(page.getByLabel('Camera address or full RTSP URL')).toHaveAttribute('type', 'password');
  await page.getByLabel('Username', { exact: true }).fill('rejected');
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Camera connection failed');
  await expect(page.getByRole('button', { name: 'Save camera', exact: true })).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(page.getByText('You have unsaved camera changes.', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Keep editing', exact: true }).click();
  await expect(page.getByLabel('Username', { exact: true })).toHaveValue('rejected');
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  await expect(page.getByLabel('Username', { exact: true })).toHaveValue('');
  await expect(page.getByLabel('Camera address or full RTSP URL')).toHaveValue('127.0.0.1:8554');
});

test('clone connection edits require fresh tests and preserve independent source settings', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1');
  await page.getByRole('button', { name: 'Cameras', exact: true }).click();
  await page.getByRole('button', { name: 'Clone Test camera 01', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01 (copy)', exact: true }).click();
  await page.getByLabel('Camera address or full RTSP URL').fill('192.168.1.50:8554');
  await page.getByLabel('Username', { exact: true }).fill('viewer');
  await page.getByLabel('Password (blank keeps saved value)', { exact: true }).fill('synthetic-replacement');
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Save camera', exact: true })).toBeEnabled();
  await page.getByText('Stream paths', { exact: true }).click();
  await page.getByLabel('Main stream path', { exact: true }).fill('/other');
  await expect(page.getByRole('button', { name: 'Save camera', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  await page.getByRole('button', { name: 'Save camera', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  await expect(page.getByLabel('Camera address or full RTSP URL')).toHaveValue('127.0.0.1:8554');
  await page.getByRole('button', { name: 'Close panel', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Test camera 01 (copy)', exact: true }).click();
  await expect(page.getByLabel('Camera address or full RTSP URL')).toHaveValue('192.168.1.50:8554');
  await expect(page.getByLabel('Password (blank keeps saved value)', { exact: true })).toHaveValue('');
  await page.getByRole('checkbox', { name: 'Use an empty password', exact: true }).check();
  await page.getByRole('button', { name: 'Test connection', exact: true }).click();
  expect(await page.evaluate(() => (window as unknown as { __credentialActions: string[] }).__credentialActions.at(-1))).toBe('empty');
});

test('Save name leaves connection drafts unsaved and discarded drafts never overwrite the camera', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1');
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  await page.getByLabel('Username', { exact: true }).fill('unsaved-viewer');
  await page.getByLabel('Camera name', { exact: true }).fill('Renamed camera');
  await page.getByRole('button', { name: 'Save name', exact: true }).click();
  await expect(page.getByText('Camera name saved.', { exact: true })).toBeVisible();
  await expect(page.getByLabel('Username', { exact: true })).toHaveValue('unsaved-viewer');
  await expect(page.getByRole('button', { name: 'Save camera', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Close panel', exact: true }).click();
  await page.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await page.getByRole('button', { name: 'Edit Renamed camera', exact: true }).click();
  await expect(page.getByLabel('Username', { exact: true })).toHaveValue('');
  await expect(page.getByLabel('Camera name', { exact: true })).toHaveValue('Renamed camera');
  await page.screenshot({ path: '../../docs/screenshots/camera-editing.png', fullPage: true });
});

test('Save camera directly saves a name-only edit without testing and guards mixed edits', async ({ page }) => {
  await page.goto('/e2e/harness.html?count=1&test_error=1');
  await page.getByRole('button', { name: 'Edit Test camera 01', exact: true }).click();
  const save = page.getByRole('button', { name: 'Save camera', exact: true });
  await page.getByLabel('Camera name', { exact: true }).fill('Front door');
  await expect(save).toBeEnabled();
  await page.getByLabel('Username', { exact: true }).fill('changed');
  await expect(save).toBeDisabled();
  await page.getByLabel('Username', { exact: true }).fill('');
  await expect(save).toBeEnabled();
  await save.click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Expand Front door', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __cameraRequests: string[] }).__cameraRequests.filter(command => command === 'test_camera'))).toHaveLength(0);
});
