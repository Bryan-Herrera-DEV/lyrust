# ADR-0003: Local-First Storage and Processing

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust shows lyrics overlays in the browser. The data involved is overlay
settings, user-supplied lyrics files, possibly provider credentials, and what
the user is listening to. Listening activity is personal data. Lyrics are
copyrighted content whose redistribution is restricted. If Spotify metadata
is ever used, it falls under Spotify's rules: the Developer Terms forbid
indefinite caching of Spotify Content and require deleting user data on
disconnect (ADR-0009).

Browser storage options in Manifest V3:

- `storage.local`: 10 MB unless the extension has `unlimitedStorage`.
- `storage.session`: 10 MB, in memory, cleared on restart, reload, update or
  disable, and hidden from content scripts by default.
- IndexedDB: available in extension pages.

A Chrome service worker can be killed after 30 s idle, so durable state
cannot live in globals.

## Decision drivers

- Privacy by default: no listening history and no telemetry unless an explicit
  decision says otherwise.
- No backend to build, secure, pay for or comply with in the MVP.
- Respect content licensing and provider retention rules.
- State must survive worker suspension.

## Considered options

1. **Local-first: all processing and storage on the user's device (chosen).**
   - Pros: no server attack surface; no personal data leaves the device;
     works offline with local lyrics; simplest compliance posture.
   - Cons: no cross-device sync; no shared lyrics corrections; the user must
     supply lyrics or use authorized sources.
2. **Thin backend** for lyrics lookup, caching and account sync.
   - Pros: better lyric coverage; cross-device settings.
   - Cons: operating cost; holds personal listening data; lyrics licensing
     liability on our servers; a new threat surface; the directive rules out a
     mandatory backend.
3. **Optional sync through browser-native sync** (`storage.sync`).
   - Pros: no server of our own.
   - Cons: tight quotas; data crosses to the browser vendor; a privacy
     trade-off that should be opt-in. Kept as a future option, not a default.

## Decision

Adopt option 1.

- **Processing**: parsing, matching and synchronization run locally (Rust/WASM
  core, ADR-0004).
- **Settings**: versioned schema in `storage.local`, with migrations covered
  by tests (Phase 3). Unknown or corrupted data falls back to defaults and is
  never trusted blindly.
- **Session and ephemeral state**: `storage.session` for state that has to
  survive worker suspension but not a browser restart, plus explicit recovery
  on wake-up.
- **User lyrics files**: stored locally only, with size limits enforced by the
  parser. They are never uploaded.
- **Provider caches**: only what the provider's terms allow, with explicit
  TTLs. Spotify content is held only in memory and only as long as strictly
  necessary.
- **No listening history, no analytics, no remote telemetry** by default.
  Adding any of these requires a new ADR and an opt-in consent flow.
- **Deletion**: a user-facing "delete all data" action and per-provider
  "disconnect" that wipes the credentials and data tied to that provider.

## Consequences

### Positive

- A minimal privacy and regulatory footprint, and a strong user-trust story.
- The Firefox `data_collection_permissions` declaration can honestly be
  `"none"` while no data leaves the device (verify per release).
- No infrastructure to run.

### Negative

- Lyrics coverage depends on what users supply or on authorized providers.
- No cross-device continuity.
- Storage quotas (10 MB) cap how many local lyrics files can be kept. IndexedDB
  may be needed for large libraries.

### Risks and mitigations

- *Storage corruption or schema drift*: versioned schemas, migration tests,
  and safe defaults.
- *Accidental persistence of personal data*: a threat-model review per
  feature; the logging rules in ADR-0010 forbid logging identifiers and lyrics.

## Compliance and verification

- Migration and corrupted-storage tests (Phase 3 backlog).
- The Firefox data-collection declaration is reviewed at each release.
- [Threat model](../security/threat-model.md) entries for storage and privacy.

## Revisit triggers

- Users need cross-device sync and accept an opt-in trade-off.
- An authorized lyrics provider requires server-side mediation.
- Storage quotas are hit in realistic usage.

## References

- [Threat model](../security/threat-model.md)
- [Spotify compliance](../compliance/spotify.md)
- ADR-0009, ADR-0010
