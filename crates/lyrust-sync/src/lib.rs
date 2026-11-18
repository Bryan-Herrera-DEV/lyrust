//! Deterministic lyrics synchronization engine.
//!
//! The engine never reads a clock. Callers pass [`MonotonicInstant`]s, so
//! every behavior can be reproduced in tests. Position estimation:
//!
//! ```text
//! playing: position(now) = anchor.position + max(0, now - anchor.observed_at)
//! paused:  position(now) = anchor.position
//! both:    clamped to the track duration when it is known
//! lookup = position(now) + offset        (positive offset = lyrics earlier)
//! ```
//!
//! Track changes advance a [`Generation`]. Lyrics loaded for an older
//! generation are rejected, so a late asynchronous result can never overwrite
//! the current track's state. Per-frame queries ([`SyncEngine::position_at`],
//! [`SyncEngine::active_line`], [`SyncEngine::is_stale`]) do not allocate.

use lyrust_domain::{
    LyricsDocument, LyricsKind, MediaDuration, MediaPosition, MonotonicInstant, SyncOffset, TrackId,
};

/// While playing, an anchor older than this is considered stale (degraded).
pub const STALE_AFTER: MediaDuration = MediaDuration::from_millis(10_000);

/// Identifies one track session. Wraps on overflow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Generation(u32);

impl Generation {
    /// Creates a generation from its numeric value.
    #[must_use]
    pub const fn from_u32(value: u32) -> Self {
        Self(value)
    }

    /// Numeric value.
    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// Lyrics were produced for a track session that is no longer current.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("lyrics belong to a previous track session")]
pub struct StaleGeneration;

/// Result of [`SyncEngine::apply_snapshot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotOutcome {
    /// The snapshot became the new playback anchor.
    Applied,
    /// The snapshot was observed before the current anchor and was ignored.
    IgnoredOutOfOrder,
    /// The snapshot is for a different track and was ignored.
    IgnoredOtherTrack,
}

#[derive(Debug, Clone, Copy)]
struct Anchor {
    position: MediaPosition,
    observed_at: MonotonicInstant,
    playing: bool,
    duration: Option<MediaDuration>,
}

/// Synchronizes one lyrics document with playback snapshots.
#[derive(Debug, Clone, Default)]
pub struct SyncEngine {
    track: Option<TrackId>,
    generation: Generation,
    lyrics: Option<LyricsDocument>,
    anchor: Option<Anchor>,
    offset: SyncOffset,
}

impl SyncEngine {
    /// Creates an engine with no track.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current track, if any.
    #[must_use]
    pub const fn track(&self) -> Option<&TrackId> {
        self.track.as_ref()
    }

    /// Current generation.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// Makes `track` current. The same track keeps its generation and state;
    /// a different track starts a new generation and clears lyrics and
    /// playback. The offset is kept (it is a user preference).
    pub fn set_track(&mut self, track: TrackId) -> Generation {
        if self.track.as_ref() != Some(&track) {
            self.generation = self.generation.next();
            self.track = Some(track);
            self.lyrics = None;
            self.anchor = None;
        }
        self.generation
    }

    /// Forgets the track, its lyrics and playback; pending lyrics loads become
    /// stale.
    pub fn clear(&mut self) {
        self.generation = self.generation.next();
        self.track = None;
        self.lyrics = None;
        self.anchor = None;
    }

    /// Loads lyrics for the session identified by `generation`.
    ///
    /// # Errors
    ///
    /// Returns [`StaleGeneration`] when `generation` is not current or no
    /// track is set; the engine is left unchanged.
    pub fn load_lyrics(
        &mut self,
        generation: Generation,
        lyrics: LyricsDocument,
    ) -> Result<(), StaleGeneration> {
        if generation != self.generation || self.track.is_none() {
            return Err(StaleGeneration);
        }
        self.lyrics = Some(lyrics);
        Ok(())
    }

    /// Removes the current lyrics, keeping track and playback.
    pub fn clear_lyrics(&mut self) {
        self.lyrics = None;
    }

    /// Current lyrics, if any.
    #[must_use]
    pub const fn lyrics(&self) -> Option<&LyricsDocument> {
        self.lyrics.as_ref()
    }

