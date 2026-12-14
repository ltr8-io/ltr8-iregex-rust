//! No pattern makes the library use more of the stack than a short one, or panic. Each test runs on
//! a thread whose stack is small, so that a walk that calls itself once for each level of a pattern
//! fails at a depth that the pattern's length reaches.

use std::thread;

use ltr8_iregex::{IRegex, IRegexError, IRegexParser, Reason};

/// The stack of the thread each test runs on. The library holds a few frames, each a few hundred
/// bytes; a recursion of the depth a pattern allows, 1,000 groups, needs more than a megabyte.
const STACK: usize = 96 * 1024;

fn on_a_small_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    thread::Builder::new()
        .stack_size(STACK)
        .spawn(work)
        .expect("a thread")
        .join()
        .expect("the thread did not panic")
}

fn wide() -> IRegexParser {
    IRegexParser::builder()
        .max_length(8192)
        .build()
        .expect("a parser")
}

#[test]
fn groups_nested_to_the_limit_are_read_matched_and_dropped() {
    on_a_small_stack(|| {
        for level in ["(", "*", "?", "{1}", "{0,1}", "|b"] {
            // A quantifier or a branch on every level, 1,000 deep. A `+` is not one: it copies its
            // atom, so a thousand of them expand past the limit.
            let (open, close) = match level {
                "(" => ("(".to_owned(), ")".to_owned()),
                other => ("(".to_owned(), format!("){other}")),
            };
            let pattern = format!("{}a{}", open.repeat(1000), close.repeat(1000));
            let regex = wide()
                .parse(&pattern)
                .unwrap_or_else(|e| panic!("{level}: {e}"));
            assert!(regex.matches("a"), "{level}");
            assert!(!regex.matches("c"), "{level}");
            drop(regex);
        }
    });
}

#[test]
fn groups_nested_past_the_limit_are_refused_where_the_limit_is_passed() {
    on_a_small_stack(|| {
        let opening = "(".repeat(8192);
        let Err(IRegexError::Syntax(error)) = wide().parse(&opening) else {
            panic!("not refused")
        };
        assert_eq!(
            (error.reason(), error.position()),
            (Reason::NestedTooDeeply, 1000)
        );
        let closed = format!("{}a{}", "(".repeat(1001), ")".repeat(1001));
        let Err(IRegexError::Syntax(error)) = wide().parse(&closed) else {
            panic!("not refused")
        };
        assert_eq!(error.position(), 1000);
        // Refused, and its message is made of a window of the pattern and no more.
        assert!(error.to_string().len() < 400);
    });
}

#[test]
fn a_long_pattern_of_one_construct_is_read_matched_and_dropped() {
    on_a_small_stack(|| {
        let at_most = 8192;
        let runs = [
            "|".repeat(at_most),
            "a".repeat(at_most),
            "()".repeat(at_most / 2),
            "(a)".repeat(at_most / 3),
            "a?".repeat(at_most / 2),
            "(a|b)*".repeat(at_most / 6),
            "\\.".repeat(at_most / 2),
            "\\p{L}".repeat(at_most / 5),
            format!("[{}]", "a-cx".repeat(at_most / 4 - 1)),
            format!("[{}a]", "\\p{Nd}".repeat((at_most - 3) / 6)),
            "a|".repeat(at_most / 2),
        ];
        for pattern in runs {
            // Some of these expand past the limit, and are refused: either answer is fine, and a
            // fault in the stack or a panic is not.
            if let Ok(regex) = wide().parse(&pattern) {
                let _ = regex.matches("aaaa");
                let _ = regex.matches("");
            }
        }
    });
}

#[test]
fn a_program_at_the_limit_is_built_matched_and_dropped_on_a_small_stack() {
    on_a_small_stack(|| {
        let regex = IRegex::parse("(a{1000}){199}a{999}").expect("a pattern at the limit");
        assert!(regex.matches(&"a".repeat(199 * 1000 + 999)));
        assert!(!regex.matches(&"a".repeat(199 * 1000 + 998)));
        let regex = IRegex::parse("((a|b){10}){0,4000}").expect("a pattern");
        assert!(regex.matches(&"ab".repeat(5 * 777)));
        assert!(regex.matches(""));
        // A quantity that asks for as much as an `i32` holds, of what builds nothing.
        let empty = IRegex::parse("(()|){2147483647}").expect_err("far past the limit");
        assert!(matches!(empty, IRegexError::Syntax(_)));
        let nothing = IRegex::parse("((){2147483647}){2147483647}").expect("builds nothing");
        assert!(nothing.matches(""));
        assert!(!nothing.matches("a"));
    });
}

#[test]
fn an_input_of_any_length_is_matched_on_a_small_stack() {
    on_a_small_stack(|| {
        let regex = IRegex::parse("(a|b)*c?").expect("a pattern");
        let input = "ab".repeat(1_500_000);
        assert!(regex.matches(&input));
        assert!(!regex.matches(&format!("{input}d")));
    });
}

/// A size that no `u64` holds is a size past the limit, wherever in the pattern it stands: the
/// instructions before it, and the quantities of every kind, add nothing to overflow.
#[test]
fn quantities_at_the_ceiling_are_refused_where_they_pass_the_limit() {
    let quantities = [
        "{2147483647}",
        "{0,2147483647}",
        "{1,2147483647}",
        "{2147483647,}",
        "{300}",
    ];
    for before in ["", "x", "xy|z", "(w){3}"] {
        for outer in quantities {
            for inner in quantities {
                let pattern = format!("{before}((a{inner}){inner}){outer}");
                let Err(IRegexError::Syntax(error)) = IRegex::parse(&pattern) else {
                    panic!("{pattern} is read");
                };
                assert_eq!(error.reason(), Reason::TooManyStates, "{pattern}");
            }
        }
    }
}
