import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { base64Url, createCodeChallenge, createCodeVerifier, createState, safeEqual } from './pkce';

describe('PKCE', () => {
  it('matches the RFC 7636 appendix B test vector', async () => {
    await expect(createCodeChallenge('dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk')).resolves.toBe(
      'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM',
    );
  });

  it('agrees with an independent SHA-256 implementation for random verifiers', async () => {
    for (let i = 0; i < 20; i += 1) {
      const verifier = createCodeVerifier();
      const expected = createHash('sha256').update(verifier, 'ascii').digest('base64url');
      await expect(createCodeChallenge(verifier)).resolves.toBe(expected);
    }
  });

  it('creates verifiers from the unreserved alphabet with the requested length', () => {
    for (const length of [43, 64, 128]) {
      const verifier = createCodeVerifier(length);
      expect(verifier).toHaveLength(length);
      expect(verifier).toMatch(/^[A-Za-z0-9\-._~]+$/);
    }
  });

  it('rejects verifier lengths outside RFC limits', () => {
    expect(() => createCodeVerifier(42)).toThrow(RangeError);
    expect(() => createCodeVerifier(129)).toThrow(RangeError);
  });

  it('creates distinct, url-safe states', () => {
    const states = new Set(Array.from({ length: 50 }, createState));
    expect(states.size).toBe(50);
    for (const state of states) expect(state).toMatch(/^[A-Za-z0-9_-]{43}$/);
  });

  it('encodes base64url without padding', () => {
    expect(base64Url(new Uint8Array([0xfb, 0xff]))).toBe('-_8');
  });

  it('compares strings exactly', () => {
    expect(safeEqual('abc', 'abc')).toBe(true);
    expect(safeEqual('abc', 'abd')).toBe(false);
    expect(safeEqual('abc', 'abcd')).toBe(false);
  });
});
