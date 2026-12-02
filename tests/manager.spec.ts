import { test, expect } from '@playwright/test';

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    const w = window as any; const callbacks = new Map(); const listeners = new Map(); let sequence = 0;
    const state: any = { packs: [], settings: { theme: 'light', retentionDays: 7, adblockEnabled: true, smoothScrolling: true }, operation: null, cacheBytes: 0, cachePacks: 0, preferences: {}, projects: [], installations: [{ path: 'C:/Fonts/arial.ttf', fullName: 'Arial', packId: 'arial', installedAt: 1750000100 }], removals: [], history: [{ packId: 'arial', name: 'Arial', pageUrl: 'https://www.dafont.com/arial.font', downloadedAt: 1750000000, firstDownloadedAt: 1750000000, installedAt: 1750000100, bytes: 10000, fontCount: 1, downloads: 2 }] };
    const face = (family: string, style = 'Regular') => ({ family, fullName: family, style, postscript: family, weight: 400, italic: false, index: 0 });
    const fonts: any[] = [
      { id: 'arial', path: 'C:/Fonts/arial.ttf', format: 'TTF', scope: 'allUsers', registeredNames: ['Arial'], faces: [face('Arial')], health: 'healthy', issue: null, bytes: 100, removable: false, registered: true, fingerprint: 'same' },
      { id: 'arial-copy', path: 'C:/User/arial.ttf', format: 'TTF', scope: 'user', registeredNames: ['Arial'], faces: [face('Arial', 'Copy')], health: 'healthy', issue: null, bytes: 100, removable: true, registered: true, fingerprint: 'same' },
      { id: 'missing', path: 'C:/User/missing.otf', format: 'OTF', scope: 'user', registeredNames: ['Lost Font'], faces: [face('Lost Font')], health: 'broken', issue: 'The registered font file is missing.', bytes: 0, removable: true, registered: true, fingerprint: null },
      { id: 'times', path: 'C:/Fonts/times.ttf', format: 'TTF', scope: 'allUsers', registeredNames: ['Times New Roman'], faces: [face('Times New Roman')], health: 'healthy', issue: null, bytes: 100, removable: false, registered: true, fingerprint: 'different' },
    ];
    const emit = () => callbacks.get(listeners.get('state-changed'))?.({ payload: structuredClone(state) });
    w.__managerCalls = []; w.isTauri = true;
    w.__TAURI_INTERNALS__ = { metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } }, transformCallback: (fn: any) => { callbacks.set(++sequence, fn); return sequence; }, invoke: async (cmd: string, args: any) => {
      w.__managerCalls.push({ cmd, args });
      if (cmd === 'plugin:event|listen') { listeners.set(args.event, args.handler); return args.handler; }
      if (cmd === 'snapshot') return structuredClone(state);
      if (cmd === 'catalog_categories') return [];
      if (cmd === 'catalog_page') return { fonts: [], page: 1, hasNext: false, cached: false, sourceUrl: 'https://www.dafont.com/' };
      if (cmd === 'font_preview_check') return { missing: args.sample.includes('☃') ? '☃' : '' };
      if (cmd === 'scan_fonts') return { fonts: structuredClone(fonts), scannedAt: 1750000000, warnings: [] };
      if (cmd === 'font_preference') { const c = args.change; const key = c.family.normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''); state.preferences[key] = { family: c.family, favorite: false, pinned: false, projects: [], ...state.preferences[key], ...c }; state.projects = [...new Set(Object.values(state.preferences).flatMap((p: any) => p.projects))]; emit(); return structuredClone(state); }
      if (cmd === 'change') { state.settings = args.change.settings || state.settings; emit(); return structuredClone(state); }
      if (cmd === 'uninstall_font') { throw 'Fixture refuses mutation'; }
      return null;
    } };
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Manage', exact: true }).click();
  await expect(page.getByText('3 installed families', { exact: true })).toBeVisible();
});

test('installed families preview, favourites, pins, comparison and projects work', async ({ page }) => {
  await expect(page.locator('.managed-family')).toHaveCount(3);
  await expect(page.locator('.installed-preview').first()).toContainText('The quick brown fox');
  await page.getByLabel('Manager preview text').fill('Hello type');
  await page.getByLabel('Manager preview size').fill('64');
  await expect(page.locator('.installed-preview').first()).toContainText('Hello type');
  await page.getByLabel('Favourite Arial', { exact: true }).click();
  await page.getByLabel('Pin Arial', { exact: true }).click();
  await expect(page.getByLabel('Favourite Arial', { exact: true })).toHaveCSS('color', 'rgb(199, 45, 66)');
  await expect(page.getByLabel('Pin Arial', { exact: true })).toHaveCSS('color', 'rgb(148, 99, 0)');
  await page.getByRole('button', { name: 'Favourites', exact: true }).click();
  await expect(page.locator('.managed-family')).toHaveCount(1);
  await page.getByRole('button', { name: 'Arial', exact: true }).click();
  await page.getByLabel('Projects for Arial').fill('Brand, Website');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByLabel('Project collection')).toContainText('Brand');
  await page.getByRole('button', { name: 'All fonts', exact: true }).click();
  await page.getByRole('checkbox', { name: 'Compare Arial', exact: true }).check();
  await page.getByRole('checkbox', { name: 'Compare Times New Roman', exact: true }).check();
  await page.getByRole('button', { name: 'Compare (2)', exact: true }).click();
  await expect(page.locator('.managed-family')).toHaveCount(2);
});

