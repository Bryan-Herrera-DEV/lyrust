/**
 * OAuth 2.0 PKCE helpers (RFC 7636, S256 only).
 */

const VERIFIER_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

/** Base64url without padding (RFC 4648 §5). */
export function base64Url(bytes: Uint8Array): string {
  let binary = '';
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

/**
 * Random code verifier of `length` characters (43–128) from the unreserved
 * alphabet. Uses rejection sampling so every character is equally likely.
 */
export function createCodeVerifier(length = 64): string {
  if (!Number.isInteger(length) || length < 43 || length > 128) {
    throw new RangeError('PKCE verifier length must be between 43 and 128');
  }
  const limit = 256 - (256 % VERIFIER_ALPHABET.length);
  let result = '';
  while (result.length < length) {
    const bytes = crypto.getRandomValues(new Uint8Array(length));
    for (const byte of bytes) {
      if (byte < limit && result.length < length) {
        result += VERIFIER_ALPHABET.charAt(byte % VERIFIER_ALPHABET.length);
      }
    }
  }
  return result;
}

/** `BASE64URL(SHA-256(ASCII(verifier)))`. */
export async function createCodeChallenge(verifier: string): Promise<string> {
  const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
  return base64Url(new Uint8Array(digest));
}

/** Unguessable value bound to one authorization request (CSRF protection). */
export function createState(): string {
  return base64Url(crypto.getRandomValues(new Uint8Array(32)));
}

/** Constant-time string comparison for state values. */
export function safeEqual(a: string, b: string): boolean {
  if (a.length !== b.length) return false;
  let diff = 0;
  for (let i = 0; i < a.length; i += 1) diff |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return diff === 0;
}
