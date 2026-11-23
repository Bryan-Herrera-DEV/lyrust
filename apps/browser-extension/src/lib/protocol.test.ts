import { describe, expect, it } from 'vitest';
import { isTrackKey, MAX_LRC_BYTES, parsePortMessage, parseRequest, parseResponse } from './protocol';

const playback = {
  provider: 'spotify',
  trackKey: 'spotify:track:0000000000000000000001',
  title: 'Song',
  artists: ['A'],
  album: null,
  url: null,
  durationMs: 1000,
  positionMs: 10,
  isPlaying: true,
  sampledAgoMs: 5,
};

describe('requests', () => {
  it('accepts well-formed requests', () => {
    expect(parseRequest({ v: 1, id: 'r1', type: 'get-state' })).toEqual({ v: 1, id: 'r1', type: 'get-state' });
    expect(parseRequest({ v: 1, id: 'r2', type: 'set-lyrics', trackKey: 'k', lrc: '[00:01.00]a', fileName: 'a.lrc' })).toEqual({
      v: 1,
      id: 'r2',
      type: 'set-lyrics',
      trackKey: 'k',
      lrc: '[00:01.00]a',
      fileName: 'a.lrc',
    });
  });

  it('strips unknown fields', () => {
    expect(parseRequest({ v: 1, id: 'r1', type: 'connect', token: 'x' })).toEqual({ v: 1, id: 'r1', type: 'connect' });
  });

  it('rejects wrong versions, unknown types and bad fields', () => {
    for (const bad of [
      null,
      'connect',
      { v: 2, id: 'r', type: 'connect' },
      { v: 1, type: 'connect' },
      { v: 1, id: 'r', type: 'format-disk' },
      { v: 1, id: 'r', type: 'get-lyrics' },
      { v: 1, id: 'r', type: 'get-lyrics', trackKey: ' padded' },
      { v: 1, id: 'r', type: 'set-lyrics', trackKey: 'k', lrc: 5, fileName: 'a' },
      { v: 1, id: 'x'.repeat(65), type: 'connect' },
    ]) {
      expect(parseRequest(bad)).toBeNull();
    }
  });

  it('rejects lyrics above the size limit', () => {
    const lrc = 'a'.repeat(MAX_LRC_BYTES + 1);
    expect(parseRequest({ v: 1, id: 'r', type: 'set-lyrics', trackKey: 'k', lrc, fileName: 'a.lrc' })).toBeNull();
  });
});

describe('track keys', () => {
  it('follow the domain TrackId grammar', () => {
    expect(isTrackKey('spotify:track:abc')).toBe(true);
    expect(isTrackKey('曲')).toBe(true);
    expect(isTrackKey('')).toBe(false);
    expect(isTrackKey('a\nb')).toBe(false);
    expect(isTrackKey('é'.repeat(129))).toBe(false); // 258 bytes
  });
});

describe('port messages', () => {
  it('accepts valid state and lyrics notifications', () => {
    const state = { connection: 'connected', error: null, playback };
    expect(parsePortMessage({ v: 1, kind: 'state', state })).toEqual({ v: 1, kind: 'state', state });
    expect(parsePortMessage({ v: 1, kind: 'lyrics-changed', trackKey: 'k' })).toEqual({ v: 1, kind: 'lyrics-changed', trackKey: 'k' });
  });

  it('rejects invalid playback data', () => {
    for (const patch of [{ positionMs: -1 }, { positionMs: Number.NaN }, { provider: 'other' }, { artists: [1] }, { isPlaying: 'yes' }]) {
      expect(parsePortMessage({ v: 1, kind: 'state', state: { connection: 'connected', error: null, playback: { ...playback, ...patch } } })).toBeNull();
    }
    expect(parsePortMessage({ v: 1, kind: 'state', state: { connection: 'hacked', error: null, playback: null } })).toBeNull();
  });
});

describe('responses', () => {
  it('match the request id', () => {
    expect(parseResponse({ v: 1, id: 'a', ok: true, data: 1 }, 'a')).toEqual({ v: 1, id: 'a', ok: true, data: 1 });
    expect(parseResponse({ v: 1, id: 'b', ok: true, data: 1 }, 'a')).toBeNull();
    expect(parseResponse({ v: 1, id: 'a', ok: false, error: { code: 'X', message: 'm' } }, 'a')).toEqual({
      v: 1,
      id: 'a',
      ok: false,
      error: { code: 'X', message: 'm' },
    });
    expect(parseResponse({ v: 1, id: 'a', ok: false }, 'a')).toBeNull();
  });
});
