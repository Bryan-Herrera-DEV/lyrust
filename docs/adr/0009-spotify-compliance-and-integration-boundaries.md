# ADR-0009: Spotify Compliance and Integration Boundaries

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

Spotify is the intended first playback provider. On 2026-12-03 we checked the
official sources; the details and URLs are in
[Spotify compliance](../compliance/spotify.md).

- **Developer Policy** (effective 15 May 2025) forbids synchronizing sound
  recordings with any visual media. **Spotify's Compliance Tips explicitly
  list "Syncing sound recordings accessed via the Spotify Platform with other
  recordings, lyrics, or video" as not allowed.** Both player endpoint pages
  carry a "Do not synchronize Spotify content" note.
- **Developer Terms v10** (15 May 2025):
  - "Spotify Content" includes lyrics and metadata.
  - Spotify Content must not be cached indefinitely; only temporary caching
    that is strictly necessary is allowed.
  - The client ID is a Security Code that must not be disclosed.
  - A privacy policy, an end-user agreement and deletion on disconnect are
    required.
- **Access model**:
  - Development mode allows up to 5 allowlisted users, the app owner needs
    Premium, and it is described as for "personal projects for non-commercial
    use".
  - Since 15 May 2025, extended quota is available only to organizations: a
    registered business, a launched service, at least 250k MAU.
- **Endpoints**: `GET /v1/me/player` (scope `user-read-playback-state`) and
  `GET /v1/me/player/currently-playing` (scope `user-read-currently-playing`)
  remain available. Rate limits are enforced with 429 responses and
  `Retry-After`.
- **OAuth**:
  - Redirect URIs must use HTTPS or a loopback address (`127.0.0.1` or
    `[::1]`); `localhost` is not allowed. This is enforced for all apps since
    27 Nov 2025.
  - Access tokens last 1 hour.
  - Refresh tokens expire 6 months after authorization (since 18 Jun 2026),
    and refreshing does not extend that.
  - A PKCE refresh may not return a new refresh token.
  - Whether `https://<id>.chromiumapp.org/` and `*.extensions.allizom.org`
    redirects are accepted is **unverified**.
- **Lyrics**: Spotify has no public lyrics API.

The core product feature, lyrics timed to Spotify playback, appears to be
exactly what Spotify prohibits, and technical separation of providers does
not create authorization.

## Decision drivers

- Legal and platform compliance outranks feature scope.
- No reverse engineering, cookies, private endpoints or DRM circumvention,
  ever.
- Keep the product viable through compliant providers.
- Compliance state must be auditable in code, not tribal knowledge.

## Considered options

1. **Compliance-gated integration: Spotify lyrics sync disabled by default
   behind a capability that requires documented written authorization
   (chosen).**
   - Pros: compliant; keeps the architecture ready if authorization is
     obtained; auditable.
   - Cons: Spotify sync, the headline use case, is unavailable for now.
2. **Ship Spotify sync arguing that user-supplied lyrics are not "Spotify
   Content".**
   - Pros: delivers the feature.
   - Cons: contradicts the Compliance Tips wording; risks app revocation and
     store takedowns; unacceptable.
3. **Drop Spotify entirely.**
   - Pros: removes the risk.
   - Cons: forecloses an authorized path (for example a partnership or
     written permission) and metadata-only uses that might be allowed.

## Decision

Adopt option 1.

- **Mock and local providers are the only playback sources** until this ADR
  is superseded.
- **`spotify_lyrics_sync` capability: off by default and with no UI toggle.**
  Enabling it requires a superseding ADR that references Spotify's written
  authorization. It must never be enabled by configuration alone.
- **Spotify metadata access** (currently playing track, for display with
  attribution) is a *separate* capability with its own compliance review.
  It is not implied by, and does not imply, lyrics sync.
- **Phase 4 begins with a compliance gate**: re-verify the Policy, Terms,
  quota rules and OAuth rules; get answers to the open questions below; and
  record the outcome before writing any Spotify code.
