<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { browser } from 'wxt/browser';
  import { api, subscribe } from '../../lib/client';
  import type { ExtensionState, StoredLyrics } from '../../lib/protocol';
  import { DEFAULT_SETTINGS, type Settings } from '../../lib/settings';
  import { loadSettings } from '../../lib/storage';
  import Logo from '../../lib/ui/Logo.svelte';
  import { formatTime } from '../../lib/ui/theme';

  let ext = $state<ExtensionState | null>(null);
  let settings = $state<Settings>(structuredClone(DEFAULT_SETTINGS));
  let lyrics = $state<StoredLyrics | null>(null);
  let busy = $state(false);
  let notice = $state<string | null>(null);
  let lyricsFor: string | null = null;
  let unsubscribe: (() => void) | null = null;

  const playback = $derived(ext?.playback ?? null);

  async function refreshLyrics(trackKey: string): Promise<void> {
    lyricsFor = trackKey;
    const stored = await api.getLyrics(trackKey).catch(() => null);
    if (lyricsFor === trackKey) lyrics = stored;
  }

  async function run(action: () => Promise<unknown>): Promise<void> {
    busy = true;
    notice = null;
    try {
      await action();
    } catch (error) {
      notice = error instanceof Error ? error.message : 'Something went wrong.';
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void loadSettings().then((s) => (settings = s));
    unsubscribe = subscribe((message) => {
      if (message.kind === 'state') {
        ext = message.state;
        const key = message.state.playback?.trackKey ?? null;
        if (key === null) lyrics = null;
        else if (key !== lyricsFor) void refreshLyrics(key);
      } else if (message.trackKey === lyricsFor) {
        void refreshLyrics(message.trackKey);
      }
    });
  });

  onDestroy(() => unsubscribe?.());
</script>

<div class="lr-theme w-80 p-3 text-sm" data-theme={settings.appearance.theme}>
  <header class="mb-3 flex items-center gap-2">
    <Logo size={22} />
    <h1 class="text-base font-semibold">Lyrust</h1>
    <span class="flex-1"></span>
    <button class="lr-btn px-2 py-1 text-xs" onclick={() => void browser.runtime.openOptionsPage()}>Settings</button>
  </header>

  <section class="lr-card space-y-2 p-3" aria-live="polite">
    {#if ext === null}
      <p class="lr-muted">Loading…</p>
    {:else if ext.connection === 'unconfigured'}
      <p>Spotify is not set up yet.</p>
      <p class="text-xs lr-muted">Add your Spotify app's client ID in Settings.</p>
    {:else if ext.connection === 'disconnected'}
      <p>Spotify is not connected.</p>
      {#if ext.error}<p class="text-xs lr-muted">{ext.error.message}</p>{/if}
    {:else if ext.connection === 'connecting'}
      <p class="lr-muted">Waiting for Spotify sign-in…</p>
    {:else if playback === null}
      <p class="lr-muted">{ext.error ? ext.error.message : 'Nothing is playing on Spotify.'}</p>
    {:else}
      <p class="truncate font-medium" title={playback.title}>{playback.title}</p>
      <p class="truncate text-xs lr-muted">{playback.artists.join(', ')}</p>
      <p class="text-xs lr-muted">
        {playback.isPlaying ? 'Playing' : 'Paused'} · {formatTime(playback.positionMs)} / {formatTime(playback.durationMs)}
      </p>
      <p class="text-xs {lyrics ? 'lr-accent' : 'lr-muted'}">
        {lyrics ? `Lyrics: ${lyrics.fileName}` : 'No lyrics file for this track'}
      </p>
    {/if}
  </section>

  {#if notice}<p class="mt-2 text-xs lr-accent" role="alert">{notice}</p>{/if}

  <div class="mt-3 flex flex-wrap gap-2">
    {#if ext?.connection === 'disconnected' || ext?.connection === 'error'}
      <button class="lr-btn lr-btn-primary" disabled={busy} onclick={() => void run(api.connect)}>Connect Spotify</button>
    {:else if ext?.connection === 'unconfigured'}
      <button class="lr-btn lr-btn-primary" onclick={() => void browser.runtime.openOptionsPage()}>Set up Spotify</button>
    {/if}
    <button
      class="lr-btn {ext?.connection === 'connected' ? 'lr-btn-primary' : ''}"
      disabled={busy}
      onclick={() => void run(async () => {
        await api.openLyricsWindow();
        window.close();
      })}
    >
      Open lyrics window
    </button>
    {#if ext?.connection === 'connected'}
      <button class="lr-btn" disabled={busy} onclick={() => void run(api.disconnect)}>Disconnect</button>
    {/if}
  </div>
</div>
