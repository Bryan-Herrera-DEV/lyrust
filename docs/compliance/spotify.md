# Spotify compliance assessment

Status: **Initial assessment, Phase 0** (2026-12-03). Not legal advice.
Decision record: [ADR-0009](../adr/0009-spotify-compliance-and-integration-boundaries.md).

The official pages listed in §6 were read on 2026-12-03. Re-verify them
before any Phase 4 work: Spotify changed its developer rules several times in
2025–2026.

## 0. Authorization status (2026-12-03)

| Item | Status |
| --- | --- |
| Product owner statement | "Spotify ya dio permiso" (Spotify has already given permission), received 2026-12-03 |
| Written authorization on file | **Pending.** Reference not yet provided |
| Scope covered (lyrics sync? quota mode? client ID?) | **Unknown until the document is on file** |
| Integration state | Built in v0.1.0 (ADR-0009, decision update 2026-12-03), with the boundaries in §4 |
| Release gate | Public store distribution is blocked until the reference is recorded here and the privacy policy and end-user terms exist (backlog P4-0, P4-5) |

Sections 1–5 below remain the baseline assessment of the **public** rules.
They are what applies if the written authorization does not cover this use.

## 1. Conclusion (baseline, without a specific authorization)

**Spotify prohibits the core use case of a Spotify-driven lyrics overlay.**
Spotify's Compliance Tips list, as a use that is not allowed:

> "Syncing sound recordings accessed via the Spotify Platform with other recordings, lyrics, or video."

Consequences for Lyrust:

1. **Live Spotify lyrics synchronization stays disabled.** It is not built and
   cannot be switched on by configuration. Enabling it needs documented,
   written authorization from Spotify plus an ADR update.
2. The synchronization engine is developed and tested with the **mock
   playback provider**, original fixtures and user-supplied, authorized LRC
   files.
3. Phase 4 starts with a **compliance gate**: written answers to the open
   questions in §5 are needed before any Spotify code is merged.

## 2. Rules that apply

| Topic | Rule (paraphrased, with source) | Impact on Lyrust |
| --- | --- | --- |
| Synchronization | Policy §III: do not synchronize sound recordings with visual media. Compliance Tips explicitly include **lyrics**. Endpoint pages carry the note "Do not synchronize Spotify content". | Blocks Spotify-timed lyrics. |
| Replicating Spotify features | Policy §III: do not replicate or attempt to replace a core user experience; apps must add independent value. | Spotify ships its own lyrics, so an overlay may count as replicating it. **Open question.** |
| Mixing services | Policy §III: no integration with streams or content from another service; no transferring data to another service. | Track metadata must never be sent to third-party lyrics services. Multi-provider positioning needs review. |
| Content definition | Terms v10 (effective 15 May 2025): "Spotify Content" includes song lyrics and metadata. | Lyrics Spotify displays are Spotify Content; Lyrust never reads them. |
| Caching | Terms §IV: cache only what is strictly necessary; metadata and cover art only temporarily; never indefinitely. | Metadata held in memory only. No persistent history. |
| Call volume | Terms §IV: no excessive service calls. | Polling cadence is decoupled from rendering (ADR-0008); `Retry-After` is honored. |
| Client ID | Terms §VI: the client ID is a "Security Code"; embed it securely and do not disclose it. | Shipping a shared client ID in an open-source extension conflicts with this. **Open question.** |
| User-facing obligations | Terms §V and Policy §I: privacy policy shown before install, end-user terms, disconnect control that deletes the user's data. | Needed before any Spotify release. Already in the PRD. |
| Attribution | Policy §II: attribute content to Spotify and link back to it. | Required wherever Spotify metadata is shown. |
| Commercial use | Policy §IV: no commercial use for Streaming SDAs (apps that control playback). | Lyrust must not control playback (no seek-on-click). |
| Audience | Policy: products must not target children. | Product positioning. |
| Naming | Policy §VI: an app name must not start with "Spot". | "Lyrust" complies. |

## 3. Access model (2026)