test('broken registrations show safe explicit actions and duplicate groups', async ({ page }) => {
  await page.getByRole('button', { name: 'Needs attention', exact: true }).click();
  await expect(page.locator('.managed-family')).toHaveCount(1);
  await page.getByRole('button', { name: 'Lost Font', exact: true }).click();
  await expect(page.getByText('The registered font file is missing.', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Uninstall', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Remove the registration');
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  expect(await page.evaluate(() => (window as any).__managerCalls.some((c: any) => c.cmd === 'uninstall_font'))).toBe(false);
  await page.getByRole('button', { name: 'Uninstall', exact: true }).click();
  await page.getByRole('button', { name: 'Uninstall font', exact: true }).click();
  await expect(page.getByRole('dialog').getByRole('alert')).toHaveText('Fixture refuses mutation');
  await page.screenshot({ path: '.impeccable/review/manager-dialog-error.png', animations: 'disabled' });
  await page.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Duplicates', exact: true }).click();
  await expect(page.locator('.managed-family')).toHaveCount(1);
  await page.getByRole('button', { name: 'Arial', exact: true }).click();
  await expect(page.getByText(/Identical copy found/)).toHaveCount(2);
});

test('history remains visible without collection or cached ZIPs', async ({ page }) => {
  await page.getByRole('button', { name: 'Downloads', exact: true }).click();
  await page.getByRole('button', { name: 'History', exact: true }).click();
  await expect(page.getByRole('table')).toContainText('Arial');
  await expect(page.getByRole('table')).toContainText('2 downloads');
  await page.screenshot({ path: '.impeccable/review/manager-history.png', animations: 'disabled' });
  await expect(page.getByRole('button', { name: 'Download again', exact: true })).toBeEnabled();
});

test('manager ships in both themes at the minimum window size', async ({ page }) => {
  await page.getByLabel('Favourite Arial', { exact: true }).click(); await page.getByLabel('Pin Arial', { exact: true }).click();
  await page.screenshot({ path: '.impeccable/review/manager-light.png', animations: 'disabled' });
  await page.getByRole('button', { name: 'Open settings' }).click(); await page.getByRole('button', { name: 'Dark', exact: true }).click(); await page.keyboard.press('Escape');
  await page.screenshot({ path: '.impeccable/review/manager-dark.png', animations: 'disabled' });
  await page.setViewportSize({ width: 900, height: 600 });
  await page.screenshot({ path: '.impeccable/review/manager-900.png', animations: 'disabled' });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await expect(page.getByLabel('Font collection')).toBeVisible();
  await page.getByRole('button', { name: 'Needs attention', exact: true }).click(); await page.getByRole('button', { name: 'Lost Font', exact: true }).click();
  await page.screenshot({ path: '.impeccable/review/manager-broken.png', animations: 'disabled' });
});

test('missing sample characters and local preview errors are not file corruption', async ({ page }) => {
  await page.getByLabel('Manager preview text').fill('Aa ☃');
  await expect(page.locator('.sample-coverage').first()).toContainText('☃');
  await expect(page.locator('.missing-glyph').first()).toHaveAttribute('title', 'This character is not supplied by this font');
  await page.evaluate(() => { const original = FontFace.prototype.load; FontFace.prototype.load = function() { return this.family.includes('times') ? Promise.reject(new Error('Fixture font unavailable to browser')) : original.call(this); }; });
  await page.getByRole('button', { name: 'Downloads', exact: true }).click();
  await page.getByRole('button', { name: 'Manage', exact: true }).click();
  await page.getByLabel('Search installed fonts').fill('Times');
  await expect(page.locator('.managed-family')).toContainText('Windows could not provide a local preview');
  await page.getByRole('button', { name: 'Needs attention', exact: true }).click();
  await page.getByLabel('Font health').selectOption('preview');
  await expect(page.locator('.managed-family')).toHaveCount(1);
  await expect(page.locator('.managed-family')).toContainText('Preview unavailable');
  await expect(page.locator('.managed-family')).not.toContainText('Broken or missing');
});
