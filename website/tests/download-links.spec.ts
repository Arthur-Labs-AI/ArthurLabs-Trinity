import { expect, test, type Locator } from '@playwright/test';
import { downloadLinks, type DownloadPlatform, type DownloadProductId } from '../src/lib/download-links';

async function checkSources(group: Locator) {
  const product = await group.getAttribute('data-download-links') as DownloadProductId;
  const platform = await group.getAttribute('data-platform') as DownloadPlatform;
  const source = downloadLinks[product].platforms[platform]!;
  await expect(group.locator('a')).toHaveCount(2);
  await expect(group).toHaveAttribute('data-placeholder', 'false');
  const drive = group.locator('a').nth(0);
  if (source.googleDrive) {
    await expect(drive).toHaveAttribute('href', source.googleDrive);
    await expect(drive).toHaveAttribute('aria-disabled', 'false');
  } else {
    await expect(drive).not.toHaveAttribute('href');
    await expect(drive).toHaveAttribute('aria-disabled', 'true');
    await expect(drive).toHaveAttribute('tabindex', '-1');
  }
  await expect(group.locator('a').nth(1)).toHaveAttribute('href', source.githubRelease);
  for (const link of await group.locator('a').all()) {
    await expect(link).toHaveAttribute('target', '_blank');
    await expect(link).toHaveAttribute('rel', 'noopener noreferrer');
  }
}

for (const width of [320, 390, 768, 1440]) {
  test(`live download destinations are consistent and fit at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 1000 });
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    for (const product of ['studio', 'nexus', 'sentry', 'suite'] as const) {
      await page.goto(`/${product}`);
      await expect(page.locator('header[data-ready]')).toHaveAttribute('data-ready', 'true');
      const section = page.locator(product === 'suite' ? '#downloads' : `#${product}-downloads`);
      await expect(section.locator('[data-download-links]')).toHaveCount(product === 'suite' ? 4 : 1);
      for (const group of await page.locator('[data-download-links]').all()) {
        await checkSources(group);
        for (const element of await group.locator('a,button').all()) {
          if (await element.isVisible()) {
            const box = await element.boundingBox();
            expect(box!.x).toBeGreaterThanOrEqual(0);
            expect(box!.x + box!.width).toBeLessThanOrEqual(width + 1);
          }
        }
      }
      await expect(page.locator('main')).not.toContainText('Temporary links');
      await expect(page.locator('main')).not.toContainText('links will be added soon');
      if (product !== 'suite') {
        const selector = section.getByRole('group', { name: `${downloadLinks[product].name} download platform` });
        await expect(selector.getByRole('button', { name: 'Windows', exact: true })).toBeVisible();
        await expect(selector.getByRole('button', { name: 'macOS', exact: true })).toBeVisible();
        for (const platform of Object.keys(downloadLinks[product].platforms)) {
          await selector.getByRole('button', { name: platform === 'windows' ? 'Windows' : platform === 'macos' ? 'macOS' : 'Android', exact: true }).click();
          for (const group of await page.locator(`[data-download-links=${product}]`).all()) {
            await expect(group).toHaveAttribute('data-platform', platform);
            await checkSources(group);
          }
        }
      }
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    }
    expect(errors).toEqual([]);
  });
}

test('Nexus preserves the Windows version difference and offers both macOS download sources', async ({ page }) => {
  await page.goto('/nexus');
  await expect(page.locator('header[data-ready]')).toHaveAttribute('data-ready', 'true');
  const section = page.locator('#nexus-downloads');
  const selector = section.getByRole('group', { name: 'Nexus download platform' });
  await selector.getByRole('button', { name: 'Windows', exact: true }).click();
  await expect(section).toContainText('Google Drive currently contains the earlier RC1 installer');
  await expect(section.locator('[data-download-links]')).toContainText('1.0.0-rc.2');
  await selector.getByRole('button', { name: 'macOS', exact: true }).click();
  const drive = section.getByRole('link', { name: /Google Drive/ });
  await expect(drive).toHaveAttribute('aria-disabled', 'false');
  await expect(drive).toHaveAttribute('href', 'https://drive.google.com/drive/folders/1fFWOH3y2gIXhGG5zNBoRa-Y5UtYFFMbs');
  await expect(section).not.toContainText('Google Drive folder has no installer yet');
  await expect(section.getByRole('link', { name: /GitHub Release/ })).toHaveAttribute('href', downloadLinks.nexus.platforms.macos!.githubRelease);
});

test('Studio Android uses the actual APK release and Trinity distinguishes its Drive collection', async ({ page }) => {
  await page.goto('/suite');
  const studio = page.locator('#downloads [data-download-links=studio]');
  await studio.getByRole('button', { name: 'Android', exact: true }).click();
  await expect(studio).toContainText('ARM64 APK');
  await expect(studio).toContainText('debug-signed');
  await expect(studio.getByRole('link', { name: /GitHub Release/ })).toHaveAttribute('href', downloadLinks.studio.platforms.android!.githubRelease);
  const bundle = page.locator('#downloads [data-download-links=suite]');
  await expect(bundle).toContainText('collection of individual applications');
  await expect(bundle.locator('select')).toHaveCount(0);
  await expect(bundle).toHaveAttribute('data-platform', 'windows');
});

for (const [platform, userAgent, expected] of [
  ['MacIntel', 'Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)', 'macos'],
  ['Linux armv8l', 'Mozilla/5.0 (Linux; Android 15)', 'android'],
  ['Win32', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)', 'windows'],
] as const) {
  test(`initial platform follows ${expected} and can be overridden`, async ({ page }) => {
    await page.addInitScript(({ platform, userAgent }) => {
      Object.defineProperty(navigator, 'platform', { value: platform });
      Object.defineProperty(navigator, 'userAgent', { value: userAgent });
    }, { platform, userAgent });
    await page.goto('/studio');
    const selector = page.locator('#studio-downloads').getByRole('group', { name: 'Arthur Studio download platform' });
    await expect(selector.getByRole('button', { name: expected === 'windows' ? 'Windows' : expected === 'macos' ? 'macOS' : 'Android', exact: true })).toHaveAttribute('aria-pressed', 'true');
    await selector.getByRole('button', { name: 'Windows', exact: true }).click();
    for (const group of await page.locator('[data-download-links=studio]').all()) await expect(group).toHaveAttribute('data-platform', 'windows');
    await page.goto('/suite');
    await expect(page.locator('#downloads [data-download-links=suite]')).toHaveAttribute('data-platform', 'windows');
  });
}
