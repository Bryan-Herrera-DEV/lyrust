//! JavaScript-facing logic without `wasm-bindgen` types, so it can be tested
//! natively. Every JS number is validated here before it reaches the domain.

use std::fmt;

use lyrust_domain::{
    LyricsKind, MediaDuration, MediaPosition, MonotonicInstant, SyncOffset, TrackId,
};
use lyrust_lyrics::{LrcError, parse_lrc};
use lyrust_sync::{Generation, SnapshotOutcome, SyncEngine};

/// Largest integer a JavaScript number represents exactly (2^53 - 1).
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// An error surfaced to JavaScript as `"<CODE>: <description>"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HarnessError {
    code: &'static str,
    message: String,
}

impl HarnessError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for HarnessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for HarnessError {}

impl From<LrcError> for HarnessError {
    fn from(error: LrcError) -> Self {
        Self::new(error.code(), error.to_string())
    }
}

/// Validates a non-negative, finite millisecond value and floors it.
pub(crate) fn millis_from_js(value: f64, what: &str) -> Result<u64, HarnessError> {
    if !value.is_finite() || value < 0.0 || value > MAX_SAFE_INTEGER {
        return Err(HarnessError::new(
            "INVALID_NUMBER",
            format!("{what} must be a finite number between 0 and 2^53 - 1"),
        ));
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value is finite and within 0..=2^53-1, so the floored value fits in u64"
    )]
    Ok(value.floor() as u64)
}

/// `NaN` means "unknown"; anything else must be a valid millisecond value.
fn optional_duration_from_js(value: f64) -> Result<Option<MediaDuration>, HarnessError> {
    if value.is_nan() {
        return Ok(None);
    }
    millis_from_js(value, "durationMs").map(|ms| Some(MediaDuration::from_millis(ms)))
}

/// Validates an offset in milliseconds; fractions are truncated toward zero.
pub(crate) fn offset_from_js(value: f64) -> Result<SyncOffset, HarnessError> {
    let invalid = || {
        HarnessError::new(
            "INVALID_OFFSET",
            format!(
                "offsetMs must be a finite number within ±{} ms",
                SyncOffset::MAX_ABS_MILLIS
            ),
        )
    };
    if !value.is_finite() || value.abs() > 600_000.0 {
        return Err(invalid());
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "value is finite and within ±600000, so it fits in i64"
    )]
    let millis = value.trunc() as i64;
    SyncOffset::from_millis(millis).map_err(|_| invalid())
}

fn track_from_js(track_id: &str) -> Result<TrackId, HarnessError> {
    TrackId::new(track_id).map_err(|error| HarnessError::new("INVALID_TRACK_ID", error.to_string()))
}

/// Converts milliseconds to a JS number. Exact up to 2^53 ms (~285,000 years).
fn millis_to_js(millis: u64) -> f64 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "precision is only lost beyond 2^53 ms, far outside any media timeline"
    )]
    let value = millis as f64;
    value
}

fn instant_from_js(now_ms: f64) -> Option<MonotonicInstant> {
    millis_from_js(now_ms, "nowMs")
        .ok()
        .map(MonotonicInstant::from_millis)
}

/// Engine state behind the `LyricsEngine` JavaScript class.
#[derive(Debug, Default)]
pub(crate) struct Bridge {
    engine: SyncEngine,
}

impl Bridge {
    pub(crate) fn set_track(&mut self, track_id: &str) -> Result<u32, HarnessError> {
        let track = track_from_js(track_id)?;
        Ok(self.engine.set_track(track).as_u32())
    }

    pub(crate) fn clear_track(&mut self) {
        self.engine.clear();
    }

    /// Stale generations are ignored before parsing (`Ok(false)`).
    pub(crate) fn load_lrc(&mut self, generation: u32, lrc: &str) -> Result<bool, HarnessError> {
        let generation = Generation::from_u32(generation);
        if generation != self.engine.generation() || self.engine.track().is_none() {
            return Ok(false);
        }
        let document = parse_lrc(lrc)?;
        Ok(self.engine.load_lyrics(generation, document).is_ok())
    }

    pub(crate) fn clear_lyrics(&mut self) {
        self.engine.clear_lyrics();
    }

    /// 0 = none, 1 = synced, 2 = unsynced.
    pub(crate) fn lyrics_kind(&self) -> u8 {
        match self
            .engine
            .lyrics()
            .map(lyrust_domain::LyricsDocument::kind)
        {
            None => 0,
            Some(LyricsKind::Synced) => 1,
            Some(LyricsKind::Unsynced) => 2,
        }
    }

