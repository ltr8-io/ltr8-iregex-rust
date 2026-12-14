//! How a pattern is shown in a message, so that no pattern can break, forge or reorder a line of a
//! log.

use core::fmt::{self, Write};

/// The most code points of a pattern that a message shows.
const WINDOW: usize = 64;

/// Whether a code point is shown as `\uXXXX`: a control character, U+2028, U+2029, or a
/// bidirectional control.
fn is_hidden(c: char) -> bool {
    matches!(
        c,
        '\u{0}'..='\u{1F}'
            | '\u{7F}'..='\u{9F}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{61C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// Writes a code point as it is shown.
pub(crate) fn code_point(out: &mut impl Write, c: char) -> fmt::Result {
    if is_hidden(c) {
        write!(out, "\\u{:04X}", c as u32)
    } else {
        out.write_char(c)
    }
}

/// Writes a pattern as it is shown, whole if it is short, and otherwise 64 code points of it.
///
/// With a position, they are the 64 from `max(0, min(position - 32, length - 64))`, so that the
/// position is about the middle, and `...` marks each end that is cut. Without, they are the first
/// 64.
pub(crate) fn excerpt(out: &mut impl Write, pattern: &str, position: Option<usize>) -> fmt::Result {
    let length = pattern.chars().count();
    let start = match position {
        Some(position) if length > WINDOW => position.saturating_sub(32).min(length - WINDOW),
        _ => 0,
    };
    let end = (start + WINDOW).min(length);
    if start > 0 {
        out.write_str("...")?;
    }
    for c in pattern.chars().skip(start).take(end - start) {
        code_point(out, c)?;
    }
    if end < length {
        out.write_str("...")?;
    }
    Ok(())
}
