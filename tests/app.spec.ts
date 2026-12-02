import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';

test('web preview is honest and empty navigation works', async ({ page }) => {
  await page.goto('/');
  await page.screenshot({ path: '.impeccable/review/copy-empty.png', animations: 'disabled' });
  await expect(page.getByRole('heading', { name: 'Browse in the desktop app' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Download', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Downloads', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'No font packs yet' })).toBeVisible();
  await page.getByRole('button', { name: 'Open settings' }).click();
  await expect(page.getByRole('dialog')).toBeVisible();
  await page.screenshot({ path: '.impeccable/review/copy-settings.png', animations: 'disabled' });
  await expect(page.getByLabel('Automatically clear after')).toHaveValue('7');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).not.toBeVisible();
});

test('site injection adds correct packs, avoids duplicates and themes previews selectively', async ({ page }) => {
  await page.route('https://www.dafont.com/', route => route.fulfill({ contentType: 'text/html', body: '<html><head></head><body><div class="lv1left dfbg"><a><strong>Test Family</strong></a></div><div class="lv1right dfbg">Sans serif</div><div class="lv2right"><a href="./faq.php#copyright">Demo</a></div><div class="dlbox"><a class="dl" href="//dl.dafont.com/dl/?f=test_family">Download</a></div><div class="preview" style="background-image:url(/img/preview/test.png)"></div><img id="author-photo" src="data:," /></body></html>' }));
  await page.goto('https://www.dafont.com/');
  await page.addScriptTag({ content: readFileSync('src/website.js', 'utf8') });
  await expect(page.getByRole('button', { name: 'Add to collection: test family' })).toHaveCount(1);
  await page.evaluate(() => (window as any).__dafontBrowserSync('dark', ['test_family']));
  await expect(page.getByRole('button', { name: 'In collection: test family' })).toHaveText('Added to collection');
  expect(await page.locator('body').evaluate(el => getComputedStyle(el).backgroundColor)).toBe('rgb(23, 23, 23)');
  expect(await page.locator('.preview').evaluate(el => getComputedStyle(el).filter)).toBe('invert(1)');
  expect(await page.locator('#author-photo').evaluate(el => getComputedStyle(el).filter)).toBe('none');
  await page.evaluate(() => (window as any).__dafontBrowserSync('light', []));
  await expect(page.getByRole('button', { name: 'Add to collection: test family' })).toHaveCount(1);
  expect(await page.locator('html').getAttribute('data-db-dark')).toBeNull();
});
