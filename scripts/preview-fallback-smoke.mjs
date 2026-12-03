import { chromium, expect } from '@playwright/test';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9227');
const page = browser.contexts().flatMap(c => c.pages()).find(p => p.url().includes('1420'));
if (!page) throw new Error('Debug app missing');
const candidates = await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('catalog_preview_fallbacks', { pageUrl: 'https://www.dafont.com/bebas-neue.font' }));
expect(candidates.length).toBeGreaterThan(0);
// Mount the actual preview component with a missing image. Native IPC is immutable;
// this exercises real recovery without replacing it or altering app state.
await page.evaluate(async () => {
  const { FontPreview } = await import('/src/components/catalogue.tsx');
  const reactModule = await import('/node_modules/.vite/deps/react.js'); const React = reactModule.default || reactModule;
  const clientModule = await import('/node_modules/.vite/deps/react-dom_client.js'); const { createRoot } = clientModule.default || clientModule;
  document.getElementById('fallback-preview-test')?.remove();
  const host = document.createElement('section'); host.id = 'fallback-preview-test';
  host.style.cssText = 'position:fixed;left:40px;right:370px;top:100px;z-index:40;background:var(--background);padding:24px;border:1px solid var(--border);border-radius:6px;';
  document.body.append(host);
  createRoot(host).render(React.createElement('div', {}, React.createElement('h2', {}, 'Bebas Neue'), React.createElement(FontPreview, {
    font: { id: 'bebas_neue', name: 'Bebas Neue', pageUrl: 'https://www.dafont.com/bebas-neue.font', previewUrl: 'https://www.dafont.com/img/preview/__dafontbrowser_missing.png', author: '', license: '', category: '' },
    sample: 'Fallback sample', size: 64, active: true,
  })));
});
const preview = page.locator('#fallback-preview-test');
await expect(preview.locator('.font-preview-image')).toBeVisible({ timeout: 60000 });
await expect(preview.getByText('Original preview', { exact: true })).toBeVisible();
expect(await preview.locator('.font-preview-image').evaluate(image => image.naturalWidth)).toBeGreaterThan(10);
await page.screenshot({ path: '.impeccable/review/preview-fallback-native.png', animations: 'disabled' });
await page.getByRole('button', { name: 'Open settings' }).click();
await page.getByRole('button', { name: 'Dark', exact: true }).click(); await page.keyboard.press('Escape');
await page.screenshot({ path: '.impeccable/review/preview-fallback-native-dark.png', animations: 'disabled' });
console.log('Real FontPreview recovered a deliberately missing image through the native DaFont page endpoint. No font ZIP downloaded.');
console.log(candidates);
await browser.close();
