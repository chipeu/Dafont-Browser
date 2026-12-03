import { test, expect } from '@playwright/test';

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as any; const callbacks = new Map(); const listeners = new Map(); let id = 0;
    const state = { packs: [], settings: { theme: 'light', retentionDays: 7, adblockEnabled: true, smoothScrolling: true }, operation: null, cacheBytes: 0, cachePacks: 0 } as any;
    w.__catalogueCalls = [];
    const emit = () => callbacks.get(listeners.get('state-changed'))?.({ payload: structuredClone(state) });
    w.isTauri = true;
    w.__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      transformCallback: (callback: unknown) => { callbacks.set(++id, callback); return id; },
      invoke: async (cmd: string, args: any) => {
        w.__catalogueCalls.push({ cmd, args });
        if (cmd === 'plugin:event|listen') { listeners.set(args.event, args.handler); return args.handler; }
        if (cmd === 'snapshot') return structuredClone(state);
        if (cmd === 'catalog_categories') return [{ name: 'Basic', categories: [{ id: 501, name: 'Sans serif' }, { id: 502, name: 'Serif' }] }];
        if (cmd === 'catalog_page') {
          const q = args.request;
          if (q.query === 'error') throw 'DaFont is unavailable. Try again.';
          const fonts = q.query === 'nothing' ? [] : Array.from({ length: 20 }, (_, n) => ({ id: `font_${q.page}_${n}`, name: `${q.query || (q.mode === 'category' ? 'Category' : 'Test')} Font ${q.page}-${n}`, author: 'Test author', license: '100% Free', category: 'Basic > Sans serif', pageUrl: 'https://www.dafont.com/test.font', previewUrl: 'https://img.dafont.com/preview.php?ttf=test0&text=The+quick+brown+fox&size=65&y=63&psize=l' }));
          return { fonts, page: q.page, hasNext: q.page === 1, cached: false, sourceUrl: 'https://www.dafont.com/new.php' };
        }
        if (cmd === 'catalog_preview') return 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=';
        if (cmd === 'collect_font') {
          state.packs.push({ ...args.font, status: 'queued', error: null, sha256: null, downloadedAt: null, bytes: 0, fontCount: 0, installedCount: 0, downloadTotal: null, processedFonts: 0 }); emit(); return structuredClone(state);
        }
        if (cmd === 'change') { state.settings = args.change.settings || state.settings; emit(); return structuredClone(state); }
        return null;
      },
    };
  });
});

test('catalogue filters, previews and collection stay in sync', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'New fonts', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Sans serif', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Sans serif', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Category Font 1-0', exact: true })).toBeVisible();
  await page.getByLabel('Preview text', { exact: true }).fill('Hello fonts');
  await page.getByLabel('Preview size', { exact: true }).fill('72');
  await expect.poll(() => page.evaluate(() => (window as any).__catalogueCalls.filter((c: any) => c.cmd === 'catalog_preview').some((c: any) => new URL(c.args.url).searchParams.get('text') === 'Hello fonts'))).toBe(true);
  const beforeSizeChange = await page.evaluate(() => (window as any).__catalogueCalls.filter((c: any) => c.cmd === 'catalog_preview').length);
  await page.getByLabel('Preview size', { exact: true }).fill('80');
  await page.waitForTimeout(220);
  expect(await page.evaluate(() => (window as any).__catalogueCalls.filter((c: any) => c.cmd === 'catalog_preview').length)).toBe(beforeSizeChange);
  await page.getByRole('button', { name: 'Add to collection: Category Font 1-0', exact: true }).click();
  await expect(page.getByRole('button', { name: 'In collection: Category Font 1-0', exact: true })).toBeDisabled();
  await expect(page.getByRole('checkbox', { name: 'Select Category Font 1-0 in collection' })).toBeChecked();
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await expect(page.getByText('Page 2', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Next', exact: true })).toBeDisabled();
  await page.getByLabel('Search fonts', { exact: true }).fill('Omega');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Results for “Omega”' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Omega Font 1-0', exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__catalogueCalls.some((c: any) => c.cmd === 'browser_init'))).toBe(false);
});

