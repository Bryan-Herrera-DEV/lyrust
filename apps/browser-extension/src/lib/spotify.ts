/**
 * Spotify Web API adapter: authorization URLs, token responses and the
 * currently-playing endpoint. Pure functions only; I/O lives in the
 * background session (`background/session.ts`).
 *
 * Compliance boundaries: docs/compliance/spotify.md and ADR-0009.
 * Only documented endpoints, minimum read-only scopes, no playback control.
 */

export const SPOTIFY_AUTHORIZE_URL = 'https://accounts.spotify.com/authorize';
export const SPOTIFY_TOKEN_URL = 'https://accounts.spotify.com/api/token';
export const SPOTIFY_CURRENTLY_PLAYING_URL =
  'https://api.spotify.com/v1/me/player/currently-playing?additional_types=track';

/** Read-only scope needed for `GET /v1/me/player/currently-playing`. */
export const SPOTIFY_SCOPES = ['user-read-currently-playing'] as const;

/** Spotify client IDs are 32 lowercase hexadecimal characters. */
export function isValidClientId(value: string): boolean {
  return /^[0-9a-f]{32}$/.test(value);
}

export interface AuthorizeParams {
  clientId: string;
  redirectUri: string;
  codeChallenge: string;
  state: string;
}

export function buildAuthorizeUrl(params: AuthorizeParams): string {
  const url = new URL(SPOTIFY_AUTHORIZE_URL);
  url.search = new URLSearchParams({
    response_type: 'code',
    client_id: params.clientId,
    scope: SPOTIFY_SCOPES.join(' '),
    redirect_uri: params.redirectUri,
    code_challenge_method: 'S256',
    code_challenge: params.codeChallenge,
    state: params.state,
  }).toString();
  return url.toString();
}

export type CallbackResult =
  | { ok: true; code: string }
  | { ok: false; code: 'STATE_MISMATCH' | 'ACCESS_DENIED' | 'AUTH_ERROR' | 'BAD_CALLBACK'; message: string };

/** Validates the redirect URL returned by `identity.launchWebAuthFlow`. */
export function parseCallback(callbackUrl: string, redirectUri: string, expectedState: string, equals: (a: string, b: string) => boolean): CallbackResult {
  let url: URL;
  try {
    url = new URL(callbackUrl);
  } catch {
    return { ok: false, code: 'BAD_CALLBACK', message: 'The authorization callback URL is invalid.' };
  }
  const expected = new URL(redirectUri);
  if (url.origin !== expected.origin || url.pathname !== expected.pathname) {
    return { ok: false, code: 'BAD_CALLBACK', message: 'The callback did not return to the registered redirect URI.' };
  }
  const state = url.searchParams.get('state');
  if (state === null || !equals(state, expectedState)) {
    return { ok: false, code: 'STATE_MISMATCH', message: 'The authorization state did not match; the attempt was discarded.' };
  }
  const error = url.searchParams.get('error');
  if (error !== null) {
    return error === 'access_denied'
      ? { ok: false, code: 'ACCESS_DENIED', message: 'Spotify access was not granted.' }
      : { ok: false, code: 'AUTH_ERROR', message: `Spotify returned an authorization error (${error.slice(0, 64)}).` };
  }
  const code = url.searchParams.get('code');
  if (code === null || code.length === 0 || code.length > 2048) {
    return { ok: false, code: 'BAD_CALLBACK', message: 'The callback did not contain an authorization code.' };
  }
  return { ok: true, code };
}

export function authorizationCodeBody(code: string, redirectUri: string, clientId: string, verifier: string): URLSearchParams {
  return new URLSearchParams({
    grant_type: 'authorization_code',
    code,
    redirect_uri: redirectUri,
    client_id: clientId,
    code_verifier: verifier,
  });
}

export function refreshBody(refreshToken: string, clientId: string): URLSearchParams {
  return new URLSearchParams({ grant_type: 'refresh_token', refresh_token: refreshToken, client_id: clientId });
}

export interface TokenSet {
  accessToken: string;
  /** Epoch milliseconds. */
  expiresAt: number;
  refreshToken: string | null;
  scope: string;
}

/**
 * Parses a token endpoint response. `now` is epoch milliseconds. A 60 s
 * safety margin is subtracted from the expiry.
 */
