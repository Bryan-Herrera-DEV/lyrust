/**
 * Page-side client for the background: request/response helpers and a
 * self-healing state subscription (the background may be terminated and
 * restarted at any time).
 */
import { browser } from 'wxt/browser';
import {
  parsePortMessage,
  parseResponse,
  PROTOCOL_VERSION,
  STATE_PORT_NAME,
  type ExtensionState,
  type PortMessage,
  type Request,
  type StoredLyrics,
} from './protocol';

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never;
export type RequestBody = DistributiveOmit<Request, 'v' | 'id'>;

export class RequestError extends Error {
  readonly code: string;

  constructor(code: string, message: string) {
    super(message);
    this.name = 'RequestError';
    this.code = code;
  }
}

export async function request<T = unknown>(body: RequestBody): Promise<T> {
  const id = crypto.randomUUID();
  const raw: unknown = await browser.runtime.sendMessage({ ...body, v: PROTOCOL_VERSION, id });
  const response = parseResponse(raw, id);
  if (response === null) throw new RequestError('BAD_RESPONSE', 'The background returned an invalid response.');
  if (!response.ok) throw new RequestError(response.error.code, response.error.message);
  return response.data as T;
}

export const api = {
  getState: () => request<ExtensionState>({ type: 'get-state' }),
  connect: () => request<ExtensionState>({ type: 'connect' }),
  disconnect: () => request<ExtensionState>({ type: 'disconnect' }),
  getLyrics: (trackKey: string) => request<StoredLyrics | null>({ type: 'get-lyrics', trackKey }),
  setLyrics: (trackKey: string, lrc: string, fileName: string) =>
    request<null>({ type: 'set-lyrics', trackKey, lrc, fileName }),
  clearLyrics: (trackKey: string) => request<null>({ type: 'clear-lyrics', trackKey }),
  openLyricsWindow: () => request<null>({ type: 'open-lyrics-window' }),
  deleteAllData: () => request<ExtensionState>({ type: 'delete-all-data' }),
};

/**
 * Subscribes to background state. Reconnects with backoff when the port
 * closes (background terminated or updated). Returns an unsubscribe function.
 */
export function subscribe(onMessage: (message: PortMessage) => void): () => void {
  let closed = false;
  let attempt = 0;
  let port: ReturnType<typeof browser.runtime.connect> | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;

  const open = (): void => {
    if (closed) return;
    port = browser.runtime.connect({ name: STATE_PORT_NAME });
    port.onMessage.addListener((raw: unknown) => {
      const message = parsePortMessage(raw);
      if (message !== null) {
        attempt = 0;
        onMessage(message);
      }
    });
    port.onDisconnect.addListener(() => {
      port = null;
      if (closed) return;
      attempt += 1;
      timer = setTimeout(open, Math.min(5000, 250 * 2 ** attempt));
    });
  };

  open();
  return () => {
    closed = true;
    if (timer !== null) clearTimeout(timer);
    port?.disconnect();
  };
}
