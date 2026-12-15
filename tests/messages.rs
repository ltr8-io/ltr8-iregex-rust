//! What a refusal's message quotes of a pattern: the window of 40 code points, the escapes of
//! ltr8-unicode-units, and the one rule of the library's own, that a backslash is written as itself
//! and as `\u005C` only before a `u`. Each message is compared whole.

use ltr8_iregex::{Constraint, IRegex, IRegexError, IRegexParser};

/// A pattern, the description it is refused with, the position, and the message, as the hub's
/// `write_cases.py` writes them. The pattern is the one fault named, at the position.
const REFUSALS: &[(&str, &str, usize, &str)] = &[
    (
        ")12345678901234567890123456789012345678",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")12345678901234567890123456789012345678\")",
    ),
    (
        "0123456789012345678)0123456789012345678",
        "unexpected ')'",
        19,
        "unexpected ')' (at position 19 in \"0123456789012345678)0123456789012345678\")",
    ),
    (
        "01234567890123456789)123456789012345678",
        "unexpected ')'",
        20,
        "unexpected ')' (at position 20 in \"01234567890123456789)123456789012345678\")",
    ),
    (
        "01234567890123456789012345678901234567)",
        "unexpected ')'",
        38,
        "unexpected ')' (at position 38 in \"01234567890123456789012345678901234567)\")",
    ),
    (
        ")123456789012345678901234567890123456789",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")123456789012345678901234567890123456789\")",
    ),
    (
        "0123456789012345678)01234567890123456789",
        "unexpected ')'",
        19,
        "unexpected ')' (at position 19 in \"0123456789012345678)01234567890123456789\")",
    ),
    (
        "01234567890123456789)1234567890123456789",
        "unexpected ')'",
        20,
        "unexpected ')' (at position 20 in \"01234567890123456789)1234567890123456789\")",
    ),
    (
        "012345678901234567890)234567890123456789",
        "unexpected ')'",
        21,
        "unexpected ')' (at position 21 in \"012345678901234567890)234567890123456789\")",
    ),
    (
        "012345678901234567890123456789012345678)",
        "unexpected ')'",
        39,
        "unexpected ')' (at position 39 in \"012345678901234567890123456789012345678)\")",
    ),
    (
        ")1234567890123456789012345678901234567890",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")123456789012345678901234567890123456789...\")",
    ),
    (
        "0123456789012345678)012345678901234567890",
        "unexpected ')'",
        19,
        "unexpected ')' (at position 19 in \"0123456789012345678)01234567890123456789...\")",
    ),
    (
        "01234567890123456789)12345678901234567890",
        "unexpected ')'",
        20,
        "unexpected ')' (at position 20 in \"01234567890123456789)1234567890123456789...\")",
    ),
    (
        "012345678901234567890)2345678901234567890",
        "unexpected ')'",
        21,
        "unexpected ')' (at position 21 in \"...12345678901234567890)2345678901234567890\")",
    ),
    (
        "012345678901234567890123456789012345678)0",
        "unexpected ')'",
        39,
        "unexpected ')' (at position 39 in \"...12345678901234567890123456789012345678)0\")",
    ),
    (
        "0123456789012345678901234567890123456789)",
        "unexpected ')'",
        40,
        "unexpected ')' (at position 40 in \"...123456789012345678901234567890123456789)\")",
    ),
    (
        "01234567890123456789)123456789012345678901234567890123456789",
        "unexpected ')'",
        20,
        "unexpected ')' (at position 20 in \"01234567890123456789)1234567890123456789...\")",
    ),
    (
        "0123456789012345678901234567890123456789)1234567890123456789",
        "unexpected ')'",
        40,
        "unexpected ')' (at position 40 in \"...01234567890123456789)1234567890123456789\")",
    ),
    (
        "01234567890123456789012345678901234567890123456789012345678)",
        "unexpected ')'",
        59,
        "unexpected ')' (at position 59 in \"...012345678901234567890123456789012345678)\")",
    ),
    (
        "01234567890123456789012345678901234567890123456789)1234567890123456789012345678901234567890123456789",
        "unexpected ')'",
        50,
        "unexpected ')' (at position 50 in \"...01234567890123456789)1234567890123456789...\")",
    ),
    (
        "012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678)",
        "unexpected ')'",
        99,
        "unexpected ')' (at position 99 in \"...012345678901234567890123456789012345678)\")",
    ),
    (
        "\\d",
        "'\\d' is not a valid I-Regexp escape",
        0,
        "'\\d' is not a valid I-Regexp escape (at position 0 in \"\\d\")",
    ),
    (
        "\\u",
        "'\\u005Cu' is not a valid I-Regexp escape",
        0,
        "'\\u005Cu' is not a valid I-Regexp escape (at position 0 in \"\\u005Cu\")",
    ),
    (
        "\\u005C",
        "'\\u005Cu' is not a valid I-Regexp escape",
        0,
        "'\\u005Cu' is not a valid I-Regexp escape (at position 0 in \"\\u005Cu005C\")",
    ),
    (
        "a\\",
        "trailing '\\' escape",
        1,
        "trailing '\\' escape (at position 1 in \"a\\\")",
    ),
    (
        "\\\\)",
        "unexpected ')'",
        2,
        "unexpected ')' (at position 2 in \"\\\\)\")",
    ),
    (
        "\\\u{9}",
        "'\\\\u0009' is not a valid I-Regexp escape",
        0,
        "'\\\\u0009' is not a valid I-Regexp escape (at position 0 in \"\\\\u0009\")",
    ),
    (
        "\\\\\\u",
        "'\\u005Cu' is not a valid I-Regexp escape",
        2,
        "'\\u005Cu' is not a valid I-Regexp escape (at position 2 in \"\\\\\\u005Cu\")",
    ),
    (
        "\\p{a\\u}",
        "'\\p{a\\u005Cu}' is not a valid I-Regexp Unicode category",
        0,
        "'\\p{a\\u005Cu}' is not a valid I-Regexp Unicode category (at position 0 in \"\\p{a\\u005Cu}\")",
    ),
    (
        "\\p{a\\}",
        "'\\p{a\\}' is not a valid I-Regexp Unicode category",
        0,
        "'\\p{a\\}' is not a valid I-Regexp Unicode category (at position 0 in \"\\p{a\\}\")",
    ),
    (
        "[z-\\\\]",
        "character range 'z-\\' is out of order",
        1,
        "character range 'z-\\' is out of order (at position 1 in \"[z-\\\\]\")",
    ),
    (
        "[\\\\-!]",
        "character range '\\-!' is out of order",
        1,
        "character range '\\-!' is out of order (at position 1 in \"[\\\\-!]\")",
    ),
    (
        ")xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\\\uxxxxx",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\...\")",
    ),
    (
        ")xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\\\uxxxxx",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\\\...\")",
    ),
    (
        ")xxxxxxxxxx\\\\uxxx",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")xxxxxxxxxx\\\\u005Cuxxx\")",
    ),
    (
        "a\u{9})",
        "unexpected ')'",
        2,
        "unexpected ')' (at position 2 in \"a\\u0009)\")",
    ),
    (
        "\"a)",
        "unexpected ')'",
        2,
        "unexpected ')' (at position 2 in \"\\u0022a)\")",
    ),
    (
        ")\u{200B}",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")\\u200B\")",
    ),
    (
        ")\u{E0020}",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")\\u{E0020}\")",
    ),
    (
        ")\u{85}\u{2028}\u{AD}\u{E9}\u{1F600}\u{FFFD}\u{378}",
        "unexpected ')'",
        0,
        "unexpected ')' (at position 0 in \")\\u0085\\u2028\\u00AD\u{E9}\u{1F600}\u{FFFD}\u{378}\")",
    ),
    (
        "\\\u{200B}",
        "'\\\\u200B' is not a valid I-Regexp escape",
        0,
        "'\\\\u200B' is not a valid I-Regexp escape (at position 0 in \"\\\\u200B\")",
    ),
    (
        "[\u{200B}-\u{0}]",
        "character range '\\u200B-\\u0000' is out of order",
        1,
        "character range '\\u200B-\\u0000' is out of order (at position 1 in \"[\\u200B-\\u0000]\")",
    ),
    (
        "\\p{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\}",
        "'\\p{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\...}' is not a valid I-Regexp Unicode category",
        0,
        "'\\p{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\...}' is not a valid I-Regexp Unicode category (at position 0 in \"\\p{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\}\")",
    ),
    (
        "\\P{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\u}",
        "'\\P{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\...}' is not a valid I-Regexp Unicode category",
        0,
        "'\\P{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\...}' is not a valid I-Regexp Unicode category (at position 0 in \"\\P{\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\\u005Cu}\")",
    ),
];

