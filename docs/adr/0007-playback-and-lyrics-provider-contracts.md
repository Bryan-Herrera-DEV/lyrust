# ADR-0007: Playback and Lyrics Provider Contracts

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Lyrust needs "what is playing and where" from playback providers and "what
are the lyrics" from lyrics providers. Spotify is the intended first playback
provider, but its use is blocked or restricted by ADR-0009. Until then the
system must be fully usable and testable with a deterministic mock playback
provider and a local lyrics provider (user-supplied LRC files). Providers run
in the browser, where async is single-threaded and futures are not `Send`.
The same contracts must also stay compatible with a future native host (out of
scope now).

## Decision drivers

- Adding a provider must not change the domain (ADR-0002).
- Provider-specific data (DTOs, JSON) must never leak inward.
- Behaviour must be deterministic in tests; every provider is testable in
  isolation.
- Work for an obsolete track must be cancellable.
- The contracts must work on WASM and native without forcing `Send`/`Sync`.

## Considered options

1. **Rust port traits with capability descriptors and adapter-side DTO
   mapping (chosen).**
   - Pros: compile-time contracts; capabilities make feature gating explicit;
     the domain stays clean; contract tests can be reused across providers.
   - Cons: async traits on WASM need care (no `Send` bound); some boilerplate.
2. **Dynamic plugin protocol** (providers as JS modules speaking JSON
   messages).
   - Pros: third parties could add providers without rebuilding.
   - Cons: no remote code is allowed in extensions anyway; weaker typing; a
     harder security review.
3. **No abstraction: Spotify-first concrete integration.**
   - Pros: fastest path to a demo.
   - Cons: blocked by compliance (ADR-0009); untestable without network
     access; locks the domain to one vendor.

## Decision

Adopt option 1. The ports are defined in `lyrust-ports` (Phase 1):

- `PlaybackProvider`: produces timestamped `PlaybackSnapshot`s (track,
  position, rate, state, monotonic capture time) and lifecycle events
  (connected, disconnected, degraded).
- `LyricsProvider`: resolves a track to a `LyricsDocument` (or "not found",
  "unauthorized", "unavailable") with `LyricsSource` attribution, license
  metadata and cache restrictions.
- `MonotonicClock`: injectable time source (ADR-0008).
- `SettingsRepository`, `CredentialStore`: storage abstractions (ADR-0003,
  ADR-0010).
- `HttpTransport`, `ObservabilitySink`: added only when an adapter actually
  needs them.

Contract rules:

- **Capabilities**: each provider declares `ProviderCapabilities` (for
  example `playback_state`, `position_reporting`, `synced_lyrics`,
  `word_timing`, `requires_auth`). The application layer gates features on
  capabilities, never on provider identity. Compliance switches (ADR-0009)
  are capabilities that are off by default.
- **Identity**: `ProviderId` is a validated lowercase slug and `TrackId` is
  provider-scoped and opaque. Both already exist in `lyrust-domain`.
- **DTO isolation**: adapters own their wire types and map them to domain
  types at the edge. Raw JSON never crosses into application code.
- **Errors**: typed error categories (unavailable, unauthorized,
  rate-limited with retry-after, invalid data, cancelled), with no
  stringly-typed failures.
- **Cancellation and staleness**: each request carries a generation or
  cancellation token. Results for a superseded track are discarded
  (ADR-0008).
- **Async without `Send`**: port futures are not required to be `Send`. The
  native harness may add `Send` wrappers later; browser-only adapters must
  never pay that cost.
- **First implementations**: `MockPlaybackProvider` (scripted, deterministic,
  clock-driven) and `LocalLyricsProvider` (LRC files supplied by the user).

## Consequences

### Positive

- The full product loop can be built and tested without Spotify.
- Compliance gates are expressed as data (capabilities), so they can be
  audited.
- Shared contract test suites run against every adapter.

### Negative

- Without `Send` bounds, a future multi-threaded native host must adapt.
- Capability modelling has to evolve carefully; adding capabilities is a
  contract change.

### Risks and mitigations

- *Leaky abstractions shaped by Spotify's API*: design the ports from the mock
  and local providers first and review them against Spotify's documented
  responses only as data shapes.

## Compliance and verification

- Phase 1: provider contract tests (shared suite) for the mock and local
  providers; `cargo xtask arch` keeps adapters out of the domain.
- The provider contracts document is written in Phase 1 alongside the traits.

## Revisit triggers

- A second real playback provider exposes a need the ports cannot express.
- The native harness comes back into scope and needs `Send` futures.

## References

- [Architecture overview](../architecture/overview.md)
- [Spotify compliance](../compliance/spotify.md)
- [Backlog](../roadmap/backlog.md)
- ADR-0002, ADR-0008, ADR-0009