export function parseTokenResponse(json: unknown, now: number): TokenSet | null {
  if (typeof json !== 'object' || json === null) return null;
  const r = json as Record<string, unknown>;
  const accessToken = r['access_token'];
  const tokenType = r['token_type'];
  const expiresIn = r['expires_in'];
  const refreshToken = r['refresh_token'];
  const scope = r['scope'];
  if (typeof accessToken !== 'string' || accessToken.length === 0) return null;
  if (typeof tokenType !== 'string' || tokenType.toLowerCase() !== 'bearer') return null;
  if (typeof expiresIn !== 'number' || !Number.isFinite(expiresIn) || expiresIn <= 0) return null;
  if (refreshToken !== undefined && typeof refreshToken !== 'string') return null;
  return {
    accessToken,
    expiresAt: now + Math.max(0, expiresIn - 60) * 1000,
    refreshToken: typeof refreshToken === 'string' && refreshToken.length > 0 ? refreshToken : null,
    scope: typeof scope === 'string' ? scope : '',
  };
}

export interface CurrentTrack {
  trackKey: string;
  title: string;
  artists: string[];
  album: string | null;
  url: string | null;
  durationMs: number | null;
  positionMs: number;
  isPlaying: boolean;
}

export type CurrentlyPlaying = { kind: 'nothing' } | { kind: 'track'; track: CurrentTrack };

function str(value: unknown, max = 512): string | null {
  return typeof value === 'string' ? value.slice(0, max) : null;
}

function nonNegative(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0 ? value : null;
}

/**
 * Maps a `GET /v1/me/player/currently-playing` response to the internal
 * model. Status 204 (or a non-track item) means nothing to synchronize.
 * Returns `null` for malformed payloads.
 */
export function parseCurrentlyPlaying(status: number, json: unknown): CurrentlyPlaying | null {
  if (status === 204) return { kind: 'nothing' };
  if (typeof json !== 'object' || json === null) return null;
  const body = json as Record<string, unknown>;
  const item = body['item'];
  if (item === null || item === undefined || body['currently_playing_type'] !== 'track') {
    return { kind: 'nothing' };
  }
  if (typeof item !== 'object') return null;
  const t = item as Record<string, unknown>;
  const uri = str(t['uri'], 1024);
  const title = str(t['name']);
  const positionMs = nonNegative(body['progress_ms']);
  if (uri === null || title === null || positionMs === null || typeof body['is_playing'] !== 'boolean') {
    return null;
  }
  if (new TextEncoder().encode(uri).length > 256) return { kind: 'nothing' };
  const artists = Array.isArray(t['artists'])
    ? t['artists']
        .map((a: unknown) => (typeof a === 'object' && a !== null ? str((a as Record<string, unknown>)['name']) : null))
        .filter((a): a is string => a !== null)
    : [];
  const album = t['album'];
  const externalUrls = t['external_urls'];
  const url = typeof externalUrls === 'object' && externalUrls !== null ? str((externalUrls as Record<string, unknown>)['spotify'], 2048) : null;
  return {
    kind: 'track',
    track: {
      trackKey: uri,
      title,
      artists,
      album: typeof album === 'object' && album !== null ? str((album as Record<string, unknown>)['name']) : null,
      url: url !== null && url.startsWith('https://open.spotify.com/') ? url : null,
      durationMs: nonNegative(t['duration_ms']),
      positionMs,
      isPlaying: body['is_playing'],
    },
  };
}

/** Parses `Retry-After` (seconds) into milliseconds, bounded to [1 s, 10 min]. */
export function retryAfterMs(header: string | null, fallbackMs = 5000): number {
  if (header !== null && /^\d+$/.test(header.trim())) {
    return Math.min(600_000, Math.max(1000, Number(header.trim()) * 1000));
  }
  return fallbackMs;
}

/** Exponential backoff with full jitter, capped. `random` is injectable for tests. */
export function backoffMs(attempt: number, random: () => number = Math.random): number {
  const ceiling = Math.min(60_000, 1000 * 2 ** Math.min(attempt, 6));
  return Math.round(1000 + random() * (ceiling - 1000));
}

/** Poll cadence: provider refresh is decoupled from rendering (ADR-0008). */
export function pollIntervalMs(state: CurrentlyPlaying): number {
  if (state.kind === 'nothing') return 8000;
  return state.track.isPlaying ? 2000 : 5000;
}
