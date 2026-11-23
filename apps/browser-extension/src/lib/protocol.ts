/**
 * Versioned message protocol between extension pages and the background.
 *
 * Every message carries `v` (protocol version). Requests carry an `id` and
 * receive a response with the same `id`. All inbound data is validated with
 * the guards below before use; nothing crosses a boundary unchecked.
 */

export const PROTOCOL_VERSION = 1;
export const STATE_PORT_NAME = 'lyrust/state/v1';

/** Maximum accepted LRC payload (matches the Rust parser limit). */
export const MAX_LRC_BYTES = 512 * 1024;

export type ConnectionStatus =
  | 'unconfigured'
  | 'disconnected'
  | 'connecting'
  | 'connected'
  | 'error';

export interface ErrorInfo {
  code: string;
  message: string;
}

export interface PlaybackInfo {
  provider: 'spotify';
  /** Provider-scoped key used for lyrics storage and the WASM engine. */
  trackKey: string;
  title: string;
  artists: string[];
  album: string | null;
  url: string | null;
  durationMs: number | null;
  positionMs: number;
  isPlaying: boolean;
  /** Milliseconds between the sample and the moment the message was sent. */
  sampledAgoMs: number;
}

export interface ExtensionState {
  connection: ConnectionStatus;
  error: ErrorInfo | null;
  playback: PlaybackInfo | null;
}

export type StateMessage = { v: 1; kind: 'state'; state: ExtensionState };
export type LyricsChangedMessage = { v: 1; kind: 'lyrics-changed'; trackKey: string };
export type PortMessage = StateMessage | LyricsChangedMessage;

export interface StoredLyrics {
  lrc: string;
  fileName: string;
  savedAt: number;
}

export type Request =
  | { v: 1; id: string; type: 'connect' }
  | { v: 1; id: string; type: 'disconnect' }
  | { v: 1; id: string; type: 'get-state' }
  | { v: 1; id: string; type: 'get-lyrics'; trackKey: string }
  | { v: 1; id: string; type: 'set-lyrics'; trackKey: string; lrc: string; fileName: string }
  | { v: 1; id: string; type: 'clear-lyrics'; trackKey: string }
  | { v: 1; id: string; type: 'open-lyrics-window' }
  | { v: 1; id: string; type: 'delete-all-data' };

export type RequestType = Request['type'];

export type Response<T = unknown> =
  | { v: 1; id: string; ok: true; data: T }
  | { v: 1; id: string; ok: false; error: ErrorInfo };

const REQUEST_TYPES: ReadonlySet<string> = new Set<RequestType>([
  'connect',
  'disconnect',
  'get-state',
  'get-lyrics',
  'set-lyrics',
  'clear-lyrics',
  'open-lyrics-window',
  'delete-all-data',
]);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function isNonEmptyString(value: unknown, maxLength: number): value is string {
  return typeof value === 'string' && value.length > 0 && value.length <= maxLength;
}

/** Track keys follow the domain `TrackId` grammar: ≤ 256 bytes, no control characters. */
export function isTrackKey(value: unknown): value is string {
  if (!isNonEmptyString(value, 256)) return false;
  if (new TextEncoder().encode(value).length > 256) return false;
  // eslint-disable-next-line no-control-regex
  return !/[\u0000-\u001f\u007f-\u009f]/.test(value) && value.trim() === value;
}

/** Validates an inbound request. Returns `null` for anything malformed. */
export function parseRequest(value: unknown): Request | null {
  if (!isRecord(value) || value['v'] !== PROTOCOL_VERSION) return null;
  const id = value['id'];
  const type = value['type'];
  if (!isNonEmptyString(id, 64) || typeof type !== 'string' || !REQUEST_TYPES.has(type)) {
    return null;
  }
  switch (type) {
    case 'get-lyrics':
    case 'clear-lyrics': {
      const trackKey = value['trackKey'];
      return isTrackKey(trackKey) ? { v: 1, id, type, trackKey } : null;
    }
    case 'set-lyrics': {
      const { trackKey, lrc, fileName } = value as Record<string, unknown>;
      if (!isTrackKey(trackKey) || typeof lrc !== 'string' || !isNonEmptyString(fileName, 255)) {
        return null;
      }
      if (new TextEncoder().encode(lrc).length > MAX_LRC_BYTES) return null;
      return { v: 1, id, type, trackKey, lrc, fileName };
    }
    case 'connect':
    case 'disconnect':
    case 'get-state':
    case 'open-lyrics-window':
    case 'delete-all-data':
      return { v: 1, id, type };
    default:
      return null;
  }
}

function isPlaybackInfo(value: unknown): value is PlaybackInfo {
  if (!isRecord(value)) return false;
  const v = value;
  return (
    v['provider'] === 'spotify' &&
    isTrackKey(v['trackKey']) &&
    typeof v['title'] === 'string' &&
    Array.isArray(v['artists']) &&
    v['artists'].every((a) => typeof a === 'string') &&
    (v['album'] === null || typeof v['album'] === 'string') &&
    (v['url'] === null || typeof v['url'] === 'string') &&
    (v['durationMs'] === null || isFiniteNonNegative(v['durationMs'])) &&
    isFiniteNonNegative(v['positionMs']) &&
    typeof v['isPlaying'] === 'boolean' &&
    isFiniteNonNegative(v['sampledAgoMs'])
  );
}

function isFiniteNonNegative(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0;
}

const STATUSES: ReadonlySet<string> = new Set<ConnectionStatus>([
  'unconfigured',
  'disconnected',
  'connecting',
  'connected',
  'error',
]);

function isErrorInfo(value: unknown): value is ErrorInfo {
  return isRecord(value) && typeof value['code'] === 'string' && typeof value['message'] === 'string';
}

export function isExtensionState(value: unknown): value is ExtensionState {
  return (
    isRecord(value) &&
    typeof value['connection'] === 'string' &&
    STATUSES.has(value['connection']) &&
    (value['error'] === null || isErrorInfo(value['error'])) &&
    (value['playback'] === null || isPlaybackInfo(value['playback']))
  );
}

/** Validates a message received on the state port. */
export function parsePortMessage(value: unknown): PortMessage | null {
  if (!isRecord(value) || value['v'] !== PROTOCOL_VERSION) return null;
  if (value['kind'] === 'state' && isExtensionState(value['state'])) {
    return { v: 1, kind: 'state', state: value['state'] };
  }
  if (value['kind'] === 'lyrics-changed' && isTrackKey(value['trackKey'])) {
    return { v: 1, kind: 'lyrics-changed', trackKey: value['trackKey'] };
  }
  return null;
}

/** Validates a response to a request with the given id. */
export function parseResponse(value: unknown, id: string): Response | null {
  if (!isRecord(value) || value['v'] !== PROTOCOL_VERSION || value['id'] !== id) return null;
  if (value['ok'] === true) return { v: 1, id, ok: true, data: value['data'] };
  if (value['ok'] === false && isErrorInfo(value['error'])) {
    return { v: 1, id, ok: false, error: value['error'] };
  }
  return null;
}

export function isStoredLyrics(value: unknown): value is StoredLyrics {
  return (
    isRecord(value) &&
    typeof value['lrc'] === 'string' &&
    typeof value['fileName'] === 'string' &&
    typeof value['savedAt'] === 'number'
  );
}

export function ok<T>(id: string, data: T): Response<T> {
  return { v: 1, id, ok: true, data };
}

export function fail(id: string, code: string, message: string): Response<never> {
  return { v: 1, id, ok: false, error: { code, message } };
}
