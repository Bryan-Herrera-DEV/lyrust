//! Time values with explicit units.
//!
//! Every value is an integer number of **milliseconds** (ADR-0008, decision
//! update 2026-12-03). Arithmetic saturates instead of overflowing or
//! panicking: playback math must never crash the engine, and saturated values
//! are far outside any real track length.

use std::fmt;

/// Position on a track's timeline, in milliseconds from the start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaPosition(u64);

impl MediaPosition {
    /// The start of the track.
    pub const ZERO: Self = Self(0);

    /// Creates a position from milliseconds.
    #[must_use]
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    /// Returns the position in milliseconds.
    #[must_use]
    pub const fn as_millis(self) -> u64 {
        self.0
    }

    /// Advances the position by `duration`, saturating at `u64::MAX`.
    #[must_use]
    pub const fn saturating_add(self, duration: MediaDuration) -> Self {
        Self(self.0.saturating_add(duration.0))
    }

    /// Shifts the position by a signed offset, saturating at zero and at
    /// `u64::MAX`.
    #[must_use]
    pub const fn saturating_offset(self, offset: SyncOffset) -> Self {
        if offset.0 >= 0 {
            Self(self.0.saturating_add(offset.0.unsigned_abs()))
        } else {
            Self(self.0.saturating_sub(offset.0.unsigned_abs()))
        }
    }

    /// Limits the position to the end of a track of length `duration`.
    #[must_use]
    pub const fn clamp_to(self, duration: MediaDuration) -> Self {
        if self.0 > duration.0 {
            Self(duration.0)
        } else {
            self
        }
    }
}

impl fmt::Display for MediaPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms", self.0)
    }
}

/// A non-negative length of time, in milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaDuration(u64);

impl MediaDuration {
    /// Zero length.
    pub const ZERO: Self = Self(0);

    /// Creates a duration from milliseconds.
    #[must_use]
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    /// Returns the duration in milliseconds.
    #[must_use]
    pub const fn as_millis(self) -> u64 {
        self.0
    }
}

impl fmt::Display for MediaDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ms", self.0)
    }
}

/// A reading of a monotonic clock, in milliseconds from an arbitrary origin.
///
/// Instants are only comparable when they come from the same clock (for
/// example one page's `performance.now()`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MonotonicInstant(u64);

impl MonotonicInstant {
    /// Creates an instant from milliseconds since the clock's origin.
    #[must_use]
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    /// Returns the instant in milliseconds since the clock's origin.
    #[must_use]
    pub const fn as_millis(self) -> u64 {
        self.0
    }

    /// Time elapsed from `earlier` to `self`, or zero when `earlier` is later
    /// (out-of-order readings never produce negative time).
    #[must_use]
    pub const fn saturating_duration_since(self, earlier: Self) -> MediaDuration {
        MediaDuration(self.0.saturating_sub(earlier.0))
    }
}

/// Manual synchronization offset, in milliseconds.
///
/// A **positive** offset shows lyrics **earlier**: the lyric lookup position is
/// `playback position + offset`. This matches the sign convention of the LRC
/// `[offset:]` tag.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SyncOffset(i64);

impl SyncOffset {
    /// No offset.
    pub const ZERO: Self = Self(0);

    /// Largest accepted magnitude, in milliseconds (10 minutes).
    pub const MAX_ABS_MILLIS: i64 = 600_000;

    /// Validates and wraps an offset in milliseconds.
    ///
    /// # Errors
    ///
    /// Returns [`TimeError::OffsetOutOfRange`] when `|millis|` exceeds
    /// [`SyncOffset::MAX_ABS_MILLIS`].
    pub const fn from_millis(millis: i64) -> Result<Self, TimeError> {
        if millis.unsigned_abs() > Self::MAX_ABS_MILLIS.unsigned_abs() {
            return Err(TimeError::OffsetOutOfRange {
                max_abs_millis: Self::MAX_ABS_MILLIS,
            });
        }
        Ok(Self(millis))
    }

    /// Returns the offset in milliseconds.
    #[must_use]
    pub const fn as_millis(self) -> i64 {
        self.0
    }
}

impl fmt::Display for SyncOffset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:+} ms", self.0)
    }
}

/// Errors for time values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TimeError {
    /// A synchronization offset is outside the accepted range.
    #[error("sync offset must be within ±{max_abs_millis} ms")]
    OffsetOutOfRange {
        /// Largest accepted magnitude, in milliseconds.
        max_abs_millis: i64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_arithmetic_saturates() {
        let near_max = MediaPosition::from_millis(u64::MAX - 5);
        assert_eq!(
            near_max.saturating_add(MediaDuration::from_millis(10)),
            MediaPosition::from_millis(u64::MAX)
        );
        let late = SyncOffset::from_millis(-500).unwrap();
        assert_eq!(
            MediaPosition::from_millis(200).saturating_offset(late),
            MediaPosition::ZERO
        );
        let early = SyncOffset::from_millis(250).unwrap();
        assert_eq!(
            MediaPosition::from_millis(1_000).saturating_offset(early),
            MediaPosition::from_millis(1_250)
        );
        assert_eq!(
            near_max.saturating_offset(SyncOffset::from_millis(600_000).unwrap()),
            MediaPosition::from_millis(u64::MAX)
        );
    }

    #[test]
    fn position_clamps_to_duration() {
        let end = MediaDuration::from_millis(3_000);
        assert_eq!(
            MediaPosition::from_millis(5_000).clamp_to(end),
            MediaPosition::from_millis(3_000)
        );
        assert_eq!(
            MediaPosition::from_millis(1_000).clamp_to(end),
            MediaPosition::from_millis(1_000)
        );
    }

    #[test]
    fn monotonic_elapsed_never_goes_negative() {
        let a = MonotonicInstant::from_millis(1_000);
        let b = MonotonicInstant::from_millis(1_400);
        assert_eq!(b.saturating_duration_since(a).as_millis(), 400);
        assert_eq!(a.saturating_duration_since(b), MediaDuration::ZERO);
        assert_eq!(a.as_millis(), 1_000);
    }

    #[test]
    fn offset_bounds_are_inclusive() {
        assert_eq!(
            SyncOffset::from_millis(600_000).unwrap().as_millis(),
            600_000
        );
        assert_eq!(
            SyncOffset::from_millis(-600_000).unwrap().as_millis(),
            -600_000
        );
        let err = SyncOffset::from_millis(600_001).unwrap_err();
        assert_eq!(
            err,
            TimeError::OffsetOutOfRange {
                max_abs_millis: 600_000
            }
        );
        assert!(SyncOffset::from_millis(i64::MIN).is_err());
        assert_eq!(err.to_string(), "sync offset must be within ±600000 ms");
    }

    #[test]
    fn display_includes_units() {
        assert_eq!(MediaPosition::from_millis(5).to_string(), "5 ms");
        assert_eq!(MediaDuration::from_millis(7).to_string(), "7 ms");
        assert_eq!(SyncOffset::from_millis(-3).unwrap().to_string(), "-3 ms");
        assert_eq!(SyncOffset::ZERO.to_string(), "+0 ms");
        assert_eq!(MediaDuration::ZERO.as_millis(), 0);
    }
}
