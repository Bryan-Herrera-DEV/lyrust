# Product requirements: Lyrust

Status: **Draft (Phase 0)**, 2026-12-03. Tagline: *Lyrics beyond the player.*

## 1. Problem

Listeners who want synchronized lyrics depend on whatever the music player
offers, in whatever place and style the player chooses. They cannot keep
lyrics visible while they work in another tab, restyle them for readability
(font, size, contrast, right-to-left or CJK text), or use lyrics they own for
music the player does not cover.

## 2. Product

A browser extension (Chrome, Edge, Firefox) that shows a customizable lyrics
overlay. A deterministic engine keeps it in sync with an **authorized**
playback source, using lyrics the user is entitled to use.

Scope decision (2026-12-03): **browser only.** Desktop delivery is deferred.

## 3. Users

- **Listener.** Wants readable, synchronized lyrics without switching tabs.
- **Accessibility user.** Needs large text, high contrast, reduced motion and
  full keyboard control.
- **Language learner.** Reads lyrics in non-Latin scripts and RTL languages.
- **Lyrics curator.** Has their own LRC files and wants precise timing control
  through offsets.

## 4. Requirements

### Functional (MVP)

| ID | Requirement | Phase |
| --- | --- | --- |
| F1 | Load user-supplied LRC files (standard and multi-timestamp lines, metadata) | 1–3 |
| F2 | Synchronize lines to playback: play, pause, resume, seek, track change, stop | 1 |
| F3 | Show the previous, current and next line; handle unsynchronized lyrics gracefully | 2 |
| F4 | Overlay settings: font family and size, opacity, alignment, background, position, width, theme (dark-first, light) | 2–3 |
| F5 | Manual timing offset, positive or negative, adjustable live | 1–3 |
| F6 | Explicit states: loading, no lyrics, disconnected, degraded (stale playback) | 2–3 |
| F7 | Deterministic mock playback for demos, tests and the playground | 1–2 |
| F8 | Persistent settings with versioned schema and migrations | 3 |
| F9 | Delete all data; disconnect providers | 3 |
| F10 | Authorized third-party playback metadata (Spotify first), **only if compliance allows** | 4 (gated) |
| F11 | Word-level synchronization | Later (the model supports it from Phase 1) |

### Non-functional

| ID | Requirement |
| --- | --- |
| N1 | Sync accuracy ≤ 100 ms under controlled conditions; processing p95 < 2 ms |
| N2 | Compressed core WASM < 500 KB; 60 FPS animation where supported; no idle polling |
| N3 | WCAG 2.2 AA where applicable; keyboard operable; reduced-motion support; Unicode, CJK and RTL |
| N4 | Local-first: no backend, no telemetry, no listening history by default |
| N5 | Least-privilege permissions; no remote code; validated message boundaries |
| N6 | Provider compliance: every feature is gated by the provider's capabilities and terms |

## 5. Out of scope (MVP)

- Bundled or scraped lyrics, and lyrics fetched from third-party services
  using provider metadata.
- Playback control (play, pause, seek on the provider).
- Desktop applications.
- Accounts, a cloud sync backend, analytics.

## 6. Compliance constraint

Spotify's platform rules prohibit synchronizing Spotify-accessed recordings
with lyrics ([assessment](../compliance/spotify.md)). The MVP is therefore
built and demonstrated with the mock provider and user-supplied lyrics. Any
Spotify integration depends on written authorization. If authorization is
refused, the product needs another authorized playback source (open question
for the product owner).

## 7. Success measures (local, no telemetry)

- The sync accuracy and performance budgets pass in CI benchmarks and
  browser tests.
- The overlay passes automated accessibility checks and a manual keyboard and
  screen-reader review.
- A new contributor goes from clone to `just check` passing using only the
  documentation.

## 8. Open product questions

1. Which playback sources are acceptable if Spotify synchronization stays
   prohibited? Candidates include local media and other providers with
   explicit terms.
2. Project license (see [backlog](../roadmap/backlog.md), item P0-L1).
3. Supported browser minimum versions.
