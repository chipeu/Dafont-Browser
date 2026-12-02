import { chromium, expect } from '@playwright/test';
const browser = await chromium.connectOverCDP('http://127.0.0.1:9227');
const pages = browser.contexts().flatMap(c => c.pages());
const site = pages.find(p => p.url().startsWith('https://www.dafont.com'));
const shell = pages.find(p => p.url().includes('1420'));
if (!site || !shell) throw new Error('Run the desktop debug build first');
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
await browser.close();
