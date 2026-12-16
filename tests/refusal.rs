//! A refusal holds nothing of the pattern: its message is the description and the position, and no
//! field, `Debug` output or message names a code point of it. Each reason is reached below, with
//! characters planted in the pattern that no description of the library holds.

use ltr8_iregex::{Constraint, IRegex, IRegexParser, IRegexParserError, Limit, Reason};

/// Characters no description holds, in the widths of UTF-8 and a control character.
const SECRET: &str = "\u{2603}\u{1F600}\u{202E}\n\u{e9}";

/// A pattern for each reason, `{}` the planted characters where the fault or what comes before it
/// takes them.
const REFUSALS: [(&str, Reason, &str); 16] = [
    (
        "*{}",
        Reason::AtomExpected,
        "unexpected character where an atom was expected",
    ),
    (
        "{})",
        Reason::UnmatchedCloseParenthesis,
        "unexpected closing parenthesis",
    ),
    (
        "({}",
        Reason::UnclosedGroup,
        "expected a closing parenthesis",
    ),
    ("{}\\", Reason::TrailingBackslash, "trailing backslash"),
    ("{}\\{}", Reason::InvalidEscape, "invalid I-Regexp escape"),
    (
        "\\p{}",
        Reason::CategoryOpenBraceExpected,
        "expected an opening brace",
    ),
    (
        "{}\\p{L",
        Reason::CategoryCloseBraceExpected,
        "expected a closing brace",
    ),
    (
        "\\p{{}}",
        Reason::UnknownCategory,
        "invalid I-Regexp Unicode category",
    ),
    (
        "[{}",
        Reason::UnterminatedClass,
        "unterminated character class",
    ),
    ("{}[]", Reason::EmptyClass, "empty character class"),
    (
        "[{}[]",
        Reason::ClassCharacter,
        "invalid character inside a character class",
    ),
    (
        "[{}\\",
        Reason::TrailingBackslashInClass,
        "trailing backslash in character class",
    ),
    (
        "[\u{1F600}-\u{2603}]",
        Reason::RangeOutOfOrder,
        "character range is out of order",
    ),
    (
        "{}a{",
        Reason::QuantityExpected,
        "expected a decimal quantity",
    ),
    (
        "{}a{2",
        Reason::QuantityCloseBraceExpected,
        "expected a closing brace",
    ),
    (
        "{}a{2,1}",
        Reason::QuantityOutOfOrder,
        "quantifier bounds are out of order",
    ),
];

/// A pattern for each limit, as the table above has them.
const LIMITS: [(&str, Limit, i64, &str); 3] = [
    (
        "{}a{2147483648}",
        Limit::Quantity,
        2_147_483_647,
        "quantifier is too large",
    ),
    (
        "{}a{200000}",
        Limit::Expansion,
        200_000,
        "pattern expands to too many states to compile",
    ),
    (
        "NESTED",
        Limit::Nesting,
        1_000,
        "groups are nested too deeply",
    ),
];

fn pattern_of(template: &str) -> String {
    if template == "NESTED" {
        return format!("{SECRET}{}a{}", "(".repeat(1001), ")".repeat(1001));
    }
    let mut pattern = String::new();
    let mut rest = template;
    while let Some(at) = rest.find("{}") {
        pattern.push_str(&rest[..at]);
        pattern.push_str(SECRET);
        rest = &rest[at + 2..];
    }
    pattern.push_str(rest);
    pattern
}

fn holds_none_of_the_secret(text: &str) {
    for c in SECRET.chars() {
        assert!(!text.contains(c), "{c:?} in {text:?}");
        assert!(
            !text.contains(&format!("{{{:X}}}", u32::from(c))),
            "{c:?} in {text:?}"
        );
        assert!(
            !text.contains(&format!("{:04X}", u32::from(c))),
            "{c:?} in {text:?}"
        );
    }
}

#[test]
fn every_reason_is_refused_with_the_description_and_the_position_alone() {
    let parser = IRegexParser::builder()
        .max_length(8192)
        .build()
        .expect("a parser");
    for (template, reason, description) in REFUSALS {
        let pattern = pattern_of(template);
        let Err(IRegexParserError::Syntax(error)) = parser.parse(&pattern) else {
            panic!("{template:?} is not refused as a syntax error");
        };
        assert_eq!(error.reason(), reason, "{template:?}");
        assert_eq!(error.description(), description, "{template:?}");
        let message = format!("{description} (at position {})", error.position());
        assert_eq!(error.to_string(), message, "{template:?}");
        assert_eq!(error.message(), message, "{template:?}");
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            format!("{:?}", IRegexParserError::Syntax(error.clone())),
            IRegexParserError::Syntax(error.clone()).to_string(),
        ] {
            holds_none_of_the_secret(&shown);
        }
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[test]
fn a_limit_is_refused_with_the_description_the_position_and_the_figure_alone() {
    let parser = IRegexParser::builder()
        .max_length(8192)
        .build()
        .expect("a parser");
    for (template, limit, bound, description) in LIMITS {
        let pattern = pattern_of(template);
        let Err(IRegexParserError::Limit(error)) = parser.parse(&pattern) else {
            panic!("{template:?} is not refused as past a limit");
        };
        assert_eq!(error.limit(), limit, "{template:?}");
        assert_eq!(error.bound(), bound, "{template:?}");
        assert_eq!(error.description(), description, "{template:?}");
        let message = format!("{description} (at position {})", error.position());
        assert_eq!(error.to_string(), message, "{template:?}");
        assert_eq!(error.message(), message, "{template:?}");
        for shown in [
            error.to_string(),
            format!("{error:?}"),
            format!("{:?}", IRegexParserError::Limit(error.clone())),
            IRegexParserError::Limit(error.clone()).to_string(),
        ] {
            holds_none_of_the_secret(&shown);
        }
        assert!(std::error::Error::source(&error).is_none());
    }
}

#[test]
fn a_refusal_of_a_length_is_its_description_and_holds_nothing_of_the_pattern() {
    let pattern = SECRET.repeat(1024);
    let Err(IRegexParserError::Constraint(error)) = IRegex::parse(&pattern) else {
        panic!("not refused");
    };
    assert_eq!(error.constraint(), Constraint::MaxLength);
    let message = "pattern is longer than the maximum length of 1024 in code points";
    assert_eq!(error.description(), message);
    assert_eq!(error.to_string(), message);
    assert_eq!(error.message(), message);
    for shown in [error.to_string(), format!("{error:?}")] {
        holds_none_of_the_secret(&shown);
    }
    let parser = IRegexParser::builder()
        .min_length(100)
        .build()
        .expect("a parser");
    let Err(IRegexParserError::Constraint(short)) = parser.parse(SECRET) else {
        panic!("not refused");
    };
    assert_eq!(
        short.to_string(),
        "pattern is shorter than the minimum length of 100 in code points"
    );
    holds_none_of_the_secret(&format!("{short:?}"));
    assert!(std::error::Error::source(&short).is_none());
}
