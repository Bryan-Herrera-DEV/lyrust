import { chromium, expect, test, type BrowserContext } from '@playwright/test';
import { resolve } from 'node:path';

const EXTENSION_DIR = resolve(import.meta.dirname, '..', '.output', 'chrome-mv3');
// Syntactically valid test value; not a real Spotify app.
const TEST_CLIENT_ID = 'abcdefabcdefabcdefabcdefabcdefab';

let context: BrowserContext;
let extensionId: string;

test.beforeAll(async () => {
  context = await chromium.launchPersistentContext('', {
    channel: 'chromium',
    args: [`--disable-extensions-except=${EXTENSION_DIR}`, `--load-extension=${EXTENSION_DIR}`],
  });
  const worker = context.serviceWorkers()[0] ?? (await context.waitForEvent('serviceworker'));
  extensionId = new URL(worker.url()).host;
});

test.afterAll(async () => {
  await context.close();
});

test('service worker starts as a module worker', async () => {
  const worker = context.serviceWorkers()[0];
  expect(worker?.url()).toBe(`chrome-extension://${extensionId}/background.js`);
});

test('lyrics window loads the WASM core under the extension CSP', async () => {
  const page = await context.newPage();
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await page.goto(`chrome-extension://${extensionId}/lyrics.html`);
  // Rendered only after the WASM engine initialized and the background answered.
  await expect(page.getByText("Add your Spotify app's client ID to get started.")).toBeVisible();
  await expect(page.getByText('The lyrics engine failed to start')).toHaveCount(0);
  expect(errors).toEqual([]);
  await page.close();
});

test('options page shows the redirect URI and saves a client ID', async () => {
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/options.html`);
  await expect(page.getByLabel('Redirect URI for this browser')).toHaveValue(`https://${extensionId}.chromiumapp.org/spotify`);

  await page.getByLabel('Client ID').fill('not-valid');
  await expect(page.getByText('A Spotify client ID is 32 hexadecimal characters.')).toBeVisible();

  await page.getByLabel('Client ID').fill(TEST_CLIENT_ID);
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Client ID saved.')).toBeVisible();
  // The background re-evaluates the configuration: ready to connect.
  await expect(page.getByText('disconnected', { exact: true })).toBeVisible();
  await page.close();
});

test('popup reflects the connection state', async () => {
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/popup.html`);
  await expect(page.getByText('Spotify is not connected.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Connect Spotify' })).toBeEnabled();
  await page.close();
});

test('rejects malformed messages from extension pages', async () => {
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/popup.html`);
  const response = await page.evaluate(() => chrome.runtime.sendMessage({ v: 1, id: 'x', type: 'format-disk' }));
  expect(response).toEqual({ v: 1, id: 'x', ok: false, error: { code: 'BAD_REQUEST', message: 'Malformed or unsupported request.' } });
  await page.close();
});

test('delete all data resets the configuration', async () => {
  const page = await context.newPage();
  await page.goto(`chrome-extension://${extensionId}/options.html`);
  page.once('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'Delete all data' }).click();
  await expect(page.getByText('All data deleted.')).toBeVisible();
  await expect(page.getByLabel('Client ID')).toHaveValue('');
  await expect(page.getByText('unconfigured', { exact: true })).toBeVisible();
  await page.close();
});
