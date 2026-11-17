//! LRC parser.
//!
//! Supported syntax:
//! - timestamps `[mm:ss]`, `[mm:ss.x]`, `[mm:ss.xx]`, `[mm:ss.xxx]` and
//!   `[mm:ss:xx]` (hundredths), minutes `0..=999`, seconds `0..=59`;
//! - several timestamps before one text (`[00:12.00][00:45.00]text`);
//! - metadata `[ti:]`, `[ar:]`, `[al:]`, `[by:]`, `[length:]`, `[offset:±ms]`
//!   (keys are case-insensitive; other `[key:value]` tags are ignored);
//! - enhanced word tags `<mm:ss.xx>`, which are removed from the text
//!   (word-level timing is not modelled yet);
//! - a leading byte-order mark, `\r\n` line endings, empty timed lines
//!   (kept as instrumental gaps).
//!
//! Text normalization: tabs become spaces, other control characters are
//! removed, runs of ASCII spaces collapse to one, and the result is trimmed.
//!
//! The `[offset:]` tag is applied at parse time: a positive offset shows
//! lyrics earlier, so `start = timestamp - offset`, saturating at zero.
//! Invalid or out-of-range offsets are ignored. When there are several, the
//! last valid one wins.
//!
//! When no line carries a timestamp, the result is an unsynced document of
//! the non-empty text lines. Over-long lines are rejected, not truncated, so
//! lyrics are never silently altered.

use lyrust_domain::{LyricsDocument, LyricsMetadata, MediaDuration, MediaPosition, SyncOffset};

/// Maximum accepted input size, in bytes.
pub const MAX_INPUT_BYTES: usize = 512 * 1024;
/// Maximum number of lines.
pub const MAX_LINES: usize = 10_000;
/// Maximum number of timestamps in front of one line.
pub const MAX_TIMESTAMPS_PER_LINE: usize = 64;
/// Maximum length of one physical line, in characters.
pub const MAX_LINE_CHARS: usize = 1_000;
/// Largest accepted minutes value in a timestamp.
pub const MAX_MINUTES: u64 = 999;

/// Reasons an LRC input is rejected. Messages never include lyric text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum LrcError {
    /// The input exceeds [`MAX_INPUT_BYTES`].
    #[error("LRC input is {len} bytes; the maximum is {max}")]
    TooLarge {
        /// Input size in bytes.
        len: usize,
        /// Maximum accepted size in bytes.
        max: usize,
    },
    /// The input has more than [`MAX_LINES`] lines.
    #[error("LRC input has more than {max} lines")]
    TooManyLines {
        /// Maximum accepted number of lines.
        max: usize,
    },
    /// A line has more than [`MAX_TIMESTAMPS_PER_LINE`] timestamps.
    #[error("line {line} has more than {max} timestamps")]
    TooManyTimestamps {
        /// 1-based line number.
        line: usize,
        /// Maximum accepted number of timestamps.
        max: usize,
    },
    /// A line is longer than [`MAX_LINE_CHARS`] characters.
    #[error("line {line} is longer than {max} characters")]
    LineTooLong {
        /// 1-based line number.
        line: usize,
        /// Maximum accepted length in characters.
        max: usize,
    },
    /// The input contains neither timed lines nor text.
    #[error("LRC input contains no lyrics")]
    Empty,
}

impl LrcError {
    /// Stable, machine-readable error code for protocol boundaries.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "LRC_TOO_LARGE",
            Self::TooManyLines { .. } => "LRC_TOO_MANY_LINES",
            Self::TooManyTimestamps { .. } => "LRC_TOO_MANY_TIMESTAMPS",
            Self::LineTooLong { .. } => "LRC_LINE_TOO_LONG",
            Self::Empty => "LRC_EMPTY",
        }
    }
}

