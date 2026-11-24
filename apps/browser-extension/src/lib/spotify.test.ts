import { describe, expect, it } from 'vitest';
import { safeEqual } from './pkce';
import {
  backoffMs,
  buildAuthorizeUrl,
  isValidClientId,
  parseCallback,
  parseCurrentlyPlaying,
  parseTokenResponse,
  pollIntervalMs,
  retryAfterMs,
} from './spotify';

const REDIRECT = 'https://abcdefghijklmnop.chromiumapp.org/spotify';
const CLIENT_ID = 'abcdefabcdefabcdefabcdefabcdefab';

// Synthetic fixture modeled on the documented response shape (no real user data).
const PLAYING = {
  timestamp: 1_764_000_000_000,
  progress_ms: 42_500,
  is_playing: true,
  currently_playing_type: 'track',
  item: {
    uri: 'spotify:track:0000000000000000000001',
    name: 'Original Test Song',
    duration_ms: 180_000,
    artists: [{ name: 'Test Artist' }, { name: 'Second Artist' }],
    album: { name: 'Test Album' },
    external_urls: { spotify: 'https://open.spotify.com/track/0000000000000000000001' },
  },
};

describe('authorization', () => {
  it('builds an authorize URL with PKCE S256 and the minimum scope', () => {
    const url = new URL(buildAuthorizeUrl({ clientId: CLIENT_ID, redirectUri: REDIRECT, codeChallenge: 'challenge', state: 'state123' }));
    expect(url.origin + url.pathname).toBe('https://accounts.spotify.com/authorize');
    expect(Object.fromEntries(url.searchParams)).toEqual({
      response_type: 'code',
      client_id: CLIENT_ID,
      scope: 'user-read-currently-playing',
      redirect_uri: REDIRECT,
      code_challenge_method: 'S256',
      code_challenge: 'challenge',
      state: 'state123',
    });
  });

  it('validates client IDs', () => {
    expect(isValidClientId(CLIENT_ID)).toBe(true);
    expect(isValidClientId(CLIENT_ID.toUpperCase())).toBe(false);
    expect(isValidClientId('short')).toBe(false);
  });

  it('accepts a callback with matching state', () => {
    expect(parseCallback(`${REDIRECT}?code=abc&state=s1`, REDIRECT, 's1', safeEqual)).toEqual({ ok: true, code: 'abc' });
  });

  it('rejects state mismatches before reading the code', () => {
    const result = parseCallback(`${REDIRECT}?code=abc&state=evil`, REDIRECT, 's1', safeEqual);
    expect(result).toMatchObject({ ok: false, code: 'STATE_MISMATCH' });
  });

  it('rejects callbacks to another origin or path', () => {
    expect(parseCallback(`https://evil.example/spotify?code=abc&state=s1`, REDIRECT, 's1', safeEqual)).toMatchObject({ ok: false, code: 'BAD_CALLBACK' });
    expect(parseCallback(`${REDIRECT}/x?code=abc&state=s1`, REDIRECT, 's1', safeEqual)).toMatchObject({ ok: false, code: 'BAD_CALLBACK' });
  });

  it('maps denial and missing codes', () => {
    expect(parseCallback(`${REDIRECT}?error=access_denied&state=s1`, REDIRECT, 's1', safeEqual)).toMatchObject({ ok: false, code: 'ACCESS_DENIED' });
    expect(parseCallback(`${REDIRECT}?state=s1`, REDIRECT, 's1', safeEqual)).toMatchObject({ ok: false, code: 'BAD_CALLBACK' });
    expect(parseCallback('not a url', REDIRECT, 's1', safeEqual)).toMatchObject({ ok: false, code: 'BAD_CALLBACK' });
  });
});

