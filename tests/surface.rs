//! What a program that uses the library sees: the types, the errors and the source of categories.

use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::thread;

use ltr8_iregex::{
    BuildError, Constraint, GeneralCategory, GeneralCategorySource, IRegex, IRegexError,
    IRegexParser, Reason, SyntaxError, UNICODE_VERSION,
};

fn syntax(pattern: &str) -> SyntaxError {
    match IRegex::parse(pattern) {
        Err(IRegexError::Syntax(error)) => error,
        other => panic!("{pattern:?} should be refused as no I-Regexp: {other:?}"),
    }
}

#[test]
fn the_types_are_send_and_sync() {
    fn is_send_and_sync<T: Send + Sync + 'static>() {}
    is_send_and_sync::<IRegex>();
    is_send_and_sync::<IRegexParser>();
    is_send_and_sync::<IRegexError>();
    is_send_and_sync::<SyntaxError>();
    is_send_and_sync::<GeneralCategory>();
    is_send_and_sync::<BuildError>();
}

#[test]
fn one_pattern_is_shared_between_threads() {
    let regex = Arc::new(IRegex::parse("(ab|cd)+e?").expect("a pattern"));
    let threads: Vec<_> = (0..8)
        .map(|n| {
            let regex = Arc::clone(&regex);
            thread::spawn(move || {
                let input = "abcd".repeat(100 + n);
                (regex.matches(&input), regex.matches(&format!("{input}x")))
            })
        })
        .collect();
    for handle in threads {
        assert_eq!(handle.join().expect("a thread"), (true, false));
    }
}

#[test]
fn a_pattern_matches_the_whole_input_and_never_searches() {
    let regex = IRegex::parse("[a-z]+").expect("a pattern");
    assert!(regex.matches("abc"));
    assert!(!regex.matches(""));
    assert!(!regex.matches("abc1"));
    assert!(!regex.matches("1abc"));
    let anchors = IRegex::parse("^a$").expect("a pattern");
    assert!(anchors.matches("^a$") && !anchors.matches("a"));
    assert!(IRegex::parse("").expect("the empty pattern").matches(""));
    assert!(!IRegex::parse("").expect("the empty pattern").matches("a"));
}

#[test]
fn a_dot_is_a_character_and_no_line_break() {
    let dot = IRegex::parse(".").expect("a pattern");
    for yes in ["a", "\u{e9}", "\u{1F600}", "\u{2028}", "\u{85}", "\0", "\t"] {
        assert!(dot.matches(yes), "{yes:?}");
    }
    for no in ["", "\n", "\r", "ab", "\u{1F600}\u{1F600}"] {
        assert!(!dot.matches(no), "{no:?}");
    }
}

#[test]
fn bytes_that_are_no_utf8_match_nothing() {
    let asked = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&asked);
    let source = move |_: char| {
        counter.fetch_add(1, SeqCst);
        GeneralCategory::Lu
    };
    let regex = IRegex::parse_with(r"(\p{Lu}|.)*", source).expect("a pattern");
    assert!(regex.matches_bytes(b"abc"));
    assert!(regex.matches_bytes("\u{1F600}x".as_bytes()));
    let before = asked.load(SeqCst);
    for bad in [
        &b"ab\xFF"[..],
        b"\xC0\x80",
        b"\xED\xA0\x80",
        b"\xF4\x90\x80\x80",
        b"\xE2\x82",
    ] {
        assert!(!regex.matches_bytes(bad), "{bad:?}");
    }
    // The bytes are judged before anything is matched, so the source is asked nothing of them.
    assert_eq!(asked.load(SeqCst), before);
    assert!(regex.matches_bytes(b""));
}

#[test]
fn a_syntax_error_says_what_where_and_of_which_pattern() {
    let error = syntax("\u{e9}\\d");
    assert_eq!(error.reason(), Reason::InvalidEscape);
    assert_eq!(error.description(), "'\\d' is not a valid I-Regexp escape");
    // A position is a code point's index and no byte offset: the `\` is at byte 2.
    assert_eq!(error.position(), 1);
    assert_eq!(error.pattern(), "\u{e9}\\d");
    assert_eq!(
        error.to_string(),
        "'\\d' is not a valid I-Regexp escape (at position 1 in \"\u{e9}\\d\")"
    );
    assert_eq!(error.message(), error.to_string());
    let wrapped = IRegex::parse("\u{e9}\\d").expect_err("refused");
    assert_eq!(wrapped.to_string(), error.to_string());
    assert!(wrapped.source().is_some());
    assert_eq!(IRegexError::from(error.clone()), wrapped);
}

