<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { browser } from 'wxt/browser';
  import { api, subscribe } from '../../lib/client';
  import { coreError, loadCore, LyricsEngine, lrcLineCount } from '../../lib/engine';
  import { MAX_LRC_BYTES, type ExtensionState, type PortMessage } from '../../lib/protocol';
  import { DEFAULT_SETTINGS, OFFSET_RANGE, type Settings } from '../../lib/settings';
  import { loadSettings, onSettingsChanged, saveSettings } from '../../lib/storage';
  import Logo from '../../lib/ui/Logo.svelte';
  import { FONT_STACKS, formatOffset, prefersReducedMotion } from '../../lib/ui/theme';

  interface DocumentPictureInPicture {
    requestWindow(options?: { width?: number; height?: number }): Promise<Window>;
  }

  const OFFSET_STEP_MS = 100;

  let ext = $state<ExtensionState | null>(null);
  let settings = $state<Settings>(structuredClone(DEFAULT_SETTINGS));
  let lines = $state<string[]>([]);
  let kind = $state(0); // 0 none, 1 synced, 2 unsynced
  let active = $state(-1);
  let stale = $state(false);
  let lyricsFile = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let busy = $state(false);
  let dragging = $state(false);
  let pipWindow = $state<Window | null>(null);
  let coreReady = $state(false);

  let stage: HTMLElement | undefined = $state();
  let home: HTMLElement | undefined = $state();
  let fileInput: HTMLInputElement | undefined = $state();

  let engine: LyricsEngine | null = null;
  let currentTrack: string | null = null;
  let generation = 0;
  let frame = 0;
  let saveTimer: ReturnType<typeof setTimeout> | null = null;
  const cleanups: Array<() => void> = [];

  const playback = $derived(ext?.playback ?? null);
  const reduceMotion = $derived(prefersReducedMotion(settings.appearance.motion));
  const pipSupported = typeof window !== 'undefined' && 'documentPictureInPicture' in window;
  const current = $derived(active >= 0 ? (lines[active] ?? '') : null);
  const previous = $derived(active > 0 ? (lines[active - 1] ?? '') : null);
  const next = $derived(kind === 1 ? (lines[active + 1] ?? null) : null);

  function frameHost(): Window {
    return pipWindow ?? window;
  }

  function tick(): void {
    if (engine === null) return;
    const now = performance.now();
    const index = engine.activeLine(now);
    if (index !== active) active = index;
    const isStale = engine.isStale(now);
    if (isStale !== stale) stale = isStale;
  }

  function loop(): void {
    tick();
    frame = frameHost().requestAnimationFrame(loop);
  }

  function startLoop(): void {
    if (frame === 0) frame = frameHost().requestAnimationFrame(loop);
  }

  function stopLoop(): void {
    if (frame !== 0) {
      window.cancelAnimationFrame(frame);
      pipWindow?.cancelAnimationFrame(frame);
      frame = 0;
    }
  }

  function readLines(): void {
    if (engine === null) return;
    kind = engine.lyricsKind();
    const count = engine.lineCount();
    lines = Array.from({ length: count }, (_, i) => engine?.lineText(i) ?? '');
    active = -1;
    tick();
  }

  function resetLyrics(): void {
    lines = [];
    kind = 0;
    active = -1;
    lyricsFile = null;
  }

  async function fetchLyrics(trackKey: string, gen: number): Promise<void> {
    try {
      const stored = await api.getLyrics(trackKey);
      if (engine === null || gen !== generation || trackKey !== currentTrack) return;
      if (stored === null) {
        engine.clearLyrics();
        resetLyrics();
        return;
      }
      if (engine.loadLrc(gen, stored.lrc)) {
        lyricsFile = stored.fileName;
        readLines();
      }
    } catch (error) {
      notice = coreError(error).message;
    }
  }

  function onState(next: ExtensionState): void {
    ext = next;
    if (engine === null) return;
    const pb = next.playback;
    if (pb === null) {
      if (currentTrack !== null) {
        engine.clearTrack();
        currentTrack = null;
        resetLyrics();
      }
      stopLoop();
      stale = false;
      return;
    }
    try {
      if (pb.trackKey !== currentTrack) {
        currentTrack = pb.trackKey;
        generation = engine.setTrack(pb.trackKey);
        resetLyrics();
        void fetchLyrics(pb.trackKey, generation);
      }
      engine.applySnapshot(pb.trackKey, pb.positionMs, pb.durationMs ?? Number.NaN, pb.isPlaying, Math.max(0, performance.now() - pb.sampledAgoMs));
    } catch (error) {
      notice = coreError(error).message;
      return;
    }
    if (pb.isPlaying) startLoop();
    else {
      stopLoop();
      tick();
    }
  }

  function onMessage(message: PortMessage): void {
    if (message.kind === 'state') onState(message.state);
    else if (message.kind === 'lyrics-changed' && message.trackKey === currentTrack && engine !== null) {
      void fetchLyrics(message.trackKey, generation);
    }
  }

  function applyOffset(offsetMs: number): void {
    const clamped = Math.min(OFFSET_RANGE.max, Math.max(OFFSET_RANGE.min, Math.round(offsetMs)));
    settings.offsetMs = clamped;
    try {
      engine?.setOffsetMs(clamped);
    } catch (error) {
      notice = coreError(error).message;
    }
    tick();
    if (saveTimer !== null) clearTimeout(saveTimer);
    saveTimer = setTimeout(() => void saveSettings($state.snapshot(settings)), 400);
  }

  async function useFile(file: File | undefined): Promise<void> {
    notice = null;
    const trackKey = currentTrack;
    if (file === undefined) return;
    if (trackKey === null) {
      notice = 'Start playing a track first; the file is linked to the current track.';
      return;
    }
    if (file.size > MAX_LRC_BYTES) {
      notice = 'That file is larger than 512 KiB.';
      return;
    }
    busy = true;
    try {
      const text = await file.text();
      const count = lrcLineCount(text);
      if (count === 0) {
        notice = 'No lyrics found in that file.';
        return;
      }
      await api.setLyrics(trackKey, text, file.name.slice(0, 255));
    } catch (error) {
      notice = coreError(error).message;
    } finally {
      busy = false;
      if (fileInput) fileInput.value = '';
    }
  }

  async function removeLyrics(): Promise<void> {
    if (currentTrack !== null) await api.clearLyrics(currentTrack);
  }

  async function connect(): Promise<void> {
    busy = true;
    notice = null;
    try {
      await api.connect();
    } catch (error) {
      notice = error instanceof Error ? error.message : 'Could not connect to Spotify.';
    } finally {
      busy = false;
    }
  }

  async function togglePictureInPicture(): Promise<void> {
    if (pipWindow !== null) {
      pipWindow.close();
      return;
    }
    const dpip = (window as unknown as { documentPictureInPicture?: DocumentPictureInPicture }).documentPictureInPicture;
    if (dpip === undefined || stage === undefined) return;
    const pip = await dpip.requestWindow({ width: 520, height: 220 });
    for (const sheet of Array.from(document.styleSheets)) {
      try {
        const style = pip.document.createElement('style');
        style.textContent = Array.from(sheet.cssRules, (rule) => rule.cssText).join('\n');
        pip.document.head.append(style);
      } catch {
        if (sheet.href !== null) {
          const link = pip.document.createElement('link');
          link.rel = 'stylesheet';
          link.href = sheet.href;
          pip.document.head.append(link);
        }
      }
    }
    pip.document.body.style.margin = '0';
    stopLoop();
    pip.document.body.append(stage);
    pipWindow = pip;
    pip.addEventListener('pagehide', () => {
      stopLoop();
      if (stage !== undefined && home !== undefined) home.append(stage);
      pipWindow = null;
      if (playback?.isPlaying === true) startLoop();
    });
    if (playback?.isPlaying === true) startLoop();
  }

  function onKeydown(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    if (target?.closest('input, textarea, select') != null) return;
    if (event.key === '[') applyOffset(settings.offsetMs - OFFSET_STEP_MS);
    else if (event.key === ']') applyOffset(settings.offsetMs + OFFSET_STEP_MS);
    else if (event.key === '0') applyOffset(0);
    else return;
    event.preventDefault();
  }

  onMount(() => {
    void (async () => {
      settings = await loadSettings();
      try {
        await loadCore();
        engine = new LyricsEngine();
        engine.setOffsetMs(settings.offsetMs);
        coreReady = true;
      } catch (error) {
        notice = `The lyrics engine failed to start: ${coreError(error).message}`;
        return;
      }
      cleanups.push(subscribe(onMessage));
      cleanups.push(
        onSettingsChanged((next) => {
          settings = next;
          try {
            engine?.setOffsetMs(next.offsetMs);
          } catch {
            // normalizeSettings already bounds the offset
          }
          tick();
        }),
      );
    })();
    window.addEventListener('keydown', onKeydown);
    cleanups.push(() => window.removeEventListener('keydown', onKeydown));
  });

  onDestroy(() => {
    stopLoop();
    for (const cleanup of cleanups) cleanup();
    engine?.free();
    engine = null;
  });
