//! Lyrics format parsing for Lyrust.
//!
//! Currently supports LRC ([`parse_lrc`]). Parsers are lenient about the
//! messy formats found in real files, strict about resource limits, and never
//! panic. Errors never contain lyric text.

mod lrc;

pub use lrc::{
    LrcError, MAX_INPUT_BYTES, MAX_LINE_CHARS, MAX_LINES, MAX_MINUTES, MAX_TIMESTAMPS_PER_LINE,
    parse_lrc,
};
