//! A pattern's length counts code points, however many octets of UTF-8 each takes, and octets that
//! are no UTF-8 count one for each maximal subpart (Unicode section 3.9).

use ltr8_iregex::{Constraint, IRegex, IRegexParser, IRegexParserError};
use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

/// One code point of one, two, three and four octets of UTF-8.
const WIDTHS: [(&str, char); 4] = [
    ("one octet", 'a'),
    ("two octets", '\u{E9}'),
    ("three octets", '\u{20AC}'),
    ("four octets", '\u{1F600}'),
];

fn parser(min: usize, max: usize) -> IRegexParser {
    IRegexParser::builder()
        .min_length(min)
        .max_length(max)
        .build()
        .expect("a parser")
}

fn refused(parser: &IRegexParser, pattern: &str) -> Constraint {
    match parser.parse(pattern) {
        Err(IRegexParserError::Constraint(error)) => error.constraint(),
        other => panic!("{} code points: {other:?}", pattern.chars().count()),
    }
}

#[test]
fn a_pattern_of_the_greatest_length_is_read_whatever_its_code_points_take() {
    for (limit, parser) in [(1024, parser(0, 1024)), (8192, parser(0, 8192))] {
        for (width, c) in WIDTHS {
            let at_the_limit = c.to_string().repeat(limit);
            assert!(parser.parse(&at_the_limit).is_ok(), "{limit} of {width}");
            let past = format!("{at_the_limit}a");
            assert_eq!(refused(&parser, &past), Constraint::MaxLength, "{width}");
            // One code point less than the limit, of the widest code point, is read too.
            let short = c.to_string().repeat(limit - 1);
            assert!(parser.parse(&short).is_ok(), "{width}");
        }
    }
    // The default is the first of the two.
    assert!(IRegex::parse(&"\u{1F600}".repeat(1024)).is_ok());
    assert!(IRegex::parse(&"\u{1F600}".repeat(1025)).is_err());
}

/// A text of at most the limit's octets is within it, and one of more than four times the limit's
/// is past it, and in neither does the library read the text to say so. In the band between it
/// reads the code points, and counts them.
#[test]
fn a_length_is_judged_alike_in_each_band_of_the_octets() {
    let parser = parser(0, 1024);
    assert!(parser.parse(&"a".repeat(1024)).is_ok()); // 1,024 octets
    assert_eq!(refused(&parser, &"a".repeat(1025)), Constraint::MaxLength);
    assert!(parser.parse(&"\u{20AC}".repeat(1024)).is_ok()); // 3,072 octets
    assert!(parser.parse(&"\u{1F600}".repeat(1024)).is_ok()); // 4,096 octets
    let past = format!("{}a", "\u{1F600}".repeat(1024)); // 4,097 octets
    assert_eq!(refused(&parser, &past), Constraint::MaxLength);
    assert_eq!(
        refused(&parser, &"\u{1F600}".repeat(1025)),
        Constraint::MaxLength
    );
}

#[test]
fn the_least_length_counts_code_points_too() {
    for (width, c) in WIDTHS {
        let one = c.to_string();
        assert_eq!(
            refused(&parser(2, 1024), &one),
            Constraint::MinLength,
            "{width}"
        );
        assert!(parser(2, 1024).parse(&one.repeat(2)).is_ok(), "{width}");
        assert!(parser(1, 1024).parse(&one).is_ok(), "{width}");
        // At the upper bound: 8,191 are one short of 8,192, in every width.
        let least = parser(8192, 8192);
        assert_eq!(
            refused(&least, &one.repeat(8191)),
            Constraint::MinLength,
            "{width}"
        );
        assert!(least.parse(&one.repeat(8192)).is_ok(), "{width}");
    }
}

/// A `&str` holds no octet that is no UTF-8, so a pattern never reaches the library's check with
/// one. The check is units' own, and these are the counts it gives such octets at the limits the
/// library sets, so that a pin that moves them is seen: one for each maximal subpart.
#[test]
fn octets_that_are_no_utf8_count_one_for_each_maximal_subpart_at_the_limits() {
    // A unit of octets, and the maximal subparts it is: a sequence cut short is one, and each
    // octet of an overlong form, of an encoded surrogate and of a value past U+10FFFF is one.
    let units: [(&[u8], usize); 6] = [
        (b"\xE2\x82", 1),
        (b"\xF0\x9F\x98", 1),
        (b"\xC0\x80", 2),
        (b"\xED\xA0\x80", 3),
        (b"\xF4\x90\x80\x80", 4),
        (b"\xFF", 1),
    ];
    for limit in [1024, 8192] {
        for (unit, each) in units {
            let repeats = limit / each;
            let total = repeats * each;
            let text = unit.repeat(repeats);
            assert_eq!(code_point_length(&text), total, "{unit:?}");
            // Exactly `total` subparts are within a limit of `total`, and one more is past it.
            assert!(!is_longer_than_code_points_bytes(&text, total), "{unit:?}");
            assert!(
                is_longer_than_code_points_bytes(&text, total - 1),
                "{unit:?}"
            );
            assert!(!is_shorter_than_code_points_bytes(&text, total), "{unit:?}");
            assert!(
                is_shorter_than_code_points_bytes(&text, total + 1),
                "{unit:?}"
            );
            // A subpart is one before an `a` and before the start of another.
            let after = [&text[..], b"a"].concat();
            assert_eq!(code_point_length(&after), total + 1, "{unit:?}");
            assert!(is_longer_than_code_points_bytes(&after, total), "{unit:?}");
            assert!(
                !is_longer_than_code_points_bytes(&after, total + 1),
                "{unit:?}"
            );
        }
    }
}