#[test]
fn each_reason_has_a_pattern() {
    let cases = [
        ("*", Reason::AtomExpected),
        (")", Reason::UnmatchedCloseParenthesis),
        ("(a", Reason::UnclosedGroup),
        ("a\\", Reason::TrailingBackslash),
        ("\\d", Reason::InvalidEscape),
        ("\\p", Reason::CategoryOpenBraceExpected),
        ("\\p{L", Reason::CategoryCloseBraceExpected),
        ("\\p{Cs}", Reason::UnknownCategory),
        ("[a", Reason::UnterminatedClass),
        ("[]", Reason::EmptyClass),
        ("[a-[]", Reason::ClassCharacter),
        ("[\\", Reason::TrailingBackslashInClass),
        ("[b-a]", Reason::RangeOutOfOrder),
        ("a{", Reason::QuantityExpected),
        ("a{2", Reason::QuantityCloseBraceExpected),
        ("a{2147483648}", Reason::QuantityTooLarge),
        ("a{2,1}", Reason::QuantityOutOfOrder),
        ("a{200000}", Reason::TooManyStates),
        (&"(".repeat(1001), Reason::NestedTooDeeply),
    ];
    let mut seen = HashSet::new();
    for (pattern, reason) in cases {
        assert_eq!(syntax(pattern).reason(), reason, "{pattern:?}");
        seen.insert(reason);
    }
    assert_eq!(seen.len(), cases.len());
}

#[test]
fn a_length_is_judged_first_and_is_no_syntax_error() {
    // A pattern of a refused length is refused for that whatever it holds.
    let parser = IRegexParser::builder()
        .min_length(2)
        .build()
        .expect("a parser");
    let Err(IRegexError::Constraint(short)) = parser.parse(")") else {
        panic!("not refused")
    };
    assert_eq!(short.constraint(), Constraint::MinLength);
    assert_eq!(short.limit(), 2);
    assert_eq!(
        short.description(),
        "pattern is shorter than the minimum length of 2 in UTF-8 bytes"
    );
    assert_eq!(
        short.to_string(),
        "pattern is shorter than the minimum length of 2 in UTF-8 bytes (in \")\")"
    );
    assert_eq!(short.pattern(), ")");
    let long = ")".repeat(1025);
    let Err(IRegexError::Constraint(long)) = IRegex::parse(&long) else {
        panic!("not refused")
    };
    assert_eq!(
        (long.constraint(), long.limit()),
        (Constraint::MaxLength, 1024)
    );
    assert!(long.to_string().ends_with("...\")"));
    // At the limit it is read.
    assert!(IRegex::parse(&"a".repeat(1024)).is_ok());
    // In bytes of UTF-8, and not in characters.
    assert!(IRegex::parse(&"\u{1F600}".repeat(256)).is_ok());
    assert!(IRegex::parse(&format!("{}a", "\u{1F600}".repeat(256))).is_err());
    let raised = IRegexParser::builder()
        .max_length(8192)
        .build()
        .expect("a parser");
    assert!(raised.parse(&"a".repeat(8192)).is_ok());
    assert!(raised.parse(&"a".repeat(8193)).is_err());
}

#[test]
fn options_that_make_no_parser_are_refused_when_built() {
    let build = |min: usize, max: usize| {
        IRegexParser::builder()
            .min_length(min)
            .max_length(max)
            .build()
    };
    assert!(build(0, 1).is_ok());
    assert!(build(1, 1).is_ok());
    assert!(build(0, 8192).is_ok());
    assert!(build(8192, 8192).is_ok());
    assert_eq!(build(0, 0).unwrap_err(), BuildError::MaxLengthBelowOne);
    assert_eq!(
        build(0, 8193).unwrap_err(),
        BuildError::MaxLengthAboveUpperBound
    );
    assert_eq!(
        build(2, 1).unwrap_err(),
        BuildError::MinLengthAboveMaxLength
    );
    // A least length above the default needs a greatest beside it.
    assert_eq!(
        IRegexParser::builder()
            .min_length(1025)
            .build()
            .unwrap_err(),
        BuildError::MinLengthAboveMaxLength
    );
    assert!(
        IRegexParser::builder()
            .min_length(1025)
            .max_length(2000)
            .build()
            .is_ok()
    );
    assert_eq!(
        BuildError::MaxLengthBelowOne.to_string(),
        "max_length is below 1"
    );
}

