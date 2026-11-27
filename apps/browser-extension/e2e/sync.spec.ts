/**
 * End-to-end synchronization through the real extension: background poller →
 * versioned port → WASM engine → rendered line. Spotify is replaced by a
 * Playwright route mock (synthetic data, original lyrics); no network access
 * or real account is used.
 */
import { chromium, expect, test, type BrowserContext, type Worker } from '@playwright/test';
import { resolve } from 'node:path';

const EXTENSION_DIR = resolve(import.meta.dirname, '..', '.output', 'chrome-mv3');
const TRACK_URI = 'spotify:track:0000000000000000000042';
const LRC = [
  '[ti:Lyrust Test Song]',
  '[00:00.00]First line of the test song',
  '[00:05.00]Second line, still original',
  '[00:10.00]Third line arrives on time',
  '[00:15.00]Fourth and final line',
].join('\n');

let context: BrowserContext;
let worker: Worker;
let extensionId: string;
let playback = { progressMs: 0, isPlaying: false, startedAt: Date.now() };

test.beforeAll(async () => {
  context = await chromium.launchPersistentContext('', {
    channel: 'chromium',
    args: [`--disable-extensions-except=${EXTENSION_DIR}`, `--load-extension=${EXTENSION_DIR}`],
  });
  await context.route('https://api.spotify.com/v1/me/player/currently-playing**', async (route) => {
    const elapsed = playback.isPlaying ? Date.now() - playback.startedAt : 0;
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        progress_ms: playback.progressMs + elapsed,
        is_playing: playback.isPlaying,
        currently_playing_type: 'track',
        item: {
          uri: TRACK_URI,
          name: 'Lyrust Test Song',
          duration_ms: 20_000,
          artists: [{ name: 'Test Artist' }],
          album: { name: 'Test Album' },
          external_urls: { spotify: 'https://open.spotify.com/track/0000000000000000000042' },
        },
      }),
    });
  });
  worker = context.serviceWorkers()[0] ?? (await context.waitForEvent('serviceworker'));
  extensionId = new URL(worker.url()).host;

  // Seed a connected session and user-supplied lyrics (test values only).
  await worker.evaluate(
    async ({ trackUri, lrc }) => {
      await chrome.storage.local.set({
        settings: { version: 1, spotifyClientId: 'abcdefabcdefabcdefabcdefabcdefab', offsetMs: 0, appearance: {} },
        'auth.spotify.refresh': 'test-refresh-token',
        [`lyrics:${trackUri}`]: { lrc, fileName: 'test.lrc', savedAt: Date.now() },
      });
      await chrome.storage.session.set({
        'auth.spotify.access': { accessToken: 'test-access-token', expiresAt: Date.now() + 3_600_000 },
      });
    },
    { trackUri: TRACK_URI, lrc: LRC },
  );
});

test.afterAll(async () => {
  await context.close();
});

const current = (page: import('@playwright/test').Page) => page.locator('[aria-live="polite"]');

test('shows the line for the paused position', async () => {
  playback = { progressMs: 9_500, isPlaying: false, startedAt: Date.now() };
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/lyrics.html`);
  await expect(page.getByText('Lyrust Test Song', { exact: true })).toBeVisible();
  await expect(current(page)).toHaveText('Second line, still original');
  await expect(page.getByText('Paused')).toBeVisible();
  const shots = process.env['LYRUST_SCREENSHOT_DIR'];
  if (shots !== undefined) {
    await page.setViewportSize({ width: 520, height: 300 });
    await page.screenshot({ path: resolve(shots, 'lyrics-window.png') });
  }
  await page.close();
});

test('positive offset shows lyrics earlier; reset restores', async () => {
  playback = { progressMs: 9_500, isPlaying: false, startedAt: Date.now() };
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/lyrics.html`);
  await expect(current(page)).toHaveText('Second line, still original');
  for (let i = 0; i < 6; i += 1) await page.keyboard.press(']');
  await expect(page.getByText('+0.6 s')).toBeVisible();
  await expect(current(page)).toHaveText('Third line arrives on time');
  await page.keyboard.press('0');
  await expect(current(page)).toHaveText('Second line, still original');
  await page.close();
});

test('advances lines while playing', async () => {
  playback = { progressMs: 4_200, isPlaying: true, startedAt: Date.now() };
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/lyrics.html`);
  await expect(current(page)).toHaveText('First line of the test song');
  // 0.8 s later the estimate crosses 00:05.00 without waiting for a new poll.
  await expect(current(page)).toHaveText('Second line, still original', { timeout: 3_000 });
  await page.close();
});
