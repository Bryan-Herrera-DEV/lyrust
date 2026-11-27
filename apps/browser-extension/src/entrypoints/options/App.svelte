<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { browser } from 'wxt/browser';
  import { api, subscribe } from '../../lib/client';
  import type { ExtensionState } from '../../lib/protocol';
  import { DEFAULT_SETTINGS, FONT_SIZE_RANGE, OFFSET_RANGE, type Settings } from '../../lib/settings';
  import { isValidClientId, SPOTIFY_SCOPES } from '../../lib/spotify';
  import { loadSettings, saveSettings } from '../../lib/storage';
  import Logo from '../../lib/ui/Logo.svelte';
  import { formatOffset } from '../../lib/ui/theme';

  let settings = $state<Settings>(structuredClone(DEFAULT_SETTINGS));
  let ext = $state<ExtensionState | null>(null);
  let clientIdDraft = $state('');
  let notice = $state<string | null>(null);
  let busy = $state(false);
  let copied = $state(false);
  let loaded = $state(false);
  let unsubscribe: (() => void) | null = null;

  const redirectUri = browser.identity.getRedirectURL('spotify');
  const clientIdValid = $derived(clientIdDraft === '' || isValidClientId(clientIdDraft.trim()));
  const version = browser.runtime.getManifest().version;

  async function persist(): Promise<void> {
    await saveSettings($state.snapshot(settings));
  }

  async function saveClientId(): Promise<void> {
    const id = clientIdDraft.trim();
    if (id !== '' && !isValidClientId(id)) return;
    settings.spotifyClientId = id;
    await persist();
    notice = id === '' ? 'Client ID removed.' : 'Client ID saved.';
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

  async function copyRedirect(): Promise<void> {
    await navigator.clipboard.writeText(redirectUri);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  async function deleteEverything(): Promise<void> {
    if (!confirm('Delete all Lyrust data? This removes settings, lyrics files and the Spotify connection. It cannot be undone.')) return;
    await run(async () => {
      await api.deleteAllData();
      settings = await loadSettings();
      clientIdDraft = settings.spotifyClientId;
      notice = 'All data deleted.';
    });
  }

  onMount(() => {
    void loadSettings().then((s) => {
      settings = s;
      clientIdDraft = s.spotifyClientId;
      loaded = true;
    });
    unsubscribe = subscribe((message) => {
      if (message.kind === 'state') ext = message.state;
    });
  });

  onDestroy(() => unsubscribe?.());
</script>

<div class="lr-theme min-h-screen" data-theme={settings.appearance.theme}>
  <div class="mx-auto max-w-2xl space-y-6 px-4 py-8 text-sm">
    <header class="flex items-center gap-3">
      <Logo size={32} />
      <div>
        <h1 class="text-xl font-semibold">Lyrust settings</h1>
        <p class="lr-muted">Lyrics beyond the player · v{version}</p>
      </div>
    </header>

    {#if notice}<p class="lr-card p-3 lr-accent" role="status">{notice}</p>{/if}

    <section class="lr-card space-y-4 p-4" aria-labelledby="spotify-heading">
      <h2 id="spotify-heading" class="text-base font-semibold">Spotify</h2>
      <ol class="list-decimal space-y-1 pl-5 lr-muted">
        <li>Create an app in the <a class="lr-accent underline" href="https://developer.spotify.com/dashboard" target="_blank" rel="noopener noreferrer">Spotify Developer Dashboard</a> (Web API).</li>
        <li>Add the redirect URI below to the app's settings, exactly as shown.</li>
        <li>Paste the app's client ID here and connect. No client secret is needed (PKCE).</li>
      </ol>

      <div class="space-y-1">
        <label class="block font-medium" for="redirect">Redirect URI for this browser</label>
        <div class="flex gap-2">
          <input id="redirect" class="lr-input flex-1 font-mono text-xs" readonly value={redirectUri} />
          <button class="lr-btn" onclick={() => void copyRedirect()}>{copied ? 'Copied' : 'Copy'}</button>
        </div>
      </div>

      <div class="space-y-1">
        <label class="block font-medium" for="client-id">Client ID</label>
        <div class="flex gap-2">
          <input
            id="client-id"
            class="lr-input flex-1 font-mono"
            autocomplete="off"
            spellcheck="false"
            placeholder="32 hexadecimal characters"
            bind:value={clientIdDraft}
            aria-invalid={!clientIdValid}
            aria-describedby="client-id-help"
          />
          <button class="lr-btn" disabled={!clientIdValid || !loaded} onclick={() => void saveClientId()}>Save</button>
        </div>
        <p id="client-id-help" class="text-xs {clientIdValid ? 'lr-muted' : 'lr-accent'}">
          {clientIdValid ? 'Stored only in this browser.' : 'A Spotify client ID is 32 hexadecimal characters.'}
        </p>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <span class="lr-muted">Status:</span>
        <span class="font-medium">{ext?.connection ?? '…'}</span>
        {#if ext?.error}<span class="lr-muted">— {ext.error.message}</span>{/if}
        <span class="flex-1"></span>
        {#if ext?.connection === 'connected'}
          <button class="lr-btn" disabled={busy} onclick={() => void run(api.disconnect)}>Disconnect</button>
        {:else}
          <button class="lr-btn lr-btn-primary" disabled={busy || ext?.connection === 'unconfigured'} onclick={() => void run(api.connect)}>Connect Spotify</button>
        {/if}
      </div>
      <p class="text-xs lr-muted">
        Permission requested: <code>{SPOTIFY_SCOPES.join(', ')}</code> (read-only). Lyrust never controls playback,
        never stores listening history and never sends your data anywhere except Spotify.
      </p>
    </section>

    <section class="lr-card space-y-4 p-4" aria-labelledby="appearance-heading">
      <h2 id="appearance-heading" class="text-base font-semibold">Appearance</h2>
      <div class="grid gap-4 sm:grid-cols-2">
        <label class="space-y-1">
          <span class="block font-medium">Theme</span>
          <select class="lr-input w-full" bind:value={settings.appearance.theme} onchange={() => void persist()}>
            <option value="system">System</option>
            <option value="dark">Dark</option>
            <option value="light">Light</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="block font-medium">Font</span>
          <select class="lr-input w-full" bind:value={settings.appearance.fontFamily} onchange={() => void persist()}>
            <option value="sans">Sans-serif</option>
            <option value="serif">Serif</option>
            <option value="mono">Monospace</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="block font-medium">Text size: {settings.appearance.fontSizePx}px</span>
          <input type="range" class="w-full accent-[var(--lr-accent)]" min={FONT_SIZE_RANGE.min} max={FONT_SIZE_RANGE.max} step="1" bind:value={settings.appearance.fontSizePx} onchange={() => void persist()} />
        </label>
        <label class="space-y-1">
          <span class="block font-medium">Alignment</span>
          <select class="lr-input w-full" bind:value={settings.appearance.align} onchange={() => void persist()}>
            <option value="left">Start</option>
            <option value="center">Center</option>
            <option value="right">End</option>
          </select>
        </label>
        <label class="space-y-1">
          <span class="block font-medium">Motion</span>
          <select class="lr-input w-full" bind:value={settings.appearance.motion} onchange={() => void persist()}>
            <option value="system">Follow system</option>
            <option value="reduce">Reduced</option>
            <option value="full">Full</option>
          </select>
        </label>
      </div>
      <label class="flex items-center gap-2">
        <input type="checkbox" class="accent-[var(--lr-accent)]" bind:checked={settings.appearance.showContext} onchange={() => void persist()} />
        Show the previous and next lines
      </label>
    </section>

    <section class="lr-card space-y-3 p-4" aria-labelledby="sync-heading">
      <h2 id="sync-heading" class="text-base font-semibold">Synchronization</h2>
      <label class="space-y-1">
        <span class="block font-medium">Offset: {formatOffset(settings.offsetMs)}</span>
        <input type="range" class="w-full accent-[var(--lr-accent)]" min={OFFSET_RANGE.min} max={OFFSET_RANGE.max} step="50" bind:value={settings.offsetMs} onchange={() => void persist()} />
      </label>
      <p class="text-xs lr-muted">Positive values show lyrics earlier. In the lyrics window, use <kbd>[</kbd> and <kbd>]</kbd> to adjust by 0.1 s and <kbd>0</kbd> to reset.</p>
    </section>

    <section class="lr-card space-y-3 p-4" aria-labelledby="data-heading">
      <h2 id="data-heading" class="text-base font-semibold">Privacy and data</h2>
      <p class="lr-muted">
        Everything stays in this browser: settings, your lyrics files and the Spotify connection. Lyrust has no
        servers, no analytics and keeps no listening history.
      </p>
      <button class="lr-btn" disabled={busy} onclick={() => void deleteEverything()}>Delete all data</button>
    </section>

    <footer class="text-xs lr-muted">
      Playback information is provided by Spotify. Spotify is a trademark of Spotify AB. Lyrust is not affiliated
      with Spotify.
    </footer>
  </div>
</div>
