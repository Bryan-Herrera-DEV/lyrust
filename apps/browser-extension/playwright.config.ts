import { defineConfig } from '@playwright/test';

// Smoke tests load the built Chrome extension (`pnpm build:chrome` first)
// into Playwright's Chromium. Branded Chrome no longer accepts
// --load-extension, so the bundled Chromium is required.
export default defineConfig({
  testDir: './e2e',
  timeout: 30_000,
  retries: 0,
  reporter: [['list']],
  use: { trace: 'retain-on-failure' },
});