test('preview failures recover through original and detail-page images', async ({ page }) => {
  await page.addInitScript(() => {
    const original = (window as any).__TAURI_INTERNALS__.invoke;
    (window as any).__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
      if (cmd === 'catalog_page') { const result = await original(cmd, args); for (const font of result.fonts) { const url = new URL(font.previewUrl); url.searchParams.set('ttf', `page${result.page}`); font.previewUrl = url.toString(); } return result; }
      if (cmd === 'catalog_preview') {
        const url = new URL(args.url);
        if (url.pathname === '/preview.php' && url.searchParams.get('text') !== 'The quick brown fox') throw 'Custom image unavailable';
        if ((window as any).__failPrimary && url.pathname === '/preview.php') throw 'Missing listing image';
      }
      if (cmd === 'catalog_preview_fallbacks') return ['https://www.dafont.com/img/preview/t/e/test0.png'];
      return original(cmd, args);
    };
  });
  await page.goto('/');
  const first = page.locator('.font-result').first();
  await expect(first.locator('.font-preview-image')).toBeVisible();
  await page.getByLabel('Preview text', { exact: true }).fill('Fallback sample');
  await expect(first.getByText('Original preview', { exact: true })).toBeVisible();
  await expect(first.locator('.font-preview-image')).toHaveAttribute('alt', 'Test Font 1-0 original preview');
  await page.evaluate(() => (window as any).__failPrimary = true);
  await page.getByLabel('Preview text', { exact: true }).fill('Fresh detail preview');
  // A new listing URL bypasses the already working default image cache.
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await expect(page.getByText('Page 2', { exact: true })).toBeVisible();
  await expect(first.locator('.font-preview-image')).toBeVisible();
  await expect(first.getByText('Original preview', { exact: true })).toBeVisible();
  expect(await page.evaluate(() => (window as any).__catalogueCalls.some((c: any) => c.cmd === 'catalog_preview' && c.args.url.includes('/img/preview/')))).toBe(true);
  await page.screenshot({ path: '.impeccable/review/preview-fallback.png', animations: 'disabled' });
});

test('undecodable images fall back and total failure offers the original site', async ({ page }) => {
  await page.addInitScript(() => {
    const original = (window as any).__TAURI_INTERNALS__.invoke;
    (window as any).__TAURI_INTERNALS__.invoke = async (cmd: string, args: any) => {
      if (cmd === 'catalog_preview') return 'data:image/png;base64,bm90IGFuIGltYWdl';
      if (cmd === 'catalog_preview_fallbacks') return [];
      return original(cmd, args);
    };
  });
  await page.goto('/');
  const first = page.locator('.font-result').first();
  await expect(first.locator('.preview-error')).toBeVisible();
  await expect(first.getByRole('button', { name: 'Retry', exact: true })).toBeVisible();
  await expect(first.getByRole('button', { name: 'View on DaFont', exact: true })).toBeVisible();
  await expect(first.locator('.font-preview-image')).toHaveCount(0);
});

test('empty results and errors have recovery actions', async ({ page }) => {
  await page.goto('/');
  await page.getByLabel('Search fonts', { exact: true }).fill('nothing');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'No fonts found' })).toBeVisible();
  await page.getByLabel('Search fonts', { exact: true }).fill('error');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Couldn’t load fonts' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
});

test('inertia scroll stops for keyboard navigation and reduced motion is respected', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.font-result')).toHaveCount(20);
  const results = page.getByLabel('Font results', { exact: true });
  await results.focus();
  await results.dispatchEvent('wheel', { deltaY: 300, deltaMode: 0, bubbles: true, cancelable: true });
  await expect.poll(() => results.evaluate(el => el.scrollTop)).toBeGreaterThan(100);
  await page.keyboard.press('Home');
  await expect.poll(() => results.evaluate(el => el.scrollTop)).toBe(0);
  await page.waitForTimeout(160);
  expect(await results.evaluate(el => el.scrollTop)).toBe(0);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  expect(await page.locator('.font-result-page').evaluate(el => getComputedStyle(el).animationName)).toBe('none');
  await page.getByRole('button', { name: 'Open settings' }).click();
  await page.getByText('Help', { exact: true }).click();
  await expect(page.getByText(/Reduced-motion settings take priority/)).toBeVisible();
});

test('inertia stops requesting frames when results shrink during a scroll', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('.font-result')).toHaveCount(20);
  await page.evaluate(() => {
    const original = window.requestAnimationFrame.bind(window);
    (window as any).__frameCount = 0;
    window.requestAnimationFrame = callback => { (window as any).__frameCount++; return original(callback); };
  });
  const results = page.getByLabel('Font results', { exact: true });
  await results.dispatchEvent('wheel', { deltaY: 10000, deltaMode: 0, bubbles: true, cancelable: true });
  await expect.poll(() => results.evaluate(el => el.scrollTop)).toBeGreaterThan(100);
  await page.locator('.font-result').evaluateAll(rows => rows.slice(1).forEach(row => row.remove()));
  await page.waitForTimeout(120);
  const settled = await page.evaluate(() => (window as any).__frameCount);
  await page.waitForTimeout(160);
  expect(await page.evaluate(() => (window as any).__frameCount)).toBe(settled);
});
