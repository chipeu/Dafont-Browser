import { chromium, expect } from '@playwright/test';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9227');
const pages = browser.contexts().flatMap(c => c.pages());
let site = pages.find(p => p.url().startsWith('https://www.dafont.com'));
const shell = pages.find(p => (p.url().includes('1420') || p.url().includes('tauri.localhost')));
if (!shell) throw new Error('Run the desktop debug build first');
if (!site) { await shell.getByRole('button', { name: 'Open DaFont', exact: true }).click(); await expect.poll(() => { site = browser.contexts().flatMap(c => c.pages()).find(p => p.url().startsWith('https://www.dafont.com')); return !!site; }).toBe(true); }
const cdp = await site.context().newCDPSession(site);
await cdp.send('Network.enable');
let blockedStatus;
cdp.on('Network.responseReceived', event => {
  if (event.response.url.includes('/pagead/dafont-browser-block-test')) blockedStatus = event.response.status;
});
await site.evaluate(() => { void fetch('https://pagead2.googlesyndication.com/pagead/dafont-browser-block-test', { mode: 'no-cors', cache: 'no-store' }).catch(() => {}); });
await expect.poll(() => blockedStatus).toBe(204);
const rejected = await site.evaluate(() => window.__TAURI_INTERNALS__.invoke('snapshot').then(() => false).catch(() => true));
if (!rejected) throw new Error('Remote DaFont IPC was not rejected');
console.log('Ad request blocked locally (HTTP 204); remote app commands rejected.');
console.log(await shell.locator('.account-scope').textContent());
await shell.getByRole('button', { name: 'Back to catalogue', exact: true }).click();
await expect.poll(() => browser.contexts().flatMap(c => c.pages()).length).toBe(1);
console.log('DaFont fallback closed; catalogue uses a single webview.');
await browser.close();
