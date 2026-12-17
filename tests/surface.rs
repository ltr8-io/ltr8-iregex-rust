//! What a program that uses the library sees: the types, the errors and the source of categories.

use std::collections::HashSet;
use std::error::Error;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::thread;

use ltr8_iregex::{
    BuildError, Constraint, GeneralCategory, IRegex, IRegexParser, IRegexParserError, Limit,
    LimitError, Reason, SyntaxError, UNICODE_VERSION,
};

fn syntax(pattern: &str) -> SyntaxError {
    match IRegex::parse(pattern) {
        Err(IRegexParserError::Syntax(error)) => error,
        other => panic!("{pattern:?} should be refused as no I-Regexp: {other:?}"),
    }
}

const EXPECTED_PADCOUNT: [bool; 6] = [false, true, true, true, false, false];

#[test]
fn the_types_are_send_and_sync() {
    fn is_send_and_sync<T: Send + Sync + 'static>() {}
    is_send_and_sync::<IRegex>();
    is_send_and_sync::<IRegexParser>();
    is_send_and_sync::<IRegexParserError>();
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
fn a_syntax_error_says_what_and_where_and_holds_nothing_of_the_pattern() {
    let error = syntax("\u{e9}\\d");
    assert_eq!(error.reason(), Reason::InvalidEscape);
    assert_eq!(error.description(), "invalid I-Regexp escape");
    // A position is a code point's index and no byte offset: the `\` is at byte 2.
    assert_eq!(error.position(), 1);
    assert_eq!(error.to_string(), "invalid I-Regexp escape (at position 1)");
    assert_eq!(error.message(), error.to_string());
    let wrapped = IRegex::parse("\u{e9}\\d").expect_err("refused");
    assert_eq!(wrapped.to_string(), error.to_string());
    // `Display` shows the inner error whole, so a chain must not show it a second time.
    assert!(wrapped.source().is_none());
    assert_eq!(IRegexParserError::from(error.clone()), wrapped);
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
        ("a{2,1}", Reason::QuantityOutOfOrder),
    ];
    let mut seen = HashSet::new();
    for (pattern, reason) in cases {
        assert_eq!(syntax(pattern).reason(), reason, "{pattern:?}");
        seen.insert(reason);
    }
    assert_eq!(seen.len(), cases.len());
}

fn limit(pattern: &str) -> LimitError {
    match IRegex::parse(pattern) {
        Err(IRegexParserError::Limit(error)) => error,
        other => panic!("{pattern:?} should be refused as past a limit: {other:?}"),
    }
}

#[test]
fn each_limit_has_a_pattern_a_figure_and_a_position() {
    let nested = "(".repeat(1001);
    let cases = [
        ("a{2147483648}", Limit::Quantity, 2_147_483_647, 1),
        ("a{200000}", Limit::Expansion, 200_000, 1),
        (&nested, Limit::Nesting, 1_000, 1000),
    ];
    for (pattern, limit_passed, bound, position) in cases {
        let error = limit(pattern);
        assert_eq!(error.limit(), limit_passed, "{pattern:?}");
        assert_eq!(error.bound(), bound, "{pattern:?}");
        assert_eq!(error.position(), position, "{pattern:?}");
        assert_eq!(error.to_string(), error.message());
        assert_eq!(
            error.to_string(),
            format!("{} (at position {position})", error.description())
        );
        let wrapped = IRegexParserError::from(error.clone());
        assert_eq!(wrapped.to_string(), error.to_string());
        assert!(wrapped.source().is_none());
        assert_eq!(wrapped, IRegexParserError::Limit(error));
    }
    // A quantifier of 2^31 - 1 is no limit, and a quantifier out of order is syntax.
    assert_eq!(syntax("a{2,1}").reason(), Reason::QuantityOutOfOrder);
}