/// Parses LRC text into a canonical [`LyricsDocument`].
///
/// # Errors
///
/// Returns an [`LrcError`] when a resource limit is exceeded or the input
/// holds no lyrics. Malformed tags are tolerated (see the module docs).
pub fn parse_lrc(input: &str) -> Result<LyricsDocument, LrcError> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(LrcError::TooLarge {
            len: input.len(),
            max: MAX_INPUT_BYTES,
        });
    }
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);

    let mut metadata = LyricsMetadata::default();
    let mut offset = SyncOffset::ZERO;
    let mut timed: Vec<(u64, String)> = Vec::new();
    let mut plain: Vec<String> = Vec::new();

    for (index, raw) in input.lines().enumerate() {
        let line = index + 1;
        if line > MAX_LINES {
            return Err(LrcError::TooManyLines { max: MAX_LINES });
        }
        if raw.chars().count() > MAX_LINE_CHARS {
            return Err(LrcError::LineTooLong {
                line,
                max: MAX_LINE_CHARS,
            });
        }
        match classify(raw, line)? {
            Classified::Timed { stamps, text } => {
                timed.extend(stamps.into_iter().map(|ms| (ms, text.clone())));
            }
            Classified::Meta { key, value } => {
                apply_metadata(&mut metadata, &mut offset, &key, value);
            }
            Classified::Text(text) => {
                if !text.is_empty() {
                    plain.push(text);
                }
            }
        }
    }

    if !timed.is_empty() {
        let lines = timed
            .into_iter()
            .map(|(ms, text)| (apply_offset(ms, offset), text))
            .collect();
        return Ok(LyricsDocument::synced(lines, metadata));
    }
    if !plain.is_empty() {
        return Ok(LyricsDocument::unsynced(plain, metadata));
    }
    Err(LrcError::Empty)
}

enum Classified {
    Timed {
        stamps: Vec<u64>,
        text: String,
    },
    /// Lowercase key and cleaned value.
    Meta {
        key: String,
        value: String,
    },
    Text(String),
}

fn classify(raw: &str, line: usize) -> Result<Classified, LrcError> {
    let mut rest = raw.trim_start();
    let mut stamps: Vec<u64> = Vec::new();

    while let Some(after_open) = rest.strip_prefix('[') {
        let Some((content, remainder)) = after_open.split_once(']') else {
            break;
        };
        if let Some(ms) = parse_timestamp(content) {
            if stamps.len() == MAX_TIMESTAMPS_PER_LINE {
                return Err(LrcError::TooManyTimestamps {
                    line,
                    max: MAX_TIMESTAMPS_PER_LINE,
                });
            }
            stamps.push(ms);
            rest = remainder.trim_start();
            continue;
        }
        if stamps.is_empty()
            && let Some((key, value)) = metadata_tag(content)
        {
            return Ok(Classified::Meta {
                key: key.to_ascii_lowercase(),
                value: clean_text(value),
            });
        }
        break;
    }

    let text = clean_text(rest);
    if stamps.is_empty() {
        Ok(Classified::Text(text))
    } else {
        Ok(Classified::Timed { stamps, text })
    }
}

fn apply_metadata(
    metadata: &mut LyricsMetadata,
    offset: &mut SyncOffset,
    key: &str,
    value: String,
) {
    match key {
        "length" => metadata.length = parse_timestamp(&value).map(MediaDuration::from_millis),
        "offset" => {
            if let Some(parsed) = value
                .parse::<i64>()
                .ok()
                .and_then(|ms| SyncOffset::from_millis(ms).ok())
            {
                *offset = parsed;
            }
        }
        "ti" => metadata.title = non_empty(value),
        "ar" => metadata.artist = non_empty(value),
        "al" => metadata.album = non_empty(value),
        "by" => metadata.author = non_empty(value),
        _ => {}
    }
}

fn non_empty(value: String) -> Option<String> {
    (!value.is_empty()).then_some(value)
}

/// A positive LRC offset shows lyrics earlier: `start = timestamp - offset`.
fn apply_offset(timestamp_ms: u64, offset: SyncOffset) -> MediaPosition {
    let ms = offset.as_millis();
    let start = if ms >= 0 {
        timestamp_ms.saturating_sub(ms.unsigned_abs())
    } else {
        timestamp_ms.saturating_add(ms.unsigned_abs())
    };
    MediaPosition::from_millis(start)
}

/// `key:value` where the key is ASCII letters only.
fn metadata_tag(content: &str) -> Option<(&str, &str)> {
    let (key, value) = content.split_once(':')?;
    let key = key.trim();
    (!key.is_empty() && key.bytes().all(|b| b.is_ascii_alphabetic())).then_some((key, value))
}

