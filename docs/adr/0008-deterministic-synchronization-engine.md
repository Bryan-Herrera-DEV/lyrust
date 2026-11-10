# ADR-0008: Deterministic Synchronization Engine

- Status: Proposed
- Date: 2026-12-03
- Deciders: Lyrust maintainers (pending review)

## Context

The synchronization engine decides which lyric line (and, later, which word)
is active right now. Inputs arrive sparsely and unreliably: provider snapshots
come from polling or events, and may arrive late, out of order, stale, or
after a track change. Rendering wants a smooth 60 FPS. The proposed budgets
are 100 ms accuracy under controlled conditions and under 2 ms p95 processing
time. These are not yet measured. The engine must run identically in the
browser (WASM) and in native tests, with no wall clock, no browser and no
network.

## Decision drivers

- Determinism: same inputs give the same outputs, in any environment.
- Testability: time is a parameter, not an ambient global.
- Correctness under hostile timing: stale results, seeks, pauses,
  reconnections.
- Bounded, allocation-free hot path.
- No external polling at render frequency.

## Considered options

1. **A pure Rust state machine driven by snapshots plus an injected monotonic
   clock (chosen).**
   - Pros: fully deterministic; property-testable; one implementation for
     every platform.
   - Cons: the boundary must deliver clock readings; render interpolation in
     the UI must not re-implement the rules.
2. **Wall-clock timers in TypeScript** (setTimeout per line).
   - Pros: simple to start.
   - Cons: drifts under throttling and tab suspension; not deterministic;
     duplicates logic outside the core (forbidden by ADR-0001).
3. **Poll the provider at render frequency.**
   - Pros: "always fresh".
   - Cons: violates rate limits and provider terms (ADR-0009); wastes battery;
     the network is still too slow for 60 FPS.

## Decision

Adopt option 1 with these binding principles. The exact algorithms are
specified in the Phase 1 synchronization specification.

1. **Injectable monotonic clock**: the engine never reads time itself. A
   `MonotonicClock` port (ADR-0007) supplies readings. Tests use a manual
   clock. Wall-clock time is never used for elapsed-time arithmetic.
2. **Position estimation**: `estimated = snapshot.position +
   (now − snapshot.captured_at) × snapshot.rate + offset`. It is clamped to
   `[0, duration]` when the duration is known and frozen while paused or
   stopped. Manual `SyncOffset` may be negative.
3. **Generation IDs**: every track change, seek and reconnection increments a
   generation. Asynchronous results (lyrics fetches, snapshots) carry the
   generation they were requested under, and results from an older
   generation are discarded. Out-of-order snapshots older than the current
   one are ignored.
4. **Active-line selection by binary search** over a canonical, sorted
   `LyricsDocument` (O(log n)). Duplicate timestamps, empty documents,
   unsynchronized lyrics and lines before the first timestamp have defined
   results.
5. **Separate cadences**: provider refresh cadence (seconds, rate-limit and
   `Retry-After` aware) is independent of the render cadence (frames).
   Rendering asks "what is active at time T", which costs no I/O.
6. **Explicit integer time units**: no floating-point positions in domain
   state. Every time type is a newtype with a documented unit. Overflow,
   underflow and negative offsets have defined behaviour (checked or
   saturating per operation), and property tests cover it.
7. **Staleness and drift**: snapshots carry age. Beyond a threshold the
   engine reports a degraded state instead of extrapolating forever. Drift
   corrections are applied smoothly or snapped according to the
   specification, never silently ignored.

**Open Phase 1 decision: the time representation.**

| Option | Pros | Cons |
| --- | --- | --- |
| `u64`/`i64` **milliseconds** | matches LRC (cs/ms) and provider `progress_ms`; simple; ample range | the sub-ms remainder of `performance.now()` is truncated, so error accumulates across many small elapsed deltas unless the code always measures from the snapshot instant |
| `u64`/`i64` **microseconds** | no practical rounding error; future word-level timing headroom | conversions at every boundary; easy unit mix-ups if the newtypes are not airtight |

The specification must choose one and document rounding rules at the
boundaries.

## Consequences

### Positive

- Every timing scenario becomes a fast, reproducible unit or property test.
- Race conditions from stale async results are excluded by construction.
- Rendering is cheap and does no I/O.

### Negative

- The UI must call into the engine (or apply its published interpolation
  contract) per frame. Boundary cost has to be measured (ADR-0004).
- Strict newtypes add some verbosity.

### Risks and mitigations

- *The budgets prove unrealistic*: Criterion benchmarks and a documented
  reference environment come before any optimization (Phase 1).

## Compliance and verification

- Phase 1: deterministic clock-based tests (play, pause, resume, stop, seek,
  track change, reconnection, stale and out-of-order events), `proptest`
  invariants (monotonic active index during steady playback, no panic on
  overflow), Criterion benchmarks, and line coverage of at least 90%.

## Revisit triggers

- Measured accuracy or latency misses the budgets on the reference
  environment.
- Word-level synchronization needs a finer time resolution than the one
  chosen.

## References

- [Architecture overview](../architecture/overview.md)
- [Quality gates](../engineering/quality-gates.md)
- [Backlog](../roadmap/backlog.md)
- ADR-0004, ADR-0007