/// A pattern, the options it is read with (`min_length`, `max_length`), the constraint that refuses
/// it and its limit, the description, and the message.
type Length = (
    &'static str,
    usize,
    usize,
    &'static str,
    usize,
    &'static str,
    &'static str,
);

const LENGTHS: &[Length] = &[
    (
        "012345678901234567890123456789012345678",
        100,
        1024,
        "MIN_LENGTH",
        100,
        "pattern is shorter than the minimum length of 100 in code points",
        "pattern is shorter than the minimum length of 100 in code points (in \"012345678901234567890123456789012345678\")",
    ),
    (
        "012345678901234567890123456789012345678",
        0,
        1,
        "MAX_LENGTH",
        1,
        "pattern is longer than the maximum length of 1 in code points",
        "pattern is longer than the maximum length of 1 in code points (in \"012345678901234567890123456789012345678\")",
    ),
    (
        "0123456789012345678901234567890123456789",
        100,
        1024,
        "MIN_LENGTH",
        100,
        "pattern is shorter than the minimum length of 100 in code points",
        "pattern is shorter than the minimum length of 100 in code points (in \"0123456789012345678901234567890123456789\")",
    ),
    (
        "0123456789012345678901234567890123456789",
        0,
        1,
        "MAX_LENGTH",
        1,
        "pattern is longer than the maximum length of 1 in code points",
        "pattern is longer than the maximum length of 1 in code points (in \"0123456789012345678901234567890123456789\")",
    ),
    (
        "01234567890123456789012345678901234567890",
        100,
        1024,
        "MIN_LENGTH",
        100,
        "pattern is shorter than the minimum length of 100 in code points",
        "pattern is shorter than the minimum length of 100 in code points (in \"0123456789012345678901234567890123456789...\")",
    ),
    (
        "01234567890123456789012345678901234567890",
        0,
        1,
        "MAX_LENGTH",
        1,
        "pattern is longer than the maximum length of 1 in code points",
        "pattern is longer than the maximum length of 1 in code points (in \"0123456789012345678901234567890123456789...\")",
    ),
    (
        "012345678901234567890123456789012345678901234",
        100,
        1024,
        "MIN_LENGTH",
        100,
        "pattern is shorter than the minimum length of 100 in code points",
        "pattern is shorter than the minimum length of 100 in code points (in \"0123456789012345678901234567890123456789...\")",
    ),
    (
        "012345678901234567890123456789012345678901234",
        0,
        1,
        "MAX_LENGTH",
        1,
        "pattern is longer than the maximum length of 1 in code points",
        "pattern is longer than the maximum length of 1 in code points (in \"0123456789012345678901234567890123456789...\")",
    ),
    (
        "\\u",
        0,
        1,
        "MAX_LENGTH",
        1,
        "pattern is longer than the maximum length of 1 in code points",
        "pattern is longer than the maximum length of 1 in code points (in \"\\u005Cu\")",
    ),
    (
        "ab\\",
        5,
        1024,
        "MIN_LENGTH",
        5,
        "pattern is shorter than the minimum length of 5 in code points",
        "pattern is shorter than the minimum length of 5 in code points (in \"ab\\\")",
    ),
    (
        "ab\\u",
        5,
        1024,
        "MIN_LENGTH",
        5,
        "pattern is shorter than the minimum length of 5 in code points",
        "pattern is shorter than the minimum length of 5 in code points (in \"ab\\u005Cu\")",
    ),
    (
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\uxxxx",
        0,
        5,
        "MAX_LENGTH",
        5,
        "pattern is longer than the maximum length of 5 in code points",
        "pattern is longer than the maximum length of 5 in code points (in \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\...\")",
    ),
    (
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\\\u",
        0,
        5,
        "MAX_LENGTH",
        5,
        "pattern is longer than the maximum length of 5 in code points",
        "pattern is longer than the maximum length of 5 in code points (in \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\\\\...\")",
    ),
    (
        "\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}",
        0,
        40,
        "MAX_LENGTH",
        40,
        "pattern is longer than the maximum length of 40 in code points",
        "pattern is longer than the maximum length of 40 in code points (in \"\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}\u{E9}...\")",
    ),
    (
        "\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}",
        41,
        1024,
        "MIN_LENGTH",
        41,
        "pattern is shorter than the minimum length of 41 in code points",
        "pattern is shorter than the minimum length of 41 in code points (in \"\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\u{1F600}\")",
    ),
];