</script>

<svelte:head>
  <title>{playback ? `${playback.title} · Lyrust` : 'Lyrust'}</title>
</svelte:head>

<div bind:this={home} class="h-screen">
  <section
    bind:this={stage}
    class="lr-theme flex h-full min-h-screen flex-col {reduceMotion ? 'lr-motion-reduce' : ''} {dragging ? 'ring-2 ring-inset ring-[var(--lr-accent)]' : ''}"
    data-theme={settings.appearance.theme}
    aria-label="Lyrics"
    ondragover={(e) => {
      e.preventDefault();
      dragging = true;
    }}
    ondragleave={() => (dragging = false)}
    ondrop={(e) => {
      e.preventDefault();
      dragging = false;
      void useFile(e.dataTransfer?.files[0]);
    }}
  >
    <header class="flex items-center gap-2 px-3 py-2 text-xs lr-muted">
      <Logo size={16} />
      {#if playback}
        <span class="min-w-0 flex-1 truncate" title={`${playback.title} — ${playback.artists.join(', ')}`}>
          <span class="text-[var(--lr-text)]">{playback.title}</span>
          {#if playback.artists.length > 0}· {playback.artists.join(', ')}{/if}
        </span>
        {#if !playback.isPlaying}<span class="rounded bg-[var(--lr-raised)] px-1.5 py-0.5">Paused</span>{/if}
        {#if stale}<span class="rounded bg-[var(--lr-raised)] px-1.5 py-0.5" title="No recent update from Spotify">Reconnecting…</span>{/if}
      {:else}
        <span class="flex-1">Lyrust</span>
      {/if}
    </header>

    <main
      class="flex flex-1 flex-col justify-center gap-3 overflow-hidden px-6"
      style:text-align={settings.appearance.align}
      style:font-family={FONT_STACKS[settings.appearance.fontFamily]}
    >
      {#if !coreReady && notice === null}
        <p class="lr-muted">Starting…</p>
      {:else if ext === null}
        <p class="lr-muted">Connecting to the extension…</p>
      {:else if ext.connection === 'unconfigured'}
        <div class="space-y-3">
          <p>Add your Spotify app's client ID to get started.</p>
          <button class="lr-btn lr-btn-primary" onclick={() => void browser.runtime.openOptionsPage()}>Open settings</button>
        </div>
      {:else if ext.connection === 'disconnected' || (ext.connection === 'error' && playback === null)}
        <div class="space-y-3">
          {#if ext.error}<p class="lr-muted">{ext.error.message}</p>{/if}
          <p>Connect Spotify to follow what you're playing.</p>
          <button class="lr-btn lr-btn-primary" disabled={busy} onclick={() => void connect()}>Connect Spotify</button>
        </div>
      {:else if ext.connection === 'connecting'}
        <p class="lr-muted">Waiting for Spotify sign-in…</p>
      {:else if playback === null}
        <p class="lr-muted">Nothing is playing on Spotify.</p>
      {:else if kind === 0}
        <div class="space-y-3">
          <p class="lr-muted">No lyrics for this track yet.</p>
          <p class="text-sm lr-muted">Drop an <code>.lrc</code> file here, or</p>
          <button class="lr-btn" disabled={busy} onclick={() => fileInput?.click()}>Choose a lyrics file…</button>
        </div>
      {:else if kind === 2}
        <div class="overflow-y-auto py-4 leading-relaxed" style:font-size="{Math.round(settings.appearance.fontSizePx * 0.6)}px">
          <p class="mb-2 text-xs lr-muted">Unsynchronized lyrics</p>
          {#each lines as line, i (i)}
            <p dir="auto">{line || ' '}</p>
          {/each}
        </div>
      {:else}
        <div class="flex flex-col gap-3">
          {#if settings.appearance.showContext}
            <p class="truncate lr-muted" dir="auto" style:font-size="{Math.round(settings.appearance.fontSizePx * 0.55)}px" aria-hidden="true">
              {previous ?? ' '}
            </p>
          {/if}
          {#key active}
            <p
              class="font-semibold leading-tight lr-accent"
              dir="auto"
              style:font-size="{settings.appearance.fontSizePx}px"
              aria-live="polite"
              in:fly={{ y: reduceMotion ? 0 : 12, duration: reduceMotion ? 0 : 220 }}
            >
              {current === null ? '♪' : current.trim() === '' ? '♪' : current}
            </p>
          {/key}
          {#if settings.appearance.showContext}
            <p class="truncate lr-muted" dir="auto" style:font-size="{Math.round(settings.appearance.fontSizePx * 0.55)}px" aria-hidden="true">
              {next ?? ' '}
            </p>
          {/if}
        </div>
      {/if}
      {#if notice}
        <p class="text-sm text-[var(--lr-accent)]" role="alert">{notice}</p>
      {/if}
    </main>

    <footer class="flex flex-wrap items-center gap-2 px-3 py-2 text-xs lr-muted">
      <div class="flex items-center gap-1" role="group" aria-label="Sync offset">
        <button class="lr-btn px-2 py-0.5 text-xs" aria-label="Show lyrics later by 0.1 seconds" title="Later ( [ )" onclick={() => applyOffset(settings.offsetMs - OFFSET_STEP_MS)}>−</button>
        <button class="lr-btn px-2 py-0.5 text-xs tabular-nums" title="Reset offset ( 0 )" onclick={() => applyOffset(0)}>{formatOffset(settings.offsetMs)}</button>
        <button class="lr-btn px-2 py-0.5 text-xs" aria-label="Show lyrics earlier by 0.1 seconds" title="Earlier ( ] )" onclick={() => applyOffset(settings.offsetMs + OFFSET_STEP_MS)}>+</button>
      </div>
      {#if playback && kind !== 0}
        <button class="lr-btn px-2 py-0.5 text-xs" disabled={busy} onclick={() => fileInput?.click()} title={lyricsFile ?? undefined}>Replace lyrics</button>
        <button class="lr-btn px-2 py-0.5 text-xs" onclick={() => void removeLyrics()}>Remove</button>
      {/if}
      <span class="flex-1"></span>
      {#if pipSupported}
        <button class="lr-btn px-2 py-0.5 text-xs" onclick={() => void togglePictureInPicture()}>
          {pipWindow ? 'Dock' : 'Float on top'}
        </button>
      {/if}
      {#if playback}
        <a class="underline-offset-2 hover:underline" href={playback.url ?? 'https://open.spotify.com/'} target="_blank" rel="noopener noreferrer">Playing on Spotify</a>
      {/if}
    </footer>
  </section>
</div>

<input
  bind:this={fileInput}
  type="file"
  accept=".lrc,.txt,text/plain"
  class="hidden"
  aria-hidden="true"
  tabindex="-1"
  onchange={(e) => void useFile((e.currentTarget as HTMLInputElement).files?.[0])}
/>
