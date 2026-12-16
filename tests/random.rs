//! Holds the library to a matcher written here, over small random patterns and inputs.
//!
//! The matcher shares nothing with the library: a pattern is drawn as a tree, written out as text
//! for the library to read, and matched from the tree by the set of places each part can end at.
//! Categories come from the suite's arithmetic source, which both sides ask.

use std::collections::BTreeSet;

use ltr8_iregex::{GeneralCategory, IRegex, IRegexParser, IRegexParserError};

/// A small generator, so that a failure is the same on every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }
}

const CATEGORIES: [GeneralCategory; 29] = {
    use GeneralCategory::*;
    [
        Lu, Ll, Lt, Lm, Lo, Mn, Mc, Me, Nd, Nl, No, Pc, Pd, Ps, Pe, Pi, Pf, Po, Zs, Zl, Zp, Sm, Sc,
        Sk, So, Cc, Cf, Cn, Co,
    ]
};

fn shared(c: char) -> GeneralCategory {
    let code_point = u64::from(c);
    CATEGORIES[((code_point * 7919 + code_point / 13) % 29) as usize]
}

/// The categories a name covers: one letter for the group, two for the category.
const NAMES: [&str; 12] = [
    "L", "Lu", "Ll", "N", "Nd", "P", "Po", "Z", "Zs", "S", "C", "Cn",
];

fn covers(name: &str, category: GeneralCategory) -> bool {
    category.as_str().starts_with(name)
}

/// Characters that a pattern is drawn from: the specials, which are written escaped, and others.
const ALPHABET: [char; 15] = [
    'a', 'b', 'c', '0', '-', '^', '.', '(', '\n', '\r', ' ', 'é', '😀', ']', '\u{2028}',
];

#[derive(Debug, Clone)]
enum Member {
    Range(char, char),
    Category(&'static str, bool),
}

#[derive(Debug, Clone)]
enum Re {
    Char(char),
    Any,
    Category(&'static str, bool),
    Class(bool, Vec<Member>),
    Seq(Vec<Re>),
    Alt(Vec<Re>),
    Repeat(Box<Re>, u32, Option<u32>),
}

/// A character as a pattern writes it. Where a character is only special somewhere else, such as
/// `-` outside a class, it is written as it is.
fn escaped(c: char, in_class: bool) -> String {
    let special = if in_class { "\\[]-^" } else { "\\[]().*+?{|}" };
    match c {
        '\n' => "\\n".into(),
        '\r' => "\\r".into(),
        c if special.contains(c) => format!("\\{c}"),
        c => c.to_string(),
    }
}

impl Re {
    fn text(&self) -> String {
        match self {
            Re::Char(c) => escaped(*c, false),
            Re::Any => ".".into(),
            Re::Category(name, complement) => {
                format!("\\{}{{{name}}}", if *complement { 'P' } else { 'p' })
            }
            Re::Class(negated, members) => {
                let mut text = String::from(if *negated { "[^" } else { "[" });
                for member in members {
                    match member {
                        Member::Range(low, high) if low == high => text += &escaped(*low, true),
                        Member::Range(low, high) => {
                            text += &format!("{}-{}", escaped(*low, true), escaped(*high, true));
                        }
                        Member::Category(name, complement) => {
                            text += &Re::Category(name, *complement).text();
                        }
                    }
                }
                text + "]"
            }
            // A group around each part, so that a quantifier and a bar bind as the tree says.
            Re::Seq(parts) => parts
                .iter()
                .map(|part| ["(", &part.text(), ")"].concat())
                .collect(),
            Re::Alt(parts) => parts
                .iter()
                .map(|part| ["(", &part.text(), ")"].concat())
                .collect::<Vec<_>>()
                .join("|"),
            Re::Repeat(part, min, max) => {
                let quantifier = match (min, max) {
                    (0, None) => "*".to_owned(),
                    (1, None) => "+".to_owned(),
                    (0, Some(1)) => "?".to_owned(),
                    (min, Some(max)) if min == max => format!("{{{min}}}"),
                    (min, Some(max)) => format!("{{{min},{max}}}"),
                    (min, None) => format!("{{{min},}}"),
                };
                format!("({}){quantifier}", part.text())
            }
        }
    }

    fn draw(random: &mut Random, depth: u32) -> Re {
        let kind = random.below(if depth == 0 { 4 } else { 9 });
        match kind {
            0 | 1 => Re::Char(random.pick(&ALPHABET)),
            2 => Re::Any,
            3 => {
                let name = random.pick(&NAMES);
                if random.below(2) == 0 {
                    Re::Category(name, random.below(2) == 0)
                } else {
                    let negated = random.below(3) == 0;
                    let mut members = Vec::new();
                    for _ in 0..1 + random.below(3) {
                        if random.below(3) == 0 {
                            members
                                .push(Member::Category(random.pick(&NAMES), random.below(2) == 0));
                        } else {
                            let (a, b) = (random.pick(&ALPHABET), random.pick(&ALPHABET));
                            members.push(Member::Range(a.min(b), a.max(b)));
                        }
                    }
                    Re::Class(negated, members)
                }
            }
            4 | 5 => Re::Seq(
                (0..random.below(4))
                    .map(|_| Re::draw(random, depth - 1))
                    .collect(),
            ),
            6 => Re::Alt(
                (0..2 + random.below(2))
                    .map(|_| Re::draw(random, depth - 1))
                    .collect(),
            ),
            _ => {
                let min = random.below(3) as u32;
                let max = match random.below(3) {
                    0 => None,
                    _ => Some(min + random.below(3) as u32),
                };
                Re::Repeat(Box::new(Re::draw(random, depth - 1)), min, max)
            }
        }
    }

