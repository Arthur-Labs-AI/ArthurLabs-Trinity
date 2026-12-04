import { expect, test } from '@playwright/test';
import { downloadLinks } from '../src/lib/download-links';

for (const width of [320, 390, 768, 1440]) {
  test(`paired download sources are consistent and fit at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 1000 });
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    for (const product of ['studio', 'nexus', 'sentry', 'suite'] as const) {
      await page.goto(`/${product}`);
      await expect(page.locator('header[data-ready]')).toHaveAttribute('data-ready', 'true');
      const groups = page.locator('[data-download-links]');
      expect(await groups.count()).toBeGreaterThanOrEqual(2);
      for (const group of await groups.all()) {
        const id = await group.getAttribute('data-download-links') as keyof typeof downloadLinks;
        await expect(group.locator('a')).toHaveCount(2);
        await expect(group.locator('a').nth(0)).toHaveAttribute('href', downloadLinks[id].googleDrive);
        await expect(group.locator('a').nth(1)).toHaveAttribute('href', downloadLinks[id].githubRelease);
        await expect(group).toHaveAttribute('data-placeholder', 'true');
        for (const link of await group.locator('a').all()) {
          await expect(link).toHaveAttribute('target', '_blank');
          await expect(link).toHaveAttribute('rel', 'noopener noreferrer');
          if (await link.isVisible()) {
            const box = await link.boundingBox();
            expect(box!.x).toBeGreaterThanOrEqual(0);
            expect(box!.x + box!.width).toBeLessThanOrEqual(width + 1);
          }
        }
      }
      const section = page.locator(product === 'suite' ? '#downloads' : `#${product}-downloads`);
      await expect(section.locator('[data-download-links]')).toHaveCount(product === 'suite' ? 4 : 1);
      await expect(section).toContainText('Temporary links');
      await expect(page.locator('a[download]')).toHaveCount(0);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
      if (product === 'nexus') {
        await section.scrollIntoViewIfNeeded();
        const nav = page.getByRole('navigation', { name: 'Nexus product navigation' });
        for (const link of await nav.locator('[data-download-links] a').all()) {
          const box = await link.boundingBox();
          expect(box!.x + box!.width).toBeLessThanOrEqual(width);
          await expect(link).toBeInViewport();
        }
      }
    }
    expect(errors).toEqual([]);
  });
}