    /// Applies an authoritative playback snapshot observed at `observed_at`.
    ///
    /// Snapshots for another track are ignored. Snapshots observed strictly
    /// before the current anchor are ignored as out of order; equal instants
    /// replace the anchor.
    pub fn apply_snapshot(
        &mut self,
        track: &TrackId,
        position: MediaPosition,
        playing: bool,
        duration: Option<MediaDuration>,
        observed_at: MonotonicInstant,
    ) -> SnapshotOutcome {
        if self.track.as_ref() != Some(track) {
            return SnapshotOutcome::IgnoredOtherTrack;
        }
        if self
            .anchor
            .is_some_and(|anchor| observed_at < anchor.observed_at)
        {
            return SnapshotOutcome::IgnoredOutOfOrder;
        }
        self.anchor = Some(Anchor {
            position,
            observed_at,
            playing,
            duration,
        });
        SnapshotOutcome::Applied
    }

    /// Sets the manual synchronization offset.
    pub fn set_offset(&mut self, offset: SyncOffset) {
        self.offset = offset;
    }

    /// Current manual synchronization offset.
    #[must_use]
    pub const fn offset(&self) -> SyncOffset {
        self.offset
    }

    /// Estimated playback position at `now`, or `None` without a snapshot.
    #[must_use]
    pub fn position_at(&self, now: MonotonicInstant) -> Option<MediaPosition> {
        let anchor = self.anchor?;
        let position = if anchor.playing {
            anchor
                .position
                .saturating_add(now.saturating_duration_since(anchor.observed_at))
        } else {
            anchor.position
        };
        Some(match anchor.duration {
            Some(duration) => position.clamp_to(duration),
            None => position,
        })
    }

    /// Index of the active line at `now`.
    ///
    /// `None` when there are no lyrics, the lyrics are unsynced, the position
    /// is unknown, or the lookup position is before the first line. With
    /// duplicate timestamps the last line of the equal group is active.
    #[must_use]
    pub fn active_line(&self, now: MonotonicInstant) -> Option<usize> {
        let lyrics = self.lyrics.as_ref()?;
        if lyrics.kind() != LyricsKind::Synced {
            return None;
        }
        let lookup = self.position_at(now)?.saturating_offset(self.offset);
        let after = lyrics
            .lines()
            .partition_point(|line| line.start().is_some_and(|start| start <= lookup));
        after.checked_sub(1)
    }