    pub(crate) fn line_count(&self) -> usize {
        self.engine
            .lyrics()
            .map_or(0, lyrust_domain::LyricsDocument::len)
    }

    pub(crate) fn line_text(&self, index: usize) -> Option<String> {
        let line = self.engine.lyrics()?.lines().get(index)?;
        Some(line.text().to_owned())
    }

    pub(crate) fn line_start_ms(&self, index: usize) -> f64 {
        self.engine
            .lyrics()
            .and_then(|lyrics| lyrics.lines().get(index))
            .and_then(lyrust_domain::LyricsLine::start)
            .map_or(f64::NAN, |start| millis_to_js(start.as_millis()))
    }

    pub(crate) fn title(&self) -> Option<String> {
        self.engine.lyrics()?.metadata().title.clone()
    }

    pub(crate) fn artist(&self) -> Option<String> {
        self.engine.lyrics()?.metadata().artist.clone()
    }

    /// `Ok(false)` only when the snapshot is for a different track.
    pub(crate) fn apply_snapshot(
        &mut self,
        track_id: &str,
        position_ms: f64,
        duration_ms: f64,
        playing: bool,
        observed_at_ms: f64,
    ) -> Result<bool, HarnessError> {
        let track = track_from_js(track_id)?;
        let position = MediaPosition::from_millis(millis_from_js(position_ms, "positionMs")?);
        let duration = optional_duration_from_js(duration_ms)?;
        let observed_at =
            MonotonicInstant::from_millis(millis_from_js(observed_at_ms, "observedAtMs")?);
        let outcome = self
            .engine
            .apply_snapshot(&track, position, playing, duration, observed_at);
        Ok(outcome != SnapshotOutcome::IgnoredOtherTrack)
    }

    pub(crate) fn set_offset_ms(&mut self, offset_ms: f64) -> Result<(), HarnessError> {
        self.engine.set_offset(offset_from_js(offset_ms)?);
        Ok(())
    }

    pub(crate) fn offset_ms(&self) -> f64 {
        let millis = self.engine.offset().as_millis();
        // |millis| <= 600_000, so the conversion through i32 is exact.
        i32::try_from(millis).map_or(f64::NAN, f64::from)
    }

    /// `NaN` when the position is unknown or `now_ms` is invalid.
    pub(crate) fn position_ms(&self, now_ms: f64) -> f64 {
        instant_from_js(now_ms)
            .and_then(|now| self.engine.position_at(now))
            .map_or(f64::NAN, |position| millis_to_js(position.as_millis()))
    }

    /// `-1` when no line is active or `now_ms` is invalid.
    pub(crate) fn active_line(&self, now_ms: f64) -> i32 {
        instant_from_js(now_ms)
            .and_then(|now| self.engine.active_line(now))
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }

    /// `false` when `now_ms` is invalid.
    pub(crate) fn is_stale(&self, now_ms: f64) -> bool {
        instant_from_js(now_ms).is_some_and(|now| self.engine.is_stale(now))
    }
}