describe('token responses', () => {
  it('parses a token set with a safety margin on expiry', () => {
    const tokens = parseTokenResponse(
      { access_token: 'a', token_type: 'Bearer', expires_in: 3600, refresh_token: 'r', scope: 'user-read-currently-playing' },
      1000,
    );
    expect(tokens).toEqual({ accessToken: 'a', expiresAt: 1000 + 3540_000, refreshToken: 'r', scope: 'user-read-currently-playing' });
  });

  it('accepts refresh responses without a new refresh token', () => {
    expect(parseTokenResponse({ access_token: 'a', token_type: 'bearer', expires_in: 3600 }, 0)?.refreshToken).toBeNull();
  });

  it('rejects malformed responses', () => {
    for (const bad of [null, {}, { access_token: '', token_type: 'Bearer', expires_in: 1 }, { access_token: 'a', token_type: 'mac', expires_in: 1 }, { access_token: 'a', token_type: 'Bearer', expires_in: -5 }, { access_token: 'a', token_type: 'Bearer', expires_in: 1, refresh_token: 5 }]) {
      expect(parseTokenResponse(bad, 0)).toBeNull();
    }
  });
});

describe('currently playing', () => {
  it('treats 204 as nothing playing', () => {
    expect(parseCurrentlyPlaying(204, null)).toEqual({ kind: 'nothing' });
  });

  it('maps a playing track', () => {
    expect(parseCurrentlyPlaying(200, PLAYING)).toEqual({
      kind: 'track',
      track: {
        trackKey: 'spotify:track:0000000000000000000001',
        title: 'Original Test Song',
        artists: ['Test Artist', 'Second Artist'],
        album: 'Test Album',
        url: 'https://open.spotify.com/track/0000000000000000000001',
        durationMs: 180_000,
        positionMs: 42_500,
        isPlaying: true,
      },
    });
  });

  it('ignores episodes, ads and missing items', () => {
    expect(parseCurrentlyPlaying(200, { ...PLAYING, currently_playing_type: 'ad', item: null })).toEqual({ kind: 'nothing' });
    expect(parseCurrentlyPlaying(200, { ...PLAYING, currently_playing_type: 'episode' })).toEqual({ kind: 'nothing' });
  });

  it('rejects malformed payloads', () => {
    expect(parseCurrentlyPlaying(200, 'nope')).toBeNull();
    expect(parseCurrentlyPlaying(200, { ...PLAYING, progress_ms: -1 })).toBeNull();
    expect(parseCurrentlyPlaying(200, { ...PLAYING, is_playing: 'yes' })).toBeNull();
  });

  it('drops non-Spotify external links', () => {
    const evil = { ...PLAYING, item: { ...PLAYING.item, external_urls: { spotify: 'https://evil.example/' } } };
    const result = parseCurrentlyPlaying(200, evil);
    expect(result?.kind === 'track' ? result.track.url : 'x').toBeNull();
  });
});

describe('rate limiting and cadence', () => {
  it('honors Retry-After within bounds', () => {
    expect(retryAfterMs('3')).toBe(3000);
    expect(retryAfterMs('0')).toBe(1000);
    expect(retryAfterMs('99999')).toBe(600_000);
    expect(retryAfterMs(null, 4000)).toBe(4000);
    expect(retryAfterMs('Wed, 21 Oct 2015 07:28:00 GMT', 4000)).toBe(4000);
  });

  it('backs off exponentially with a cap', () => {
    expect(backoffMs(1, () => 0)).toBe(1000);
    expect(backoffMs(1, () => 1)).toBe(2000);
    expect(backoffMs(20, () => 1)).toBe(60_000);
  });

  it('polls faster while playing than while paused or idle', () => {
    const playing = parseCurrentlyPlaying(200, PLAYING);
    const paused = parseCurrentlyPlaying(200, { ...PLAYING, is_playing: false });
    expect(playing && pollIntervalMs(playing)).toBe(2000);
    expect(paused && pollIntervalMs(paused)).toBe(5000);
    expect(pollIntervalMs({ kind: 'nothing' })).toBe(8000);
  });
});