    /// Whether playback is running on an anchor older than [`STALE_AFTER`].
    #[must_use]
    pub fn is_stale(&self, now: MonotonicInstant) -> bool {
        self.anchor.is_some_and(|anchor| {
            anchor.playing && now.saturating_duration_since(anchor.observed_at) > STALE_AFTER
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyrust_domain::LyricsMetadata;
    use proptest::prelude::*;

    fn ms(value: u64) -> MediaPosition {
        MediaPosition::from_millis(value)
    }

    fn at(value: u64) -> MonotonicInstant {
        MonotonicInstant::from_millis(value)
    }

    fn track(id: &str) -> TrackId {
        TrackId::new(id).unwrap()
    }

    /// Lines at 1 s, 2 s, 2 s (duplicate), 4 s.
    fn doc() -> LyricsDocument {
        LyricsDocument::synced(
            vec![
                (ms(1_000), "one".to_owned()),
                (ms(2_000), "two-a".to_owned()),
                (ms(2_000), "two-b".to_owned()),
                (ms(4_000), "four".to_owned()),
            ],
            LyricsMetadata::default(),
        )
    }

    fn engine_with(id: &str) -> SyncEngine {
        let mut engine = SyncEngine::new();
        let generation = engine.set_track(track(id));
        engine.load_lyrics(generation, doc()).unwrap();
        engine
    }

    fn play(engine: &mut SyncEngine, id: &str, position: u64, now: u64) -> SnapshotOutcome {
        engine.apply_snapshot(&track(id), ms(position), true, None, at(now))
    }

    #[test]
    fn unknown_position_has_no_active_line() {
        let engine = engine_with("a");
        assert_eq!(engine.position_at(at(0)), None);
        assert_eq!(engine.active_line(at(0)), None);
        assert!(!engine.is_stale(at(1_000_000)));
    }

    #[test]
    fn playing_advances_with_the_clock() {
        let mut engine = engine_with("a");
        assert_eq!(
            play(&mut engine, "a", 500, 10_000),
            SnapshotOutcome::Applied
        );
        assert_eq!(engine.position_at(at(10_000)), Some(ms(500)));
        assert_eq!(engine.active_line(at(10_000)), None); // before the first line
        assert_eq!(engine.active_line(at(10_500)), Some(0));
        assert_eq!(engine.active_line(at(11_499)), Some(0));
        assert_eq!(engine.active_line(at(11_500)), Some(2)); // last of the duplicate group
        assert_eq!(engine.active_line(at(13_500)), Some(3));
        assert_eq!(engine.active_line(at(99_000)), Some(3));
    }

    #[test]
    fn pause_and_resume() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", 0, 0);
        engine.apply_snapshot(&track("a"), ms(1_200), false, None, at(1_200));
        assert_eq!(engine.position_at(at(60_000)), Some(ms(1_200)));
        assert_eq!(engine.active_line(at(60_000)), Some(0));
        assert!(
            !engine.is_stale(at(60_000)),
            "paused playback is never stale"
        );

        play(&mut engine, "a", 1_200, 70_000);
        assert_eq!(engine.position_at(at(71_000)), Some(ms(2_200)));
        assert_eq!(engine.active_line(at(71_000)), Some(2));
    }

    #[test]
    fn seek_forward_and_backward() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", 0, 0);
        play(&mut engine, "a", 4_500, 100);
        assert_eq!(engine.active_line(at(100)), Some(3));
        play(&mut engine, "a", 1_100, 200);
        assert_eq!(engine.active_line(at(200)), Some(0));
    }

    #[test]
    fn out_of_order_snapshots_are_ignored() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", 3_000, 5_000);
        assert_eq!(
            play(&mut engine, "a", 100, 4_999),
            SnapshotOutcome::IgnoredOutOfOrder
        );
        assert_eq!(engine.position_at(at(5_000)), Some(ms(3_000)));
        // Equal instants replace the anchor.
        assert_eq!(play(&mut engine, "a", 100, 5_000), SnapshotOutcome::Applied);
        // A clock reading before the anchor never yields negative elapsed time.
        assert_eq!(engine.position_at(at(10)), Some(ms(100)));
    }

    #[test]
    fn snapshots_for_other_tracks_are_ignored() {
        let mut engine = engine_with("a");
        assert_eq!(
            play(&mut engine, "b", 1_000, 0),
            SnapshotOutcome::IgnoredOtherTrack
        );
        assert_eq!(engine.position_at(at(0)), None);
        let mut empty = SyncEngine::new();
        assert_eq!(
            play(&mut empty, "a", 0, 0),
            SnapshotOutcome::IgnoredOtherTrack
        );
    }

    #[test]
    fn track_change_discards_late_lyrics() {
        let mut engine = SyncEngine::new();
        let first = engine.set_track(track("a"));
        assert_eq!(
            engine.set_track(track("a")),
            first,
            "same track keeps generation"
        );
        let second = engine.set_track(track("b"));
        assert_ne!(first, second);
        assert_eq!(engine.load_lyrics(first, doc()), Err(StaleGeneration));
        assert!(engine.lyrics().is_none());
        assert_eq!(engine.load_lyrics(second, doc()), Ok(()));
        assert_eq!(engine.lyrics().map(LyricsDocument::len), Some(4));
        assert_eq!(engine.track(), Some(&track("b")));
        assert_eq!(engine.generation(), second);
    }

    #[test]
    fn track_change_resets_playback_but_keeps_offset() {
        let mut engine = engine_with("a");
        engine.set_offset(SyncOffset::from_millis(300).unwrap());
        play(&mut engine, "a", 1_000, 0);
        engine.set_track(track("b"));
        assert_eq!(engine.position_at(at(0)), None);
        assert!(engine.lyrics().is_none());
        assert_eq!(engine.offset().as_millis(), 300);
    }

    #[test]
    fn clear_makes_pending_loads_stale() {
        let mut engine = engine_with("a");
        let generation = engine.generation();
        engine.clear();
        assert_eq!(engine.track(), None);
        assert_eq!(engine.load_lyrics(generation, doc()), Err(StaleGeneration));
        assert_eq!(
            engine.load_lyrics(engine.generation(), doc()),
            Err(StaleGeneration),
            "no track set"
        );
    }