fn syntax(pattern: &str) -> ltr8_iregex::SyntaxError {
    match IRegex::parse(pattern) {
        Err(IRegexError::Syntax(error)) => error,
        other => panic!("{pattern:?} should be refused as no I-Regexp: {other:?}"),
    }
}

#[test]
fn a_syntax_errors_message_is_the_hubs_for_each_window_edge_and_each_backslash() {
    for &(pattern, description, position, message) in REFUSALS {
        let error = syntax(pattern);
        assert_eq!(error.description(), description, "{pattern:?}");
        assert_eq!(error.position(), position, "{pattern:?}");
        assert_eq!(error.message(), message, "{pattern:?}");
        assert_eq!(error.to_string(), message, "{pattern:?}");
        assert_eq!(error.pattern(), pattern);
    }
}

#[test]
fn a_constraint_errors_message_quotes_the_pattern_from_its_start() {
    for &(pattern, min, max, constraint, limit, description, message) in LENGTHS {
        let parser = IRegexParser::builder()
            .min_length(min)
            .max_length(max)
            .build()
            .expect("a parser");
        let Err(IRegexError::Constraint(error)) = parser.parse(pattern) else {
            panic!("{pattern:?} should be refused for its length");
        };
        let named = match error.constraint() {
            Constraint::MinLength => "MIN_LENGTH",
            _ => "MAX_LENGTH",
        };
        assert_eq!((named, error.limit()), (constraint, limit), "{pattern:?}");
        assert_eq!(error.description(), description, "{pattern:?}");
        assert_eq!(error.message(), message, "{pattern:?}");
        assert_eq!(error.to_string(), message, "{pattern:?}");
    }
}