#[test]
fn a_length_is_judged_first_and_is_no_syntax_error() {
    // A pattern of a refused length is refused for that whatever it holds.
    let parser = IRegexParser::builder()
        .min_length(2)
        .build()
        .expect("a parser");
    let Err(IRegexParserError::Constraint(short)) = parser.parse(")") else {
        panic!("not refused")
    };
    assert_eq!(short.constraint(), Constraint::MinLength);
    assert_eq!(short.bound(), Some(2));
    assert_eq!(
        short.description(),
        "pattern is shorter than the minimum length of 2 in code points"
    );
    assert_eq!(
        short.to_string(),
        "pattern is shorter than the minimum length of 2 in code points"
    );
    let long = ")".repeat(1025);
    let Err(IRegexParserError::Constraint(long)) = IRegex::parse(&long) else {
        panic!("not refused")
    };
    assert_eq!(
        (long.constraint(), long.bound()),
        (Constraint::MaxLength, Some(1024))
    );
    assert_eq!(
        long.to_string(),
        "pattern is longer than the maximum length of 1024 in code points"
    );
    // At the limit it is read.
    assert!(IRegex::parse(&"a".repeat(1024)).is_ok());
    // In code points, and not in bytes of UTF-8: 1,024 of four bytes each are read.
    assert!(IRegex::parse(&"\u{1F600}".repeat(1024)).is_ok());
    assert!(IRegex::parse(&format!("{}a", "\u{1F600}".repeat(1024))).is_err());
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
    let matching = Arc::new(AtomicBool::new(false));
    let asked = Arc::new(AtomicUsize::new(0));
    let (during, count) = (Arc::clone(&matching), Arc::clone(&asked));
    let parser = IRegexParser::builder()
        .general_category(move |c: char| {
            assert!(during.load(SeqCst), "asked while a pattern was read");
            count.fetch_add(1, SeqCst);
            if c.is_ascii_digit() {
                GeneralCategory::Nd
            } else {
                GeneralCategory::Cn
            }
        })
        .build()
        .expect("a parser");
    let digits = parser.parse(r"\p{Nd}+[^\P{Nd}x]").expect("a pattern");
    let letters = parser.parse("[a-z]+").expect("a pattern");
    matching.store(true, SeqCst);
    assert!(letters.matches("abc"));
    // The ranges of `[a-z]` do not decide an upper-case letter, and no category is tested for it.
    assert!(!letters.matches("ABC"));
    assert!(!letters.matches("ab\u{300}"));
    assert_eq!(asked.load(SeqCst), 0, "no category test, no question");
    assert!(digits.matches("123"));
    assert!(!digits.matches("12a"));
    assert!(!digits.matches("12x"));
    assert!(asked.load(SeqCst) > 0);
}

#[test]
fn a_source_may_be_any_function_a_boxed_closure_or_a_reference() {
    fn nd_for_digits(c: char) -> GeneralCategory {
        if c.is_ascii_digit() {
            GeneralCategory::Nd
        } else {
            GeneralCategory::Cn
        }
    }
    let boxed: Box<dyn Fn(char) -> GeneralCategory + Send + Sync> = Box::new(nd_for_digits);
    let referenced: &'static (dyn Fn(char) -> GeneralCategory + Send + Sync) = &nd_for_digits;
    let shared = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&shared);
    let counting = move |c: char| {
        counted.fetch_add(1, SeqCst);
        nd_for_digits(c)
    };
    for regex in [
        IRegex::parse_with(r"\p{Nd}+", nd_for_digits),
        IRegex::parse_with(r"\p{Nd}+", boxed),
        IRegex::parse_with(r"\p{Nd}+", referenced),
        IRegex::parse_with(r"\p{Nd}+", counting),
    ] {
        let regex = regex.expect("a pattern");
        assert!(regex.matches("2026"));
        assert!(!regex.matches("20x6"));
    }
    assert!(shared.load(SeqCst) > 0, "a closure's state is the caller's");
}