/// Parses `mm:ss`, `mm:ss.f{1,3}` or `mm:ss:ff` into milliseconds.
fn parse_timestamp(content: &str) -> Option<u64> {
    let (minutes, rest) = content.split_once(':')?;
    let (seconds, fraction_ms) = if let Some((seconds, fraction)) = rest.split_once('.') {
        (seconds, parse_fraction(fraction)?)
    } else if let Some((seconds, hundredths)) = rest.split_once(':') {
        if hundredths.len() != 2 {
            return None;
        }
        (seconds, parse_digits(hundredths, 2)?.checked_mul(10)?)
    } else {
        (rest, 0)
    };
    let minutes = parse_digits(minutes, 3)?;
    let seconds = parse_digits(seconds, 2)?;
    if minutes > MAX_MINUTES || seconds >= 60 {
        return None;
    }
    Some(minutes * 60_000 + seconds * 1_000 + fraction_ms)
}

/// Tenths, hundredths or thousandths of a second, as milliseconds.
fn parse_fraction(fraction: &str) -> Option<u64> {
    let value = parse_digits(fraction, 3)?;
    match fraction.len() {
        1 => Some(value * 100),
        2 => Some(value * 10),
        3 => Some(value),
        _ => None,
    }
}

/// 1 to `max_len` ASCII digits.
fn parse_digits(digits: &str, max_len: usize) -> Option<u64> {
    if digits.is_empty() || digits.len() > max_len || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Removes word-timing tags, normalizes whitespace and control characters.
fn clean_text(text: &str) -> String {
    let mut out = TextBuilder::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let (before, from_open) = rest.split_at(open);
        out.push_str(before);
        let after_open = from_open.strip_prefix('<').unwrap_or(from_open);
        match after_open.split_once('>') {
            Some((inner, after)) if parse_timestamp(inner).is_some() => rest = after,
            _ => {
                out.push('<');
                rest = after_open;
            }
        }
    }
    out.push_str(rest);
    out.finish()
}

struct TextBuilder {
    text: String,
    last_was_space: bool,
}

