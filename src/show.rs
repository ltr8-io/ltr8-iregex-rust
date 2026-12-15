//! How a pattern is shown in a message, so that no pattern can break, forge or reorder a line of a
//! log. The escapes and the quotation are ltr8-unicode-units'. The one rule here is the
//! backslash's, since I-Regexp has no `\u` escape.

use alloc::string::String;

use ltr8_unicode_units::{code_point_length, escape, quote, utf8_index};

/// The most code points of a pattern that a message quotes.
const WINDOW: usize = 40;

/// How the quotation writes a backslash.
const ESCAPED_BACKSLASH: &str = "\\u005C";

/// Writes a quotation's backslash as the backslash it escapes, but where the next character is a
/// `u`. An I-Regexp has no `\u` escape, so a pattern's escape reads as written and a `\u` in a
/// message is always the quotation's own.
fn backslashes(quoted: &str) -> String {
    let mut shown = String::with_capacity(quoted.len());
    let mut rest = quoted;
    while let Some(at) = rest.find(ESCAPED_BACKSLASH) {
        shown.push_str(&rest[..at]);
        rest = &rest[at + ESCAPED_BACKSLASH.len()..];
        shown.push_str(if rest.starts_with('u') {
            ESCAPED_BACKSLASH
        } else {
            "\\"
        });
    }
    shown.push_str(rest);
    shown
}

/// A piece of a pattern that a description quotes between single quotes, with no quotes of its own.
pub(crate) fn piece(text: &str) -> String {
    backslashes(&escape(text))
}

/// A pattern as a message quotes it: in double quotes, 40 code points of it at most.
///
/// With a position, they are the 40 from `max(0, min(position - 20, length - 40))`, so that the
/// position is about the middle, and `...` marks each end that is cut, after the opening quote and
/// before the closing one. Without, they are the first 40.
pub(crate) fn quotation(pattern: &str, position: Option<usize>) -> String {
    let start = position.map_or(0, |position| {
        position
            .saturating_sub(WINDOW / 2)
            .min(code_point_length(pattern).saturating_sub(WINDOW))
    });
    // A start is within the pattern, by the minimum above, so the index is never out of range.
    let at = utf8_index(pattern, start).unwrap_or(pattern.len());
    let mut quoted = quote(&pattern[at..]);
    if start > 0 {
        quoted.insert_str(1, "...");
    }
    backslashes(&quoted)
}

#[cfg(test)]
mod tests {
    use alloc::format;

    use super::*;

    #[test]
    fn a_backslash_is_itself_but_before_a_u() {
        assert_eq!(piece("\\d"), "\\d");
        assert_eq!(piece("\\u"), "\\u005Cu");
        assert_eq!(piece("\\"), "\\");
        assert_eq!(piece("\\\\u"), "\\\\u005Cu");
        assert_eq!(piece("\\\u{0}u"), "\\\\u0000u");
    }

    #[test]
    fn the_quotations_backslash_is_the_one_this_file_rewrites() {
        assert_eq!(escape("\\"), ESCAPED_BACKSLASH);
    }

    #[test]
    fn the_window_is_40_code_points_about_the_position() {
        let pattern: String = (0..100u8).map(|n| char::from(b'a' + n % 26)).collect();
        let around = |position| quotation(&pattern, Some(position));
        assert_eq!(
            around(50),
            format!("\"...{}...\"", &pattern[30..70]),
            "the middle"
        );
        assert_eq!(
            quotation(&pattern, None),
            format!("\"{}...\"", &pattern[..40])
        );
        assert_eq!(around(0), quotation(&pattern, None));
    }
}
