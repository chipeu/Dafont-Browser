import { defineConfig } from '@playwright/test';
export default defineConfig({ testDir: './tests', timeout: 30_000, use: { baseURL: 'http://127.0.0.1:1420', browserName: 'chromium', channel: 'msedge', viewport: { width: 1280, height: 800 } }, webServer: { command: 'npm run dev', url: 'http://127.0.0.1:1420', reuseExistingServer: true } });