    #[test]
    fn offsets_shift_the_lookup_position() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", 900, 0);
        assert_eq!(engine.active_line(at(0)), None);
        engine.set_offset(SyncOffset::from_millis(100).unwrap());
        assert_eq!(engine.active_line(at(0)), Some(0), "positive = earlier");
        engine.set_offset(SyncOffset::from_millis(-1_000).unwrap());
        assert_eq!(engine.active_line(at(1_000)), None, "negative = later");
        assert_eq!(engine.active_line(at(1_100)), Some(0));
        // The offset never changes the estimated playback position itself.
        assert_eq!(engine.position_at(at(1_100)), Some(ms(2_000)));
    }

    #[test]
    fn position_is_clamped_to_duration() {
        let mut engine = engine_with("a");
        let duration = Some(MediaDuration::from_millis(3_000));
        engine.apply_snapshot(&track("a"), ms(2_500), true, duration, at(0));
        assert_eq!(engine.position_at(at(10_000)), Some(ms(3_000)));
        engine.apply_snapshot(&track("a"), ms(9_000), false, duration, at(10_000));
        assert_eq!(engine.position_at(at(10_000)), Some(ms(3_000)));
    }

    #[test]
    fn empty_and_unsynced_documents_have_no_active_line() {
        let mut engine = SyncEngine::new();
        let generation = engine.set_track(track("a"));
        engine
            .load_lyrics(
                generation,
                LyricsDocument::synced(vec![], LyricsMetadata::default()),
            )
            .unwrap();
        play(&mut engine, "a", 5_000, 0);
        assert_eq!(engine.active_line(at(0)), None);

        engine
            .load_lyrics(
                generation,
                LyricsDocument::unsynced(vec!["x".to_owned()], LyricsMetadata::default()),
            )
            .unwrap();
        assert_eq!(engine.active_line(at(0)), None);

        engine.clear_lyrics();
        assert!(engine.lyrics().is_none());
        assert_eq!(engine.position_at(at(0)), Some(ms(5_000)));
    }

    #[test]
    fn staleness_is_detected_only_while_playing() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", 0, 1_000);
        assert!(!engine.is_stale(at(11_000)));
        assert!(engine.is_stale(at(11_001)));
        play(&mut engine, "a", 10_001, 11_001);
        assert!(!engine.is_stale(at(11_001)));
    }

    #[test]
    fn arithmetic_saturates_near_u64_max() {
        let mut engine = engine_with("a");
        play(&mut engine, "a", u64::MAX - 10, 0);
        assert_eq!(engine.position_at(at(u64::MAX)), Some(ms(u64::MAX)));
        engine.set_offset(SyncOffset::from_millis(600_000).unwrap());
        assert_eq!(engine.active_line(at(u64::MAX)), Some(3));
        assert!(engine.is_stale(at(u64::MAX)));
    }

    #[test]
    fn generation_wraps_without_panicking() {
        let wrapped = Generation::from_u32(u32::MAX).next();
        assert_eq!(wrapped.as_u32(), 0);
        assert_eq!(
            StaleGeneration.to_string(),
            "lyrics belong to a previous track session"
        );
    }

    proptest! {
        #[test]
        fn active_line_never_moves_backwards_while_playing(
            starts in proptest::collection::vec(0u64..100_000, 0..50),
            anchor_position in 0u64..100_000,
            observed_at in 0u64..1_000_000,
            offset in -600_000i64..=600_000,
            mut nows in proptest::collection::vec(0u64..2_000_000, 2..20),
        ) {
            let mut engine = SyncEngine::new();
            let generation = engine.set_track(track("p"));
            let lines = starts.iter().map(|s| (ms(*s), String::new())).collect();
            engine
                .load_lyrics(generation, LyricsDocument::synced(lines, LyricsMetadata::default()))
                .unwrap();
            engine.set_offset(SyncOffset::from_millis(offset).unwrap());
            engine.apply_snapshot(&track("p"), ms(anchor_position), true, None, at(observed_at));
            nows.sort_unstable();
            let actives: Vec<Option<usize>> = nows.iter().map(|n| engine.active_line(at(*n))).collect();
            prop_assert!(actives.windows(2).all(|w| w[0] <= w[1]));
        }
    }
}