#[test]
fn patterns_of_one_parser_are_equal_where_their_texts_are_and_those_of_two_are_not() {
    fn digits(c: char) -> GeneralCategory {
        if c.is_ascii_digit() {
            GeneralCategory::Nd
        } else {
            GeneralCategory::Cn
        }
    }
    let one = IRegexParser::builder()
        .general_category(digits)
        .build()
        .expect("a parser");
    let clone = one.clone();
    let two = IRegexParser::builder()
        .general_category(digits)
        .build()
        .expect("a parser");
    let text = r"\p{Nd}+";
    let first = one.parse(text).expect("a pattern");
    // One parser, its clone, and the pattern's own clone share the source.
    assert_eq!(first, one.parse(text).expect("a pattern"));
    assert_eq!(first, clone.parse(text).expect("a pattern"));
    assert_eq!(first, first.clone());
    assert_ne!(first, one.parse(r"\p{Nd}").expect("a pattern"));
    // Two parsers given a source each are not equal, though the source is one function.
    assert_ne!(first, two.parse(text).expect("a pattern"));
    assert_ne!(
        IRegex::parse_with(text, digits).expect("a pattern"),
        IRegex::parse_with(text, digits).expect("a pattern")
    );
    // A pattern of the library's own table is equal to another of it, and to none of a source.
    assert_eq!(
        IRegex::parse(text).expect("a pattern"),
        IRegex::parse(text).expect("a pattern")
    );
    assert_ne!(first, IRegex::parse(text).expect("a pattern"));
    // Equal patterns hash alike.
    let set: HashSet<IRegex> = [first.clone(), clone.parse(text).expect("a pattern")].into();
    assert_eq!(set.len(), 1);
}

#[test]
fn the_order_of_a_sources_questions_is_the_order_of_the_program() {
    // A source that is not pure, which the documentation forbids, shows the order of its
    // questions: it says `Lu` to the first and nothing to the rest. The branch that comes second
    // in the pattern is asked first, as every port does.
    let first_is_lu = || {
        let calls = AtomicUsize::new(0);
        move |_: char| {
            if calls.fetch_add(1, SeqCst) == 0 {
                GeneralCategory::Lu
            } else {
                GeneralCategory::Cn
            }
        }
    };
    let regex = IRegex::parse_with(r"\p{Lu}x|\p{Ll}y", first_is_lu()).expect("a pattern");
    assert!(!regex.matches("ax"));
    assert!(!regex.matches("ay"));
    let regex = IRegex::parse_with(r"\p{Ll}x|\p{Lu}y", first_is_lu()).expect("a pattern");
    assert!(regex.matches("ay"));
}

#[test]
fn a_long_run_of_one_source_asks_in_the_same_order_whatever_the_padding() {
    // The hub's padcount corpus: a group repeated past the point that the program is wide.
    // The answers come from a counter, so a change in the order of the questions shows.
    let counter = AtomicUsize::new(0);
    let source = move |_: char| match counter.fetch_add(1, SeqCst) % 3 {
        0 => GeneralCategory::Nd,
        1 => GeneralCategory::Pe,
        _ => GeneralCategory::Lu,
    };
    let regex =
        IRegex::parse_with("([^\\p{Nd}]+\u{FFFD}|\\P{Pe})(|){600}", source).expect("a pattern");
    let verdicts: Vec<bool> = ["", "a", "\u{FFFD}", "a\u{FFFD}", "ab", "aa\u{FFFD}"]
        .iter()
        .map(|text| regex.matches(text))
        .collect();
    assert_eq!(verdicts, EXPECTED_PADCOUNT);
}

#[test]
fn a_panicking_source_leaves_the_next_match_right() {
    fn is_unwind_safe<T: UnwindSafe + RefUnwindSafe>() {}
    is_unwind_safe::<IRegex>();
    is_unwind_safe::<IRegexParser>();
    is_unwind_safe::<IRegexParserError>();
    is_unwind_safe::<BuildError>();

    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let regex = IRegex::parse_with(r"(\p{Nd}|a)+", move |c: char| {
        if counted.fetch_add(1, SeqCst) == 2 {
            panic!("a source that fails once");
        }
        if c.is_ascii_digit() {
            GeneralCategory::Nd
        } else {
            GeneralCategory::Cn
        }
    })
    .expect("a pattern");
    // The panic is the source's, so a caller who catches it holds a pattern that still answers.
    let outcome = std::panic::catch_unwind(|| regex.matches("12345"));
    assert!(outcome.is_err());
    assert!(regex.matches("12345"));
    assert!(regex.matches("1a2"));
    assert!(!regex.matches("1b2"));
}