- If OAuth is ever implemented:
  - Authorization Code with PKCE S256, minimal scopes, and `state`
    validation.
  - Exact redirect URI registration, and no client secret in any artifact.
  - Single-flight token refresh, re-authentication on `invalid_grant`, and
    `Retry-After`-aware bounded backoff with jitter.
  - Tokens are kept in the background context only and never logged
    (ADR-0010).
- **Never**:
  - Inject UI into or read the DOM of `open.spotify.com`.
  - Control playback (that would make Lyrust a Streaming SDA).
  - Send Spotify metadata to third-party lyrics services.
  - Build listening history.
  - Monetize Spotify-derived features.
  - Commit a shared client ID.

**Open questions for Spotify** (written answers required):

1. Does showing user-supplied lyrics timed to `progress_ms` count as
   prohibited "syncing… lyrics"?
2. Does a lyrics overlay "replicate a core user experience", given that
   Spotify has its own lyrics feature?
3. Is a bring-your-own-client-ID model acceptable for a public extension?
   Who is then the developer of record?
4. Are `chromiumapp.org` and `allizom.org` redirect URIs accepted?
5. May Lyrust offer other playback sources alongside Spotify, given the "no
   integration with content from another service" clause?

## Consequences

### Positive

- Lyrust stays within platform rules, and the decision trail is explicit.
- The provider architecture (ADR-0007) is exercised by compliant providers
  first.

### Negative

- The flagship Spotify use case is blocked, possibly indefinitely. Product
  value depends on local files and other authorized sources.
- Development mode limits (5 users, Premium owner) would cap even
  metadata-only use without extended quota, which an individual cannot
  obtain.

### Risks and mitigations

- *Someone enables the capability "temporarily"*: there is no runtime toggle;
  enabling requires a code change, a superseding ADR and review.

## Compliance and verification

- Phase 4 entry criterion: a compliance review recorded in
  [Spotify compliance](../compliance/spotify.md).
- Review checklist: no Spotify host permissions, no requests to Spotify
  endpoints, and no capability flips without an ADR reference.

## Revisit triggers

- Written authorization from Spotify, or a Policy or Terms revision.
- Spotify publishes an official lyrics or sync program.
- A different authorized playback API becomes available.

## References

- [Spotify compliance](../compliance/spotify.md)
- [Threat model](../security/threat-model.md)
- ADR-0007, ADR-0010

## Decision update 2026-12-03: authorization asserted, integration built

**Trigger.** On 2026-12-03 the product owner stated in writing (project chat)
that Spotify has authorized Lyrust's use case and asked for the integration to
be built. The authorization document itself is **not yet on file**. Attaching
its reference (date, Spotify contact or ticket, scope, the client ID it covers,
quota mode) to [Spotify compliance](../compliance/spotify.md) §0 is a release
blocker (backlog P4-0).

**What changed.**

| Before | Now (v0.1.0) |
| --- | --- |
| No Spotify code, no Spotify host permissions | Background adapter with Authorization Code + PKCE (S256), `host_permissions` for `accounts.spotify.com` and `api.spotify.com` only |
| `spotify_lyrics_sync` capability off with no toggle | Synchronization of **user-supplied** LRC files to Spotify playback is enabled, on the strength of the product owner's statement |

**Unchanged boundaries.** These still hold regardless of authorization:

- Read-only scope `user-read-currently-playing`; no playback control.
- No lyrics from Spotify (there is no public API) and no scraping. Lyrics come
  only from files the user loads.
- Spotify metadata stays in memory. Only the track URI is used as the local
  key for the user's own lyrics file. No listening history, no third-party
  transfer, no telemetry.
- No private endpoints, cookies, DOM access to the Spotify player, or audio
  access.
- Client ID supplied per installation (options page or build-time variable),
  never committed.

**If the written authorization does not cover this scope**, revert to the
original decision by removing the Spotify adapter and its host permissions
before any public release.
