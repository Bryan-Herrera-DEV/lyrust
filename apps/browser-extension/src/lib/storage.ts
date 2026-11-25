/**
 * Typed access to extension storage.
 *
 * - `storage.local`: durable data (settings, refresh token, user lyrics).
 * - `storage.session`: volatile data (access token, last state). Cleared when
 *   the browser restarts.
 *
 * Credentials are only read and written by the background script. The
 * extension has no content scripts, so no web page context can reach them.
 */
import { browser } from 'wxt/browser';
import { isStoredLyrics, type StoredLyrics } from './protocol';
import { DEFAULT_SETTINGS, normalizeSettings, SETTINGS_KEY, type Settings } from './settings';

const LYRICS_PREFIX = 'lyrics:';
const REFRESH_KEY = 'auth.spotify.refresh';
const ACCESS_KEY = 'auth.spotify.access';

export interface StoredAccessToken {
  accessToken: string;
  expiresAt: number;
}

export async function loadSettings(): Promise<Settings> {
  try {
    const result = await browser.storage.local.get(SETTINGS_KEY);
    return normalizeSettings(result[SETTINGS_KEY]);
  } catch {
    return structuredClone(DEFAULT_SETTINGS);
  }
}

export async function saveSettings(settings: Settings): Promise<void> {
  await browser.storage.local.set({ [SETTINGS_KEY]: normalizeSettings(settings) });
}

export function onSettingsChanged(listener: (settings: Settings) => void): () => void {
  const handler = (changes: Record<string, { newValue?: unknown }>, area: string): void => {
    const change = changes[SETTINGS_KEY];
    if (area === 'local' && change !== undefined) listener(normalizeSettings(change.newValue));
  };
  browser.storage.onChanged.addListener(handler);
  return () => browser.storage.onChanged.removeListener(handler);
}

export async function loadLyrics(trackKey: string): Promise<StoredLyrics | null> {
  const key = LYRICS_PREFIX + trackKey;
  const result = await browser.storage.local.get(key);
  const value = result[key];
  return isStoredLyrics(value) ? value : null;
}

export async function saveLyrics(trackKey: string, lyrics: StoredLyrics): Promise<void> {
  await browser.storage.local.set({ [LYRICS_PREFIX + trackKey]: lyrics });
}

export async function deleteLyrics(trackKey: string): Promise<void> {
  await browser.storage.local.remove(LYRICS_PREFIX + trackKey);
}

export async function loadRefreshToken(): Promise<string | null> {
  const result = await browser.storage.local.get(REFRESH_KEY);
  const value = result[REFRESH_KEY];
  return typeof value === 'string' && value.length > 0 ? value : null;
}

export async function saveRefreshToken(token: string): Promise<void> {
  await browser.storage.local.set({ [REFRESH_KEY]: token });
}

export async function loadAccessToken(): Promise<StoredAccessToken | null> {
  const result = await browser.storage.session.get(ACCESS_KEY);
  const value: unknown = result[ACCESS_KEY];
  if (typeof value !== 'object' || value === null) return null;
  const v = value as Record<string, unknown>;
  return typeof v['accessToken'] === 'string' && typeof v['expiresAt'] === 'number'
    ? { accessToken: v['accessToken'], expiresAt: v['expiresAt'] }
    : null;
}

export async function saveAccessToken(token: StoredAccessToken): Promise<void> {
  await browser.storage.session.set({ [ACCESS_KEY]: token });
}

export async function clearCredentials(): Promise<void> {
  await Promise.all([browser.storage.local.remove(REFRESH_KEY), browser.storage.session.remove(ACCESS_KEY)]);
}

/** Removes everything Lyrust stored: settings, lyrics, credentials, caches. */
export async function deleteAllData(): Promise<void> {
  await Promise.all([browser.storage.local.clear(), browser.storage.session.clear()]);
}