#[test]
fn a_source_is_asked_only_while_matching_and_only_when_a_test_needs_it() {
    static MATCHING: AtomicBool = AtomicBool::new(false);
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    struct Digits;
    impl GeneralCategorySource for Digits {
        fn general_category(&self, c: char) -> GeneralCategory {
            assert!(MATCHING.load(SeqCst), "asked while a pattern was read");
            ASKED.fetch_add(1, SeqCst);
            if c.is_ascii_digit() {
                GeneralCategory::Nd
            } else {
                GeneralCategory::Cn
            }
        }
    }
    let parser = IRegexParser::builder()
        .general_category(Digits)
        .build()
        .expect("a parser");
    let digits = parser.parse(r"\p{Nd}+[^\P{Nd}x]").expect("a pattern");
    let letters = parser.parse("[a-z]+").expect("a pattern");
    MATCHING.store(true, SeqCst);
    assert!(letters.matches("abc"));
    assert_eq!(ASKED.load(SeqCst), 0, "no category test, no question");
    assert!(digits.matches("123"));
    assert!(!digits.matches("12a"));
    assert!(!digits.matches("12x"));
    assert!(ASKED.load(SeqCst) > 0);
    // Patterns of one parser share its source, so they are equal where their texts are.
    assert_eq!(
        digits,
        parser.parse(r"\p{Nd}+[^\P{Nd}x]").expect("a pattern")
    );
    assert_ne!(
        digits,
        IRegex::parse(r"\p{Nd}+[^\P{Nd}x]").expect("a pattern")
    );
}

#[test]
fn a_source_answers_for_every_category_a_name_covers() {
    // One character of each category: its group and itself match, and no other does.
    let samples = [
        ('A', GeneralCategory::Lu),
        ('a', GeneralCategory::Ll),
        ('\u{1C5}', GeneralCategory::Lt),
        ('\u{2B0}', GeneralCategory::Lm),
        ('\u{5D0}', GeneralCategory::Lo),
        ('\u{300}', GeneralCategory::Mn),
        ('\u{903}', GeneralCategory::Mc),
        ('\u{20DD}', GeneralCategory::Me),
        ('0', GeneralCategory::Nd),
        ('\u{2160}', GeneralCategory::Nl),
        ('\u{B2}', GeneralCategory::No),
        ('_', GeneralCategory::Pc),
        ('-', GeneralCategory::Pd),
        ('(', GeneralCategory::Ps),
        (')', GeneralCategory::Pe),
        ('\u{AB}', GeneralCategory::Pi),
        ('\u{BB}', GeneralCategory::Pf),
        ('!', GeneralCategory::Po),
        (' ', GeneralCategory::Zs),
        ('\u{2028}', GeneralCategory::Zl),
        ('\u{2029}', GeneralCategory::Zp),
        ('+', GeneralCategory::Sm),
        ('$', GeneralCategory::Sc),
        ('^', GeneralCategory::Sk),
        ('\u{A9}', GeneralCategory::So),
        ('\u{7}', GeneralCategory::Cc),
        ('\u{AD}', GeneralCategory::Cf),
        ('\u{378}', GeneralCategory::Cn),
        ('\u{E000}', GeneralCategory::Co),
    ];
    for (c, category) in samples {
        // The library's own table, and a source that says the same, agree.
        let from_the_table =
            |name: &str| IRegex::parse(&format!("\\p{{{name}}}")).expect("a pattern");
        let own = from_the_table(category.as_str());
        let group = from_the_table(&category.as_str()[..1]);
        let complement = IRegex::parse(&format!("\\P{{{category}}}")).expect("a pattern");
        let text = c.to_string();
        assert!(
            own.matches(&text) && group.matches(&text) && !complement.matches(&text),
            "{c:?} {category}"
        );
        let said = IRegex::parse_with(&format!("\\p{{{category}}}"), move |_: char| category)
            .expect("a pattern");
        assert!(said.matches("x"));
        for other in samples.iter().filter(|(_, other)| *other != category) {
            assert!(
                !own.matches(&other.0.to_string()),
                "{} is {}",
                other.0,
                other.1
            );
        }
    }
    assert_eq!(UNICODE_VERSION, "18.0.0");
}

#[test]
fn a_parser_makes_patterns_that_are_equal_whatever_lengths_it_had() {
    let narrow = IRegexParser::builder()
        .max_length(8)
        .build()
        .expect("a parser");
    let wide = IRegexParser::builder()
        .max_length(8192)
        .build()
        .expect("a parser");
    assert_eq!(
        narrow.parse("a+").expect("a pattern"),
        wide.parse("a+").expect("a pattern")
    );
    let regex = IRegex::parse("a+").expect("a pattern");
    assert_eq!(regex, regex.clone());
    assert_eq!(regex.to_string(), "a+");
    assert_eq!(
        format!("{regex:?}"),
        "IRegex { pattern: \"a+\", source: None }"
    );
    let mut set = HashSet::new();
    set.insert(regex.clone());
    assert!(set.contains(&IRegex::parse("a+").expect("a pattern")));
}
