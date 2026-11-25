/**
 * Background composition root. Listeners are registered synchronously at
 * startup so events that wake a terminated service worker / event page are
 * never missed. All requests are validated (src/lib/protocol.ts).
 */
import { browser, type Browser } from 'wxt/browser';
import { defineBackground } from 'wxt/utils/define-background';
import { SessionError, SpotifySession } from '../lib/background/session';
import {
  fail,
  MAX_LRC_BYTES,
  ok,
  parseRequest,
  STATE_PORT_NAME,
  type PortMessage,
  type Request,
  type Response,
} from '../lib/protocol';
import { deleteAllData, deleteLyrics, loadLyrics, saveLyrics } from '../lib/storage';

const LYRICS_WINDOW_KEY = 'ui.lyricsWindowId';

export default defineBackground({
  type: 'module',
  main() {
    const session = new SpotifySession();
    const ports = new Set<Browser.runtime.Port>();
    void session.restore();

    const broadcast = (message: PortMessage): void => {
      for (const port of ports) {
        try {
          port.postMessage(message);
        } catch {
          ports.delete(port);
        }
      }
    };

    browser.runtime.onConnect.addListener((port) => {
      if (port.name !== STATE_PORT_NAME || !isOwnExtensionPage(port.sender)) {
        port.disconnect();
        return;
      }
      ports.add(port);
      const unsubscribe = session.subscribe((state) => {
        try {
          port.postMessage({ v: 1, kind: 'state', state } satisfies PortMessage);
        } catch {
          // Port already closed; onDisconnect cleans up.
        }
      });
      session.startPolling();
      port.onDisconnect.addListener(() => {
        unsubscribe();
        ports.delete(port);
        // No subscribers → no polling (no idle network activity).
        if (ports.size === 0) session.stopPolling();
      });
    });

    browser.runtime.onMessage.addListener((message: unknown, sender, sendResponse) => {
      if (!isOwnExtensionPage(sender)) return false;
      const request = parseRequest(message);
      if (request === null) {
        sendResponse(fail(readId(message), 'BAD_REQUEST', 'Malformed or unsupported request.'));
        return false;
      }
      handle(request)
        .then(sendResponse)
        .catch((error: unknown) => {
          const e = error instanceof SessionError ? error : new SessionError('INTERNAL', 'Unexpected background error.');
          sendResponse(fail(request.id, e.code, e.message));
        });
      return true; // keep the channel open for the async response
    });

    browser.storage.onChanged.addListener((changes, area) => {
      if (area === 'local' && 'settings' in changes) void session.restore();
    });

    async function handle(request: Request): Promise<Response> {
      switch (request.type) {
        case 'get-state':
          return ok(request.id, session.snapshot());
        case 'connect':
          await session.connect();
          return ok(request.id, session.snapshot());
        case 'disconnect':
          await session.disconnect();
          return ok(request.id, session.snapshot());
        case 'get-lyrics':
          return ok(request.id, await loadLyrics(request.trackKey));
        case 'set-lyrics': {
          if (new TextEncoder().encode(request.lrc).length > MAX_LRC_BYTES) {
            return fail(request.id, 'LRC_TOO_LARGE', 'The lyrics file is larger than 512 KiB.');
          }
          await saveLyrics(request.trackKey, { lrc: request.lrc, fileName: request.fileName, savedAt: Date.now() });
          broadcast({ v: 1, kind: 'lyrics-changed', trackKey: request.trackKey });
          return ok(request.id, null);
        }
        case 'clear-lyrics':
          await deleteLyrics(request.trackKey);
          broadcast({ v: 1, kind: 'lyrics-changed', trackKey: request.trackKey });
          return ok(request.id, null);
        case 'open-lyrics-window':
          await openLyricsWindow();
          return ok(request.id, null);
        case 'delete-all-data':
          await session.disconnect();
          await deleteAllData();
          await session.restore();
          return ok(request.id, session.snapshot());
      }
    }
  },
});

function isOwnExtensionPage(sender: Browser.runtime.MessageSender | undefined): boolean {
  if (sender === undefined || sender.id !== browser.runtime.id) return false;
  // Only extension pages talk to the background; Lyrust has no content scripts.
  return typeof sender.url === 'string' && sender.url.startsWith(browser.runtime.getURL('/'));
}

function readId(message: unknown): string {
  if (typeof message === 'object' && message !== null) {
    const id = (message as Record<string, unknown>)['id'];
    if (typeof id === 'string' && id.length <= 64) return id;
  }
  return '';
}

async function openLyricsWindow(): Promise<void> {
  const stored = await browser.storage.session.get(LYRICS_WINDOW_KEY);
  const existing = stored[LYRICS_WINDOW_KEY];
  if (typeof existing === 'number') {
    try {
      await browser.windows.update(existing, { focused: true });
      return;
    } catch {
      // The window was closed; open a new one.
    }
  }
  const created = await browser.windows.create({
    url: browser.runtime.getURL('/lyrics.html'),
    type: 'popup',
    width: 520,
    height: 340,
  });
  if (created?.id !== undefined) await browser.storage.session.set({ [LYRICS_WINDOW_KEY]: created.id });
}