impl TextBuilder {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            text: String::with_capacity(capacity),
            last_was_space: false,
        }
    }

    fn push(&mut self, c: char) {
        let c = if c == '\t' { ' ' } else { c };
        if c == ' ' {
            if !self.last_was_space {
                self.text.push(' ');
            }
            self.last_was_space = true;
        } else if !c.is_control() {
            self.text.push(c);
            self.last_was_space = false;
        }
    }

    fn push_str(&mut self, s: &str) {
        for c in s.chars() {
            self.push(c);
        }
    }

    fn finish(self) -> String {
        self.text.trim().to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lyrust_domain::{LyricsKind, LyricsLine};
    use proptest::prelude::*;
    use std::fmt::Write as _;

    fn synced(doc: &LyricsDocument) -> Vec<(u64, &str)> {
        doc.lines()
            .iter()
            .map(|l| {
                (
                    l.start().map_or(u64::MAX, MediaPosition::as_millis),
                    l.text(),
                )
            })
            .collect()
    }

    #[test]
    fn parses_all_timestamp_formats() {
        let doc = parse_lrc(
            "[01:02]a\n[01:02.5]b\n[01:02.50]c\n[01:02.505]d\n[01:02:50]e\n[999:59.999]f",
        )
        .unwrap();
        assert_eq!(doc.kind(), LyricsKind::Synced);
        assert_eq!(
            synced(&doc),
            vec![
                (62_000, "a"),
                (62_500, "b"),
                (62_500, "c"),
                (62_500, "e"),
                (62_505, "d"),
                (59_999_999, "f"),
            ]
        );
    }

    #[test]
    fn invalid_timestamps_are_not_timestamps() {
        // Out of range seconds/minutes, too many digits, letters, missing parts.
        for tag in [
            "[00:60.00]",
            "[1000:00.00]",
            "[00:00.0000]",
            "[0a:00.00]",
            "[:00.00]",
            "[00:]",
            "[00:00:5]",
            "[00:00.]",
        ] {
            let doc = parse_lrc(&format!("{tag}x")).unwrap();
            assert_eq!(doc.kind(), LyricsKind::Unsynced, "tag {tag}");
        }
    }

    #[test]
    fn multiple_timestamps_share_text_and_sort() {
        let doc = parse_lrc("[00:45.00][00:12.00]chorus\n[00:20.00]verse").unwrap();
        assert_eq!(
            synced(&doc),
            vec![(12_000, "chorus"), (20_000, "verse"), (45_000, "chorus")]
        );
    }

    #[test]
    fn metadata_is_read_and_unknown_tags_ignored() {
        let doc = parse_lrc(
            "\u{feff}[ti: Title ]\r\n[AR:Artist]\r\n[al:Album]\r\n[by:Me]\r\n[length: 03:45]\r\n\
             [re:Tool]\r\n[ve:1.0]\r\n[00:01.00]one\r\n",
        )
        .unwrap();
        let meta = doc.metadata();
        assert_eq!(meta.title.as_deref(), Some("Title"));
        assert_eq!(meta.artist.as_deref(), Some("Artist"));
        assert_eq!(meta.album.as_deref(), Some("Album"));
        assert_eq!(meta.author.as_deref(), Some("Me"));
        assert_eq!(meta.length, Some(MediaDuration::from_millis(225_000)));
        assert_eq!(synced(&doc), vec![(1_000, "one")]);
    }

    #[test]
    fn empty_metadata_values_are_none() {
        let doc = parse_lrc("[ti:]\n[length:abc]\n[00:01.00]x").unwrap();
        assert_eq!(doc.metadata().title, None);
        assert_eq!(doc.metadata().length, None);
    }

    #[test]
    fn offset_tag_shifts_lyrics_earlier_and_saturates() {
        let doc = parse_lrc("[offset:+500]\n[00:01.00]a\n[00:00.20]b").unwrap();
        assert_eq!(synced(&doc), vec![(0, "b"), (500, "a")]);

        let doc = parse_lrc("[offset:-250]\n[00:01.00]a").unwrap();
        assert_eq!(synced(&doc), vec![(1_250, "a")]);

        // Invalid and out-of-range offsets are ignored; last valid one wins.
        let doc = parse_lrc("[offset:100]\n[offset:abc]\n[offset:9999999]\n[00:01.00]a").unwrap();
        assert_eq!(synced(&doc), vec![(900, "a")]);
    }

    #[test]
    fn word_tags_are_stripped_and_whitespace_normalized() {
        let doc = parse_lrc("[00:01.00]<00:01.00>Hello  <00:01.50>wide\tworld <b>  <x:1>").unwrap();
        assert_eq!(synced(&doc), vec![(1_000, "Hello wide world <b> <x:1>")]);
    }

    #[test]
    fn control_characters_are_removed_and_unicode_kept() {
        let doc = parse_lrc("[00:01.00]曲\u{7}名 مرحبا\u{0}").unwrap();
        assert_eq!(synced(&doc), vec![(1_000, "曲名 مرحبا")]);
    }

    #[test]
    fn empty_timed_lines_are_kept_as_gaps() {
        let doc = parse_lrc("[00:01.00]a\n[00:05.00]\n[00:09.00]b").unwrap();
        assert_eq!(synced(&doc), vec![(1_000, "a"), (5_000, ""), (9_000, "b")]);
    }

    #[test]
    fn text_after_timestamps_may_contain_brackets() {
        let doc = parse_lrc("[00:01.00] [Chorus] la\n[00:02.00][ar:x]y\n[00:03.00][oops").unwrap();
        assert_eq!(
            synced(&doc),
            vec![(1_000, "[Chorus] la"), (2_000, "[ar:x]y"), (3_000, "[oops")]
        );
    }

    #[test]
    fn untimed_input_becomes_unsynced() {
        let doc = parse_lrc("[ti:Song]\nFirst line\n\n[Chorus]\n  Second line  \n").unwrap();
        assert_eq!(doc.kind(), LyricsKind::Unsynced);
        let texts: Vec<&str> = doc.lines().iter().map(LyricsLine::text).collect();
        assert_eq!(texts, vec!["First line", "[Chorus]", "Second line"]);
        assert!(doc.lines().iter().all(|l| l.start().is_none()));
    }

    #[test]
    fn untimed_lines_in_synced_input_are_ignored() {
        let doc = parse_lrc("Header\n[00:01.00]a").unwrap();
        assert_eq!(synced(&doc), vec![(1_000, "a")]);
    }

    #[test]
    fn empty_inputs_are_rejected() {
        for input in ["", "\u{feff}", "\n\n  \n", "[ti:Only metadata]\n[ar:x]"] {
            assert_eq!(parse_lrc(input), Err(LrcError::Empty), "input {input:?}");
        }
    }

    #[test]
    fn resource_limits_are_enforced() {
        let too_large = "a".repeat(MAX_INPUT_BYTES + 1);
        assert_eq!(
            parse_lrc(&too_large),
            Err(LrcError::TooLarge {
                len: MAX_INPUT_BYTES + 1,
                max: MAX_INPUT_BYTES
            })
        );

        let too_many_lines = "x\n".repeat(MAX_LINES + 1);
        assert_eq!(
            parse_lrc(&too_many_lines),
            Err(LrcError::TooManyLines { max: MAX_LINES })
        );
        assert!(parse_lrc(&"x\n".repeat(MAX_LINES)).is_ok());

        let stamps = "[00:01.00]".repeat(MAX_TIMESTAMPS_PER_LINE + 1);
        assert_eq!(
            parse_lrc(&format!("ok\n{stamps}x")),
            Err(LrcError::TooManyTimestamps {
                line: 2,
                max: MAX_TIMESTAMPS_PER_LINE
            })
        );
        let max_stamps = "[00:01.00]".repeat(MAX_TIMESTAMPS_PER_LINE);
        assert_eq!(parse_lrc(&format!("{max_stamps}x")).unwrap().len(), 64);

        let long_line = format!("[00:01.00]{}", "é".repeat(MAX_LINE_CHARS));
        assert_eq!(
            parse_lrc(&long_line),
            Err(LrcError::LineTooLong {
                line: 1,
                max: MAX_LINE_CHARS
            })
        );
    }

    #[test]
    fn error_codes_and_messages_are_stable_and_text_free() {
        let cases = [
            (LrcError::TooLarge { len: 1, max: 0 }, "LRC_TOO_LARGE"),
            (LrcError::TooManyLines { max: 1 }, "LRC_TOO_MANY_LINES"),
            (
                LrcError::TooManyTimestamps { line: 1, max: 1 },
                "LRC_TOO_MANY_TIMESTAMPS",
            ),
            (
                LrcError::LineTooLong { line: 1, max: 1 },
                "LRC_LINE_TOO_LONG",
            ),
            (LrcError::Empty, "LRC_EMPTY"),
        ];
        for (error, code) in cases {
            assert_eq!(error.code(), code);
            assert_ne!(error.to_string(), "");
        }
        let secret = "secret lyric";
        let err = parse_lrc(&format!("[00:01.00]{}", secret.repeat(100))).unwrap_err();
        assert!(!err.to_string().contains(secret));
    }

    /// Formats a timestamp as `[mm:ss.xxx]`; independent of the parser.
    fn format_timestamp(ms: u64) -> String {
        format!(
            "[{:02}:{:02}.{:03}]",
            ms / 60_000,
            (ms % 60_000) / 1_000,
            ms % 1_000
        )
    }

    proptest! {
        #[test]
        fn never_panics_on_arbitrary_input(input in "\\PC{0,300}|[\\[\\]<>:.0-9a-z\\n\\r -]{0,300}") {
            drop(parse_lrc(&input));
        }

        #[test]
        fn synced_output_is_sorted(input in "(\\[[0-9]{1,2}:[0-9]{2}\\.[0-9]{2}\\][a-z ]{0,8}\\n){1,30}") {
            let doc = parse_lrc(&input).unwrap();
            let starts: Vec<_> = doc.lines().iter().map(LyricsLine::start).collect();
            prop_assert!(starts.windows(2).all(|w| w[0] <= w[1]));
        }

        #[test]
        fn generated_documents_round_trip(
            lines in proptest::collection::vec(
                (0u64..=59_999_999, "([a-zA-Z0-9,.!?'áñ漢]{1,8}( [a-zA-Z0-9,.!?'áñ漢]{1,8}){0,3})?"),
                1..40,
            )
        ) {
            let lrc = lines.iter().fold(String::new(), |mut out, (ms, text)| {
                let _ = writeln!(out, "{}{}", format_timestamp(*ms), text);
                out
            });
            let doc = parse_lrc(&lrc).unwrap();
            let mut expected = lines.clone();
            expected.sort_by_key(|(ms, _)| *ms);
            let actual: Vec<(u64, String)> = doc
                .lines()
                .iter()
                .map(|l| (l.start().unwrap().as_millis(), l.text().to_owned()))
                .collect();
            prop_assert_eq!(actual, expected);
        }
    }
}