    /// Every place that a match of this, begun at `start`, can end.
    fn ends(&self, input: &[char], start: usize) -> BTreeSet<usize> {
        let one = |holds: bool| -> BTreeSet<usize> {
            if holds {
                BTreeSet::from([start + 1])
            } else {
                BTreeSet::new()
            }
        };
        let here = input.get(start).copied();
        match self {
            Re::Char(c) => one(here == Some(*c)),
            Re::Any => one(here.is_some_and(|c| c != '\n' && c != '\r')),
            Re::Category(name, complement) => {
                one(here.is_some_and(|c| covers(name, shared(c)) != *complement))
            }
            Re::Class(negated, members) => one(here.is_some_and(|c| {
                let held = members.iter().any(|member| match member {
                    Member::Range(low, high) => (*low..=*high).contains(&c),
                    Member::Category(name, complement) => covers(name, shared(c)) != *complement,
                });
                held != *negated
            })),
            Re::Seq(parts) => {
                let mut places = BTreeSet::from([start]);
                for part in parts {
                    places = places.iter().flat_map(|&at| part.ends(input, at)).collect();
                }
                places
            }
            Re::Alt(parts) => parts
                .iter()
                .flat_map(|part| part.ends(input, start))
                .collect(),
            Re::Repeat(part, min, max) => {
                let step = |places: &BTreeSet<usize>| -> BTreeSet<usize> {
                    places.iter().flat_map(|&at| part.ends(input, at)).collect()
                };
                let mut places = BTreeSet::from([start]);
                for _ in 0..*min {
                    places = step(&places);
                }
                let mut all = places.clone();
                match max {
                    Some(max) => {
                        for _ in *min..*max {
                            places = step(&places);
                            all.extend(&places);
                        }
                    }
                    None => loop {
                        let before = all.len();
                        places = step(&places);
                        all.extend(&places);
                        if all.len() == before {
                            break;
                        }
                    },
                }
                all
            }
        }
    }

    fn matches(&self, input: &[char]) -> bool {
        self.ends(input, 0).contains(&input.len())
    }
}

#[test]
fn the_library_agrees_with_a_matcher_written_here() {
    let mut random = Random(0x9485);
    let parser = IRegexParser::builder()
        .general_category(shared)
        .build()
        .expect("a parser");
    let (mut compared, mut matched, mut spurned) = (0u32, 0u32, 0u32);
    for _ in 0..20_000 {
        let re = Re::draw(&mut random, 4);
        let text = re.text();
        let regex = match parser.parse(&text) {
            Ok(regex) => regex,
            Err(error) => panic!("{text:?} is refused: {error}"),
        };
        assert_eq!(regex.pattern(), text);
        for _ in 0..12 {
            let length = random.below(7);
            let input: Vec<char> = (0..length).map(|_| random.pick(&ALPHABET)).collect();
            let as_text: String = input.iter().collect();
            let expected = re.matches(&input);
            assert_eq!(
                regex.matches(&as_text),
                expected,
                "{text:?} against {as_text:?}: {re:?}"
            );
            assert_eq!(regex.matches_bytes(as_text.as_bytes()), expected);
            compared += 1;
            matched += u32::from(expected);
            spurned += u32::from(!expected);
        }
    }
    println!("{compared} comparisons, {matched} matches, {spurned} that do not");
    // A test of one answer alone would pass a library that says it always.
    assert!(
        matched > 5_000 && spurned > 20_000,
        "{matched} and {spurned}"
    );
}

/// A pattern of the syntax's own characters, most of them no I-Regexp: read or refused, and never a
/// panic, and the same answer again.
#[test]
fn no_text_panics() {
    let mut random = Random(0x6F4A);
    let pieces = [
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        "|",
        "*",
        "+",
        "?",
        ".",
        "-",
        "^",
        ",",
        "\\",
        "\\p",
        "\\P",
        "\\n",
        "L",
        "u",
        "0",
        "1",
        "2",
        "9",
        "a",
        "b",
        "é",
        "😀",
        "\u{0}",
        "\u{2028}",
        "{2,",
        "{1,3}",
        "\\p{L}",
        "\\P{Nd}",
        "{2147483647}",
        "{0,2147483647}",
        "{1,2147483647}",
        "{2147483647,}",
        "{65536}",
        "{3,}",
        "{0,70000}",
        "{300}",
        "{0,300}",
        "(a|b)",
        "[a-z]",
    ];
    let (mut read, mut refused) = (0u32, 0u32);
    for _ in 0..100_000 {
        let text: String = (0..random.below(14))
            .map(|_| random.pick(&pieces))
            .collect();
        match IRegex::parse(&text) {
            Ok(regex) => {
                read += 1;
                for _ in 0..4 {
                    let input: String =
                        (0..random.below(8)).map(|_| random.pick(&pieces)).collect();
                    let _ = regex.matches(&input);
                }
            }
            Err(IRegexParserError::Syntax(error)) => {
                refused += 1;
                assert!(
                    error.position() <= text.chars().count(),
                    "{text:?}: {error}"
                );
                assert!(!error.message().contains(|c: char| c.is_control()));
                assert_eq!(IRegex::parse(&text), Err(IRegexParserError::Syntax(error)));
            }
            Err(IRegexParserError::Limit(error)) => {
                refused += 1;
                assert!(
                    error.position() <= text.chars().count(),
                    "{text:?}: {error}"
                );
                assert!(!error.message().contains(|c: char| c.is_control()));
                assert_eq!(IRegex::parse(&text), Err(IRegexParserError::Limit(error)));
            }
            Err(other) => panic!("{text:?}: {other}"),
        }
    }
    println!("{read} read, {refused} refused");
    assert!(read > 2_000 && refused > 20_000, "{read} and {refused}");
}
