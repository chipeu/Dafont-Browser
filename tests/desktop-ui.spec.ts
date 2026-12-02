import { test, expect } from '@playwright/test';

test('new packs are selected and progress uses bytes and font counts', async ({ page }) => {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (e: unknown) => void>();
    const listeners = new Map<string, number>(); let callbackId = 0;
    const base = { pageUrl: 'https://www.dafont.com/test.font', license: 'Test fixture', error: null, downloadedAt: null, sha256: null, bytes: 0, fontCount: 2, installedCount: 0, downloadTotal: null, processedFonts: 0 };
    let state = { packs: [{ ...base, id: 'test_font', name: 'Test Font', status: 'queued' }], settings: { theme: 'light', retentionDays: 7, adblockEnabled: true, smoothScrolling: true }, cacheBytes: 0, cachePacks: 0, operation: null } as any;
    const emit = () => callbacks.get(listeners.get('state-changed')!)?.({ payload: structuredClone(state) });
    (window as any).isTauri = true;
    (window as any).__TAURI_INTERNALS__ = {
      metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main' } },
      transformCallback: (cb: (e: unknown) => void) => { callbacks.set(++callbackId, cb); return callbackId; },
      invoke: async (cmd: string, args: any) => {
        if (cmd === 'plugin:event|listen') { listeners.set(args.event, args.handler); return args.handler; }
        if (cmd === 'snapshot') return structuredClone(state);
        if (cmd === 'catalog_categories') return [];
        if (cmd === 'catalog_page') return { fonts: [], page: 1, hasNext: false, sourceUrl: 'https://www.dafont.com/new.php', cached: false };
        if (cmd === 'change') { if (args.change.type === 'settings') state.settings = args.change.settings; emit(); return structuredClone(state); }
        if (cmd === 'run_batch') {
          state.operation = { action: args.action, ids: args.ids, completed: 0, total: 1, errors: 0, running: true };
          Object.assign(state.packs[0], args.action === 'download' ? { status: 'downloading', bytes: 256, downloadTotal: 1024 } : { status: 'installing', processedFonts: 1, fontCount: 2 }); emit(); return;
        }
        return null;
      },
    };
    (window as any).__testComplete = () => { Object.assign(state.packs[0], { status: 'downloaded', bytes: 1024, sha256: 'fixture-sha' }); state.operation.running = false; state.operation.completed = 1; emit(); };
    (window as any).__testUnknownSize = () => { state.packs[0].downloadTotal = null; emit(); };
  });
  await page.goto('/');
  await expect(page.getByRole('checkbox', { name: 'Select Test Font in collection' })).toBeChecked();
  await page.getByRole('button', { name: /^Download\s*1$/ }).click();
  await expect(page.getByRole('progressbar', { name: 'Test Font downloading progress' })).toHaveAttribute('aria-valuenow', '25');
  await expect(page.getByRole('progressbar', { name: 'Download batch progress' })).toHaveAttribute('aria-valuenow', '25');
  await page.evaluate(() => (window as any).__testUnknownSize());
  await expect(page.getByRole('progressbar', { name: 'Test Font downloading progress' })).not.toHaveAttribute('aria-valuenow');
  await page.evaluate(() => (window as any).__testComplete());
  await page.getByRole('button', { name: /^Install selected/ }).click();
  await expect(page.getByRole('progressbar', { name: 'Test Font installing progress' })).toHaveAttribute('aria-valuenow', '50');
  await expect(page.getByText('1 of 2 font files')).toBeVisible();
});