/// The window the hub states, computed here by the rule's own words, from the code points of the
/// pattern: 40 of them from `max(0, min(position - 20, length - 40))`, `...` after the opening
/// quote where they do not begin the pattern and before the closing quote where they do not end it.
fn window(pattern: &[char], position: usize) -> String {
    let length = pattern.len();
    let start = position.saturating_sub(20).min(length.saturating_sub(40));
    let end = (start + 40).min(length);
    format!(
        "\"{}{}{}\"",
        if start > 0 { "..." } else { "" },
        pattern[start..end].iter().collect::<String>(),
        if end < length { "..." } else { "" }
    )
}

/// Every length of a pattern from 1 to 100 code points and every position of the fault in it, the
/// code points of one, two, three and four bytes of UTF-8 among them, so that a window counted in
/// bytes parts from one counted in code points.
#[test]
fn the_window_is_40_code_points_about_the_position_for_every_length_and_position() {
    const FILLER: [char; 5] = ['a', '\u{E9}', '\u{20AC}', '\u{1F600}', 'b'];
    let mut checked = 0;
    for length in 1..=100 {
        for position in 0..length {
            let pattern: Vec<char> = (0..length)
                .map(|at| if at == position { ')' } else { FILLER[at % 5] })
                .collect();
            let text: String = pattern.iter().collect();
            let error = syntax(&text);
            assert_eq!(error.position(), position);
            assert_eq!(
                error.message(),
                format!(
                    "unexpected ')' (at position {position} in {})",
                    window(&pattern, position)
                ),
                "{length} code points, the fault at {position}"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 5050);
}

/// A refusal for the length shows the first 40 whatever the position of a fault: it has none.
#[test]
fn a_length_refusal_shows_the_first_40_code_points_of_a_longer_pattern() {
    let parser = IRegexParser::builder()
        .max_length(1)
        .build()
        .expect("a parser");
    for length in [2, 39, 40, 41, 100] {
        let text: String = (0..length)
            .map(|at| char::from(b'a' + (at % 26) as u8))
            .collect();
        let Err(IRegexError::Constraint(error)) = parser.parse(&text) else {
            panic!("{length} code points should be refused");
        };
        let shown: String = text.chars().take(40).collect();
        let more = if length > 40 { "..." } else { "" };
        assert_eq!(
            error.message(),
            format!(
                "pattern is longer than the maximum length of 1 in code points (in \"{shown}{more}\")"
            ),
            "{length}"
        );
    }
}
