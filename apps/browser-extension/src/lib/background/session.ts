/**
 * Background session: Spotify authorization, token lifecycle and the
 * playback poller. Runs only in the background context (Chrome service
 * worker / Firefox event page) and must survive being terminated at any
 * time: durable state lives in storage, never only in memory.
 */
import { browser } from 'wxt/browser';
import { createCodeChallenge, createCodeVerifier, createState, safeEqual } from '../pkce';
import type { ExtensionState, PlaybackInfo } from '../protocol';
import {
  authorizationCodeBody,
  backoffMs,
  buildAuthorizeUrl,
  isValidClientId,
  parseCallback,
  parseCurrentlyPlaying,
  parseTokenResponse,
  pollIntervalMs,
  refreshBody,
  retryAfterMs,
  SPOTIFY_CURRENTLY_PLAYING_URL,
  SPOTIFY_TOKEN_URL,
  type CurrentTrack,
} from '../spotify';
import {
  clearCredentials,
  loadAccessToken,
  loadRefreshToken,
  loadSettings,
  saveAccessToken,
  saveRefreshToken,
} from '../storage';

export class SessionError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'SessionError';
    this.code = code;
  }
}

/** Redirect URI registered in the Spotify dashboard (shown on the options page). */
export function redirectUri(): string {
  return browser.identity.getRedirectURL('spotify');
}

async function clientId(): Promise<string> {
  const settings = await loadSettings();
  const fromSettings = settings.spotifyClientId;
  const fromBuild = (import.meta.env['WXT_SPOTIFY_CLIENT_ID'] as string | undefined) ?? '';
  const id = fromSettings !== '' ? fromSettings : fromBuild.trim();
  return isValidClientId(id) ? id : '';
}

type Listener = (state: ExtensionState) => void;

interface Sample {
  track: CurrentTrack;
  /** `performance.now()` in this context when the sample was taken. */
  sampledAt: number;
}

export class SpotifySession {
  private state: ExtensionState = { connection: 'disconnected', error: null, playback: null };
  private lastSample: Sample | null = null;
  private refreshing: Promise<string> | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private polling = false;
  private failures = 0;
  private readonly listeners = new Set<Listener>();

  /** Recomputes the connection status from storage (after a restart). */
  async restore(): Promise<void> {
    const [id, refresh] = await Promise.all([clientId(), loadRefreshToken()]);
    if (id === '') this.setState({ connection: 'unconfigured', error: null, playback: null });
    else if (refresh === null) this.setState({ connection: 'disconnected', error: null, playback: null });
    else if (this.state.connection !== 'connected') this.setState({ ...this.state, connection: 'connected', error: null });
  }

  subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    listener(this.snapshot());
    return () => this.listeners.delete(listener);
  }

  /** Current state, with `sampledAgoMs` computed at call time. */
  snapshot(): ExtensionState {
    if (this.state.playback === null || this.lastSample === null) return this.state;
    const playback: PlaybackInfo = {
      ...this.state.playback,
      sampledAgoMs: Math.max(0, performance.now() - this.lastSample.sampledAt),
    };
    return { ...this.state, playback };
  }

  private setState(next: ExtensionState): void {
    this.state = next;
    const snap = this.snapshot();
    for (const listener of this.listeners) listener(snap);
  }

  private fail(code: string, message: string): void {
    this.setState({ ...this.state, connection: 'error', error: { code, message } });
  }

  /** Interactive authorization (Authorization Code + PKCE S256). */
  async connect(): Promise<void> {
    const id = await clientId();
    if (id === '') {
      this.setState({ connection: 'unconfigured', error: null, playback: null });
      throw new SessionError('UNCONFIGURED', 'Add your Spotify client ID on the options page first.');
    }
    this.setState({ ...this.state, connection: 'connecting', error: null });
    const verifier = createCodeVerifier();
    const state = createState();
    const redirect = redirectUri();
    const url = buildAuthorizeUrl({
      clientId: id,
      redirectUri: redirect,
      codeChallenge: await createCodeChallenge(verifier),
      state,
    });

    let callback: string | undefined;
    try {
      callback = await browser.identity.launchWebAuthFlow({ url, interactive: true });
    } catch {
      this.setState({ ...this.state, connection: 'disconnected', error: null });
      throw new SessionError('AUTH_CANCELLED', 'The Spotify sign-in window was closed or failed to load.');
    }
    const result = parseCallback(callback ?? '', redirect, state, safeEqual);
    if (!result.ok) {
      this.fail(result.code, result.message);
      throw new SessionError(result.code, result.message);
    }

    const tokens = await this.requestTokens(authorizationCodeBody(result.code, redirect, id, verifier));
    if (tokens.refreshToken === null) {
      this.fail('TOKEN_INVALID', 'Spotify did not return a refresh token.');
      throw new SessionError('TOKEN_INVALID', 'Spotify did not return a refresh token.');
    }
    await Promise.all([
      saveRefreshToken(tokens.refreshToken),
      saveAccessToken({ accessToken: tokens.accessToken, expiresAt: tokens.expiresAt }),
    ]);
    this.failures = 0;
    this.setState({ connection: 'connected', error: null, playback: null });
    if (this.listeners.size > 0) this.startPolling();
  }

  async disconnect(): Promise<void> {
    this.stopPolling();
    this.refreshing = null;
    this.lastSample = null;
    await clearCredentials();
    const id = await clientId();
    this.setState({ connection: id === '' ? 'unconfigured' : 'disconnected', error: null, playback: null });
  }

  private async requestTokens(body: URLSearchParams): Promise<ReturnType<typeof requireTokens>> {
    let response: Response;
    try {
      response = await fetch(SPOTIFY_TOKEN_URL, {
        method: 'POST',
        headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
        body,
      });
    } catch {
      throw new SessionError('NETWORK', 'Could not reach Spotify.');
    }
    if (response.status === 400 || response.status === 401) {
      // invalid_grant: the refresh token expired (6 months) or was revoked.
      throw new SessionError('REAUTH_REQUIRED', 'Spotify access expired; connect again.');
    }
    if (!response.ok) throw new SessionError('TOKEN_HTTP', `Spotify token endpoint returned ${response.status}.`);
    return requireTokens(await response.json().catch(() => null));
  }

  /** Valid access token, refreshing at most once concurrently (single flight). */
  private async accessToken(): Promise<string> {
    const stored = await loadAccessToken();
    if (stored !== null && stored.expiresAt > Date.now()) return stored.accessToken;
    if (this.refreshing === null) {
      this.refreshing = this.refresh().finally(() => {
        this.refreshing = null;
      });
    }
    return this.refreshing;
  }

  private async refresh(): Promise<string> {
    const [refresh, id] = await Promise.all([loadRefreshToken(), clientId()]);
    if (refresh === null || id === '') throw new SessionError('REAUTH_REQUIRED', 'Connect to Spotify first.');
    const tokens = await this.requestTokens(refreshBody(refresh, id));
    await Promise.all([
      saveAccessToken({ accessToken: tokens.accessToken, expiresAt: tokens.expiresAt }),
      // PKCE refresh responses may rotate the refresh token; keep the newest.
      tokens.refreshToken !== null ? saveRefreshToken(tokens.refreshToken) : Promise.resolve(),
    ]);
    return tokens.accessToken;
  }

  /** Connected, or in a recoverable error state while credentials exist. */
  private isConnected(): boolean {
    return this.state.connection === 'connected' || this.state.connection === 'error';
  }

  /** Starts polling while at least one page is subscribed. */
  startPolling(): void {
    if (this.polling) return;
    this.polling = true;
    this.schedule(0);
  }

  stopPolling(): void {
    this.polling = false;
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  private schedule(delayMs: number): void {
    if (!this.polling) return;
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.poll(), delayMs);
  }

  private async poll(): Promise<void> {
    if (!this.polling) return;
    if (!this.isConnected()) {
      await this.restore();
      if (!this.isConnected()) return this.schedule(10_000);
    }
    try {
      const token = await this.accessToken();
      const started = performance.now();
      const response = await fetch(SPOTIFY_CURRENTLY_PLAYING_URL, {
        headers: { Authorization: `Bearer ${token}` },
        cache: 'no-store',
      });
      // The sample corresponds to the middle of the round trip.
      const sampledAt = (started + performance.now()) / 2;

      if (response.status === 401) {
        await saveAccessToken({ accessToken: '', expiresAt: 0 });
        return this.schedule(500);
      }
      if (response.status === 429) {
        this.setState({ ...this.state, error: { code: 'RATE_LIMITED', message: 'Spotify asked Lyrust to slow down.' } });
        return this.schedule(retryAfterMs(response.headers.get('Retry-After')) + Math.round(Math.random() * 1000));
      }
      if (response.status === 403) throw new SessionError('FORBIDDEN', 'Spotify refused access (is your account on the app allowlist?).');
      if (response.status !== 204 && !response.ok) throw new SessionError('API_HTTP', `Spotify returned ${response.status}.`);

      const json: unknown = response.status === 204 ? null : await response.json().catch(() => null);
      const parsed = parseCurrentlyPlaying(response.status, json);
      if (parsed === null) throw new SessionError('API_SHAPE', 'Spotify returned an unexpected response.');

      this.failures = 0;
      if (parsed.kind === 'nothing') {
        this.lastSample = null;
        this.setState({ connection: 'connected', error: null, playback: null });
      } else {
        this.lastSample = { track: parsed.track, sampledAt };
        this.setState({
          connection: 'connected',
          error: null,
          playback: { provider: 'spotify', ...parsed.track, sampledAgoMs: 0 },
        });
      }
      this.schedule(pollIntervalMs(parsed));
    } catch (error) {
      const e = error instanceof SessionError ? error : new SessionError('UNKNOWN', 'Unexpected error while reading playback.');
      if (e.code === 'REAUTH_REQUIRED') {
        await clearCredentials();
        this.setState({ connection: 'disconnected', error: { code: e.code, message: e.message }, playback: null });
        return this.schedule(10_000);
      }
      this.failures += 1;
      this.fail(e.code, e.message);
      this.schedule(backoffMs(this.failures));
    }
  }
}

function requireTokens(json: unknown) {
  const tokens = parseTokenResponse(json, Date.now());
  if (tokens === null) throw new SessionError('TOKEN_INVALID', 'Spotify returned an invalid token response.');
  return tokens;
}