/// Parses `lrc` and returns its line count.
pub(crate) fn lrc_line_count(lrc: &str) -> Result<usize, HarnessError> {
    Ok(parse_lrc(lrc)?.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LRC: &str = "[ti:Song]\n[ar:Band]\n[00:01.00]one\n[00:02.50]two\n";

    fn loaded() -> Bridge {
        let mut bridge = Bridge::default();
        let generation = bridge.set_track("t1").unwrap();
        assert!(bridge.load_lrc(generation, LRC).unwrap());
        bridge
    }

    #[test]
    fn validates_js_numbers() {
        assert_eq!(millis_from_js(12.9, "x"), Ok(12));
        assert_eq!(millis_from_js(0.0, "x"), Ok(0));
        for bad in [f64::NAN, f64::INFINITY, -1.0, MAX_SAFE_INTEGER + 2.0] {
            let error = millis_from_js(bad, "positionMs").unwrap_err();
            assert_eq!(error.code, "INVALID_NUMBER");
            assert!(error.to_string().starts_with("INVALID_NUMBER: positionMs"));
        }
        assert_eq!(optional_duration_from_js(f64::NAN), Ok(None));
        assert_eq!(
            optional_duration_from_js(1_000.0),
            Ok(Some(MediaDuration::from_millis(1_000)))
        );
        assert!(optional_duration_from_js(-5.0).is_err());
    }

    #[test]
    fn validates_offsets() {
        assert_eq!(offset_from_js(-250.7).unwrap().as_millis(), -250);
        assert_eq!(offset_from_js(600_000.0).unwrap().as_millis(), 600_000);
        for bad in [600_001.0, -600_001.0, f64::NAN, f64::NEG_INFINITY] {
            assert_eq!(offset_from_js(bad).unwrap_err().code, "INVALID_OFFSET");
        }
    }

    #[test]
    fn rejects_invalid_track_ids() {
        let mut bridge = Bridge::default();
        let error = bridge.set_track("").unwrap_err();
        assert_eq!(error.code, "INVALID_TRACK_ID");
        assert!(
            bridge
                .apply_snapshot(" x", 0.0, f64::NAN, true, 0.0)
                .is_err()
        );
    }

    #[test]
    fn exposes_lyrics_and_metadata() {
        let bridge = loaded();
        assert_eq!(bridge.lyrics_kind(), 1);
        assert_eq!(bridge.line_count(), 2);
        assert_eq!(bridge.line_text(1).as_deref(), Some("two"));
        assert_eq!(bridge.line_text(2), None);
        assert!((bridge.line_start_ms(1) - 2_500.0).abs() < f64::EPSILON);
        assert!(bridge.line_start_ms(9).is_nan());
        assert_eq!(bridge.title().as_deref(), Some("Song"));
        assert_eq!(bridge.artist().as_deref(), Some("Band"));
    }

    #[test]
    fn unsynced_and_missing_lyrics() {
        let mut bridge = Bridge::default();
        assert_eq!(bridge.lyrics_kind(), 0);
        assert_eq!(bridge.line_count(), 0);
        assert_eq!(bridge.title(), None);
        assert_eq!(bridge.artist(), None);
        assert_eq!(bridge.line_text(0), None);
        let generation = bridge.set_track("t1").unwrap();
        assert!(bridge.load_lrc(generation, "plain\ntext").unwrap());
        assert_eq!(bridge.lyrics_kind(), 2);
        assert!(bridge.line_start_ms(0).is_nan());
        bridge.clear_lyrics();
        assert_eq!(bridge.lyrics_kind(), 0);
    }

    #[test]
    fn stale_generations_are_ignored_before_parsing() {
        let mut bridge = Bridge::default();
        let old = bridge.set_track("a").unwrap();
        let _ = bridge.set_track("b").unwrap();
        // Even invalid LRC does not throw for a stale generation.
        assert_eq!(bridge.load_lrc(old, ""), Ok(false));
        assert_eq!(bridge.lyrics_kind(), 0);
        bridge.clear_track();
        assert_eq!(
            bridge.load_lrc(bridge.engine.generation().as_u32(), LRC),
            Ok(false)
        );
    }

    #[test]
    fn parse_errors_carry_stable_codes() {
        let mut bridge = Bridge::default();
        let generation = bridge.set_track("a").unwrap();
        let error = bridge.load_lrc(generation, "").unwrap_err();
        assert_eq!(error.to_string(), "LRC_EMPTY: LRC input contains no lyrics");
        assert_eq!(lrc_line_count(LRC), Ok(2));
        assert_eq!(lrc_line_count("").unwrap_err().code, "LRC_EMPTY");
    }

    #[test]
    fn snapshots_drive_position_and_active_line() {
        let mut bridge = loaded();
        assert!(bridge.position_ms(0.0).is_nan());
        assert_eq!(bridge.active_line(0.0), -1);
        assert_eq!(
            bridge.apply_snapshot("other", 0.0, f64::NAN, true, 0.0),
            Ok(false)
        );
        assert_eq!(
            bridge.apply_snapshot("t1", 900.0, 3_000.0, true, 100.0),
            Ok(true)
        );
        assert!((bridge.position_ms(200.4) - 1_000.0).abs() < f64::EPSILON);
        assert_eq!(bridge.active_line(200.0), 0);
        assert_eq!(bridge.active_line(1_700.0), 1);
        assert!((bridge.position_ms(99_999.0) - 3_000.0).abs() < f64::EPSILON);
        assert!(!bridge.is_stale(10_100.0));
        assert!(bridge.is_stale(10_101.0));
        // Invalid clock readings degrade gracefully instead of throwing.
        assert!(bridge.position_ms(f64::NAN).is_nan());
        assert_eq!(bridge.active_line(-1.0), -1);
        assert!(!bridge.is_stale(f64::INFINITY));
    }

    #[test]
    fn offset_round_trips() {
        let mut bridge = loaded();
        bridge.set_offset_ms(-1_500.0).unwrap();
        assert!((bridge.offset_ms() + 1_500.0).abs() < f64::EPSILON);
        assert!(bridge.set_offset_ms(1e9).is_err());
        bridge.clear_track();
        assert_eq!(bridge.line_count(), 0);
    }
}