| Aspect | Current rule |
| --- | --- |
| Development mode | Up to 5 users, each on the app's allowlist. The app owner needs Premium. Spotify describes it as for "personal projects for non-commercial use by individual developers" (blog, 6 Feb 2026). New apps since 11 Feb 2026 get a reduced endpoint set. |
| Extended quota | Since 15 May 2025, organizations only, with a registered business, a launched service and at least 250k MAU. |
| Endpoints of interest | `GET /v1/me/player` (scope `user-read-playback-state`) and `GET /v1/me/player/currently-playing` (scope `user-read-currently-playing`). Both are still available in development mode per the February 2026 changelog. |
| Rate limits | Rolling 30-second window. HTTP 429 with `Retry-After` in seconds; `QUOTA_EXCEEDED` in development mode. |
| OAuth | Authorization Code with PKCE. Redirect URIs must use HTTPS or a loopback address (`127.0.0.1` / `[::1]`, never `localhost`); enforced since 27 Nov 2025. Access tokens last 1 hour. Refresh tokens expire 6 months after authorization (since 18 Jun 2026) and refreshing does not extend them. A PKCE refresh may or may not return a new refresh token. |
| Lyrics | No public lyrics API exists. |

**Practical consequence:** under development mode, a public extension cannot
serve the general public. Extended quota is out of reach for an individual or
early-stage project. Even a compliant metadata-only integration would only
work for up to 5 allowlisted users per client ID.

## 4. Engineering controls (implemented in v0.1.0)

- **Explicit enablement.** Synchronization against Spotify playback was turned
  on by an ADR update that records the product owner's statement, not by
  configuration (ADR-0009, decision update 2026-12-03).
- **User-initiated connection.** Nothing contacts Spotify until the user saves
  a client ID and clicks Connect. Disconnect deletes the tokens.
- **Minimum scope.** Only `user-read-currently-playing`, never
  playback-control scopes.
- **No third-party transfer.** Spotify metadata never leaves the device and is
  never used to query external lyrics services.
- **No persistence of Spotify content.** Track titles, artists, position and
  album stay in memory and are never written to storage. The only persisted
  Spotify value is the track URI, used as the key for a lyrics file **the
  user** loaded for that track; deleting the file or all data removes it.
  Confirm this against the written authorization.
- **Attribution.** The lyrics window links back to the track on Spotify, and
  the options page states the source and the trademark.
- **Forbidden techniques** (never, regardless of authorization): private
  endpoints, session cookies, internal tokens, reading or modifying the
  open.spotify.com DOM, audio interception, DRM circumvention.

## 5. Open questions requiring Spotify's written answer

1. Does displaying **user-supplied** lyrics, timed to `progress_ms` read
   through the Web API, count as prohibited synchronization? Spotify's wording
   suggests it does. *Blocking.*
2. Does a third-party lyrics overlay "replicate a core user experience",
   given that Spotify ships its own lyrics?
3. Can an open-source extension use a per-user (bring-your-own) client ID?
   Who is then the developer of record, and is distribution through public
   stores allowed?
4. Are extension redirect URIs (`https://<id>.chromiumapp.org/`, Firefox
   `*.extensions.allizom.org`) accepted? *Unverified; needs a dashboard test.*
5. Can Lyrust support other playback sources alongside Spotify, given the
   "content from another service" restriction?

Not reviewed: an August 2026 Spotify blog post mentions a local WebSocket API
("Soloist") with playback events. Its terms were not assessed.

## 6. Sources (read 2026-12-03)

- Developer Policy, effective 15 May 2025: <https://developer.spotify.com/policy>
- Compliance Tips: <https://developer.spotify.com/compliance-tips>
- Developer Terms v10, effective 15 May 2025: <https://developer.spotify.com/terms>
- Quota modes: <https://developer.spotify.com/documentation/web-api/concepts/quota-modes>
- Developer access update, 6 Feb 2026: <https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security>
- February 2026 changes: <https://developer.spotify.com/documentation/web-api/references/changes/february-2026>
- Extended access criteria, 15 Apr 2025: <https://developer.spotify.com/blog/2025-04-15-updating-the-criteria-for-web-api-extended-access>
- Redirect URIs: <https://developer.spotify.com/documentation/web-api/concepts/redirect_uri>
- PKCE flow: <https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow>
- Refresh token expiration, 18 Jun 2026: <https://developer.spotify.com/blog/2026-06-18-refresh-token-expiration>
- Rate limits: <https://developer.spotify.com/documentation/web-api/concepts/rate-limits>
- Scopes: <https://developer.spotify.com/documentation/web-api/concepts/scopes>
- Design guidelines: <https://developer.spotify.com/documentation/design>
