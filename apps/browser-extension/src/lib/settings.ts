/**
 * Persistent user settings: versioned schema with field-level validation.
 * Corrupted or unknown values fall back to defaults instead of failing.
 */

export const SETTINGS_KEY = 'settings';
export const SETTINGS_VERSION = 1;

export type Theme = 'system' | 'dark' | 'light';
export type Alignment = 'left' | 'center' | 'right';
export type FontFamily = 'sans' | 'serif' | 'mono';
export type MotionPreference = 'system' | 'reduce' | 'full';

export interface Appearance {
  theme: Theme;
  fontFamily: FontFamily;
  /** Current-line font size in CSS pixels. */
  fontSizePx: number;
  align: Alignment;
  motion: MotionPreference;
  showContext: boolean;
}

export interface Settings {
  version: typeof SETTINGS_VERSION;
  /** User-provided Spotify app client ID (overrides the build-time default). */
  spotifyClientId: string;
  /** Global sync offset in ms; positive shows lyrics earlier. */
  offsetMs: number;
  appearance: Appearance;
}

export const FONT_SIZE_RANGE = { min: 16, max: 72 } as const;
export const OFFSET_RANGE = { min: -10_000, max: 10_000 } as const;

export const DEFAULT_SETTINGS: Settings = {
  version: SETTINGS_VERSION,
  spotifyClientId: '',
  offsetMs: 0,
  appearance: {
    theme: 'system',
    fontFamily: 'sans',
    fontSizePx: 32,
    align: 'center',
    motion: 'system',
    showContext: true,
  },
};

function pick<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value) ? (value as T) : fallback;
}

function clampNumber(value: unknown, min: number, max: number, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : fallback;
}

function record(value: unknown): Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : {};
}

/**
 * Normalizes any stored value into valid settings. Unknown versions and
 * corrupted fields are replaced by defaults, field by field.
 */
export function normalizeSettings(stored: unknown): Settings {
  const raw = record(stored);
  const appearance = record(raw['appearance']);
  const d = DEFAULT_SETTINGS.appearance;
  const clientId = raw['spotifyClientId'];
  return {
    version: SETTINGS_VERSION,
    spotifyClientId: typeof clientId === 'string' && /^[0-9a-f]{32}$/.test(clientId) ? clientId : '',
    offsetMs: Math.round(clampNumber(raw['offsetMs'], OFFSET_RANGE.min, OFFSET_RANGE.max, 0)),
    appearance: {
      theme: pick(appearance['theme'], ['system', 'dark', 'light'], d.theme),
      fontFamily: pick(appearance['fontFamily'], ['sans', 'serif', 'mono'], d.fontFamily),
      fontSizePx: Math.round(clampNumber(appearance['fontSizePx'], FONT_SIZE_RANGE.min, FONT_SIZE_RANGE.max, d.fontSizePx)),
      align: pick(appearance['align'], ['left', 'center', 'right'], d.align),
      motion: pick(appearance['motion'], ['system', 'reduce', 'full'], d.motion),
      showContext: typeof appearance['showContext'] === 'boolean' ? appearance['showContext'] : d.showContext,
    },
  };
}