#[test]
fn a_parser_and_its_builder_have_debug_and_a_pattern_is_read_from_str() {
    let builder = IRegexParser::builder().max_length(2000);
    assert_eq!(
        format!("{builder:?}"),
        "IRegexParserBuilder { min_length: 0, max_length: 2000, source: None }"
    );
    let with_source = builder.general_category(|_| GeneralCategory::Cn);
    assert!(format!("{with_source:?}").ends_with("source: Some(\"custom\") }"));
    let parser = with_source.build().expect("a parser");
    assert!(format!("{parser:?}").starts_with("IRegexParser { min_length: 0, max_length: 2000"));

    let regex: IRegex = "a{2}".parse().expect("a pattern");
    assert!(regex.matches("aa"));
    assert_eq!(regex, IRegex::parse("a{2}").expect("a pattern"));
    let Err(IRegexParserError::Syntax(error)) = "a{2".parse::<IRegex>() else {
        panic!("read")
    };
    assert_eq!(error.position(), 1);
}

#[test]
fn a_build_error_says_which_option_is_wrong() {
    let above = IRegexParser::builder().max_length(8193).build();
    assert_eq!(above.unwrap_err().to_string(), "max_length is above 8192");
    let inverted = IRegexParser::builder().min_length(5).max_length(4).build();
    assert_eq!(
        inverted.unwrap_err().to_string(),
        "min_length is above max_length"
    );
    assert_eq!(
        IRegexParser::builder()
            .max_length(0)
            .build()
            .unwrap_err()
            .to_string(),
        "max_length is below 1"
    );
}

#[test]
fn the_expansion_is_refused_at_the_position_the_hub_states() {
    for (pattern, position) in [("(a{150000}){2}", 11), ("a{199999}b*", 10)] {
        let error = limit(pattern);
        assert_eq!(error.limit(), Limit::Expansion, "{pattern}");
        assert_eq!(error.position(), position, "{pattern}");
    }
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

/// The library depends on ltr8-unicode-units and on nothing else, and that depends on nothing. The
/// dependency is the released crate, from crates.io.
#[test]
fn the_library_depends_on_ltr8_unicode_units_alone() {
    let manifest = include_str!("../Cargo.toml");
    // Every table whose header holds `dependencies` is refused but the two this crate has, so a
    // target's table or `[dependencies.name]` does not pass.
    let headers: Vec<&str> = manifest
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('[') && line.contains("dependencies"))
        .collect();
    assert_eq!(headers, ["[dependencies]", "[dev-dependencies]"]);
    let section = manifest
        .split("[dependencies]")
        .nth(1)
        .and_then(|rest| rest.split("\n[").next())
        .expect("a dependencies section");
    let lines: Vec<&str> = section
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("ltr8-unicode-units = "), "{lines:?}");
    assert_eq!(lines[0], "ltr8-unicode-units = \"1.0\"");
    // The lock's blocks are compared whole. It lists the dev-dependency that reads the suite too.
    let lock = include_str!("../Cargo.lock");
    let block = |name: &str| -> &str {
        let first = lock
            .find(&format!("name = \"{name}\"\n"))
            .expect("a package");
        let block = &lock[first..];
        &block[..block.find("\n\n").unwrap_or(block.len())]
    };
    assert_eq!(
        block("ltr8-iregex"),
        "name = \"ltr8-iregex\"\nversion = \"1.1.0\"\ndependencies = [\n \"ltr8-unicode-units\",\n \"serde_json\",\n]"
    );
    let units = block("ltr8-unicode-units");
    assert!(units.contains("\nversion = \"1.0."), "{units}");
    assert!(
        units.contains("\nsource = \"registry+https://github.com/rust-lang/crates.io-index\""),
        "{units}"
    );
    assert!(!units.contains("dependencies"), "{units}");
}
