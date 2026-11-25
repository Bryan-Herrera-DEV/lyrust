import { describe, expect, it } from 'vitest';
import { DEFAULT_SETTINGS, normalizeSettings } from './settings';

describe('settings', () => {
  it('returns defaults for missing or corrupted storage', () => {
    for (const stored of [undefined, null, 'garbage', 42, [], { version: 99 }]) {
      expect(normalizeSettings(stored)).toEqual(DEFAULT_SETTINGS);
    }
  });

  it('keeps valid values', () => {
    const stored = {
      version: 1,
      spotifyClientId: 'abcdefabcdefabcdefabcdefabcdefab',
      offsetMs: -250,
      appearance: { theme: 'light', fontFamily: 'serif', fontSizePx: 40, align: 'right', motion: 'reduce', showContext: false },
    };
    expect(normalizeSettings(stored)).toEqual(stored);
  });

  it('repairs invalid fields individually', () => {
    const result = normalizeSettings({
      spotifyClientId: 'not-a-client-id',
      offsetMs: 1e9,
      appearance: { theme: 'neon', fontSizePx: 4, align: 'center', showContext: 'yes' },
    });
    expect(result.spotifyClientId).toBe('');
    expect(result.offsetMs).toBe(10_000);
    expect(result.appearance.theme).toBe('system');
    expect(result.appearance.fontSizePx).toBe(16);
    expect(result.appearance.align).toBe('center');
    expect(result.appearance.showContext).toBe(true);
  });

  it('never returns the default object by reference', () => {
    const a = normalizeSettings(undefined);
    a.appearance.fontSizePx = 99;
    expect(DEFAULT_SETTINGS.appearance.fontSizePx).toBe(32);
  });
});
