//! WebAssembly harness for Lyrust.
//!
//! Exposes the synchronization engine and the LRC parser to JavaScript
//! through `wasm-bindgen`. This is the only crate that may depend on
//! `wasm-bindgen`; all validation lives in the natively tested `bridge`
//! module, and the exported wrappers stay thin.
//!
//! Errors are thrown as JavaScript `Error`s whose message is
//! `"<CODE>: <description>"`, for example `LRC_TOO_LARGE: ...`,
//! `INVALID_NUMBER: ...`, `INVALID_TRACK_ID: ...` or `INVALID_OFFSET: ...`.
//! Clock values (`nowMs`, `observedAtMs`) are `performance.now()` readings
//! from the calling page and are floored to whole milliseconds.

mod bridge;

use wasm_bindgen::prelude::*;

use crate::bridge::Bridge;

/// Lyrics synchronization engine for one rendering surface.
#[wasm_bindgen]
#[derive(Debug, Default)]
pub struct LyricsEngine {
    bridge: Bridge,
}

#[wasm_bindgen]
impl LyricsEngine {
    /// Creates an engine with no track.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes `trackId` current and returns its generation. The same track
    /// keeps its generation; a new track clears lyrics and playback.
    ///
    /// # Errors
    ///
    /// Throws `INVALID_TRACK_ID` for an invalid identifier.
    #[wasm_bindgen(js_name = setTrack)]
    pub fn set_track(&mut self, track_id: &str) -> Result<u32, JsError> {
        self.bridge.set_track(track_id).map_err(JsError::from)
    }

    /// Forgets the track, lyrics and playback.
    #[wasm_bindgen(js_name = clearTrack)]
    pub fn clear_track(&mut self) {
        self.bridge.clear_track();
    }

    /// Parses LRC text and loads it for `generation`. Returns `false` when the
    /// generation is stale (the text is ignored).
    ///
    /// # Errors
    ///
    /// Throws `LRC_*` errors when the text cannot be parsed.
    #[wasm_bindgen(js_name = loadLrc)]
    pub fn load_lrc(&mut self, generation: u32, lrc: &str) -> Result<bool, JsError> {
        self.bridge.load_lrc(generation, lrc).map_err(JsError::from)
    }

    /// Removes the current lyrics.
    #[wasm_bindgen(js_name = clearLyrics)]
    pub fn clear_lyrics(&mut self) {
        self.bridge.clear_lyrics();
    }

    /// `0` no lyrics, `1` synced, `2` unsynced.
    #[wasm_bindgen(js_name = lyricsKind)]
    #[must_use]
    pub fn lyrics_kind(&self) -> u8 {
        self.bridge.lyrics_kind()
    }

    /// Number of lyric lines.
    #[wasm_bindgen(js_name = lineCount)]
    #[must_use]
    pub fn line_count(&self) -> usize {
        self.bridge.line_count()
    }

    /// Text of line `index`, or `undefined` when out of range.
    #[wasm_bindgen(js_name = lineText)]
    #[must_use]
    pub fn line_text(&self, index: usize) -> Option<String> {
        self.bridge.line_text(index)
    }

    /// Start of line `index` in milliseconds; `NaN` for unsynced lyrics or an
    /// index out of range.
    #[wasm_bindgen(js_name = lineStartMs)]
    #[must_use]
    pub fn line_start_ms(&self, index: usize) -> f64 {
        self.bridge.line_start_ms(index)
    }

    /// Title from the lyrics metadata.
    #[must_use]
    pub fn title(&self) -> Option<String> {
        self.bridge.title()
    }

    /// Artist from the lyrics metadata.
    #[must_use]
    pub fn artist(&self) -> Option<String> {
        self.bridge.artist()
    }

    /// Applies a playback snapshot. `durationMs` may be `NaN` (unknown).
    /// Returns `false` when the snapshot is for a different track.
    ///
    /// # Errors
    ///
    /// Throws `INVALID_TRACK_ID` or `INVALID_NUMBER` for invalid input.
    #[wasm_bindgen(js_name = applySnapshot)]
    pub fn apply_snapshot(
        &mut self,
        track_id: &str,
        position_ms: f64,
        duration_ms: f64,
        playing: bool,
        observed_at_ms: f64,
    ) -> Result<bool, JsError> {
        self.bridge
            .apply_snapshot(track_id, position_ms, duration_ms, playing, observed_at_ms)
            .map_err(JsError::from)
    }

    /// Sets the manual offset; positive values show lyrics earlier.
    ///
    /// # Errors
    ///
    /// Throws `INVALID_OFFSET` outside ±600000 ms.
    #[wasm_bindgen(js_name = setOffsetMs)]
    pub fn set_offset_ms(&mut self, offset_ms: f64) -> Result<(), JsError> {
        self.bridge.set_offset_ms(offset_ms).map_err(JsError::from)
    }

    /// Current manual offset in milliseconds.
    #[wasm_bindgen(js_name = offsetMs)]
    #[must_use]
    pub fn offset_ms(&self) -> f64 {
        self.bridge.offset_ms()
    }

    /// Estimated playback position at `nowMs`; `NaN` when unknown.
    #[wasm_bindgen(js_name = positionMs)]
    #[must_use]
    pub fn position_ms(&self, now_ms: f64) -> f64 {
        self.bridge.position_ms(now_ms)
    }

    /// Index of the active line at `nowMs`; `-1` when none.
    #[wasm_bindgen(js_name = activeLine)]
    #[must_use]
    pub fn active_line(&self, now_ms: f64) -> i32 {
        self.bridge.active_line(now_ms)
    }

    /// Whether playback runs on a snapshot older than 10 seconds.
    #[wasm_bindgen(js_name = isStale)]
    #[must_use]
    pub fn is_stale(&self, now_ms: f64) -> bool {
        self.bridge.is_stale(now_ms)
    }
}

/// Parses LRC text and returns its number of lines (validation helper).
///
/// # Errors
///
/// Throws `LRC_*` errors when the text cannot be parsed.
#[wasm_bindgen(js_name = lrcLineCount)]
pub fn lrc_line_count(lrc: &str) -> Result<usize, JsError> {
    bridge::lrc_line_count(lrc).map_err(JsError::from)
}
