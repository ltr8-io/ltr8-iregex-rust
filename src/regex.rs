use alloc::string::String;
use alloc::sync::Arc;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::str::FromStr;

use crate::category::{GeneralCategory, Source};
use crate::compile::{self, Program};
use crate::error::{BuildError, Constraint, ConstraintError, IRegexParserError};
use crate::matcher::{self, Cost};
use crate::parse;
use ltr8_unicode_units::{is_longer_than_code_points, is_shorter_than_code_points};

/// The greatest length a pattern may be set to.
const UPPER_BOUND: usize = 8192;

/// The greatest length of a pattern, in code points, where none is set.
const DEFAULT_MAX_LENGTH: usize = 1024;

/// A pattern that is an I-Regexp, ready to match.
///
/// It is immutable, and it is `Send` and `Sync`: one may be shared between threads, and a match
/// keeps nothing for the next. It is also `UnwindSafe` and `RefUnwindSafe`, since a source of
/// categories that panics leaves nothing half-done in it. Cloning it is cheap, since a clone shares
/// the compiled pattern.
#[derive(Clone)]
pub struct IRegex {
    pattern: String,
    program: Arc<Program>,
    source: Option<Source>,
}

impl IRegex {
    /// Reads a pattern of at most 1,024 code points, with the library's own general categories.
    ///
    /// # Errors
    ///
    /// [`IRegexParserError::Syntax`] where the pattern is no I-Regexp. [`IRegexParserError::Limit`]
    /// where it expands to more than 200,000 instructions, nests groups more than 1,000 deep, or
    /// holds a quantifier's count past 2,147,483,647. [`IRegexParserError::Constraint`] where it is
    /// longer than 1,024 code points. Use an [`IRegexParser`] for a longer pattern, up to 8,192.
    pub fn parse(pattern: &str) -> Result<Self, IRegexParserError> {
        IRegexParser::default().parse(pattern)
    }

    /// Reads a pattern as [`parse`](Self::parse) does, with a source of general categories of the
    /// caller's.
    ///
    /// The source is any function or closure from a `char` to a [`GeneralCategory`], so a function,
    /// a boxed closure and a reference to one are sources already. To share one source of state
    /// between patterns, or with the rest of a program, capture an `Arc` in the closure:
    ///
    /// ```
    /// use std::sync::Arc;
    /// use ltr8_iregex::{GeneralCategory, IRegex};
    ///
    /// struct Table(Vec<GeneralCategory>);
    /// let table = Arc::new(Table(vec![GeneralCategory::Lu; 128]));
    /// let for_a = {
    ///     let table = Arc::clone(&table);
    ///     move |c: char| table.0.get(c as usize).copied().unwrap_or(GeneralCategory::Cn)
    /// };
    /// let for_b = move |c: char| table.0.get(c as usize).copied().unwrap_or(GeneralCategory::Cn);
    /// let upper = IRegex::parse_with(r"\p{Lu}+", for_a)?;
    /// let other = IRegex::parse_with(r"\P{Lu}", for_b)?;
    /// assert!(upper.matches("ABC") && !other.matches("A") && other.matches("\u{300}"));
    /// # Ok::<(), ltr8_iregex::IRegexParserError>(())
    /// ```
    ///
    /// The source is asked only while matching, and about a [`char`], which is never a surrogate.
    /// It may be asked more than once for one character, and in no set order. It must be pure and
    /// total, and it is shared between threads that share the pattern. A source that panics makes
    /// `matches` panic: that is the source's, the library does not catch it, and the next match
    /// of the pattern is unaffected.
    ///
    /// Each call makes a source of its own, so two patterns it reads are never equal, even of one
    /// text: use an [`IRegexParser`] to read many patterns with one source.
    ///
    /// # Errors
    ///
    /// As [`parse`](Self::parse).
    pub fn parse_with(
        pattern: &str,
        source: impl Fn(char) -> GeneralCategory + Send + Sync + 'static,
    ) -> Result<Self, IRegexParserError> {
        let parser = IRegexParser {
            source: Some(Source(Arc::new(source))),
            ..IRegexParser::default()
        };
        parser.parse(pattern)
    }

    /// Whether the whole of `input` is in the pattern's language. The pattern is never searched
    /// for within `input`, and `^` and `$` are characters like any other.
    ///
    /// It takes time in line with the length of `input`, and at most as many steps as the pattern
    /// has instructions for each character, which is at most 200,000. It holds memory in line with
    /// the pattern's, whatever the length of `input`. It refuses nothing.
    ///
    /// `.` matches any character but a line feed and a carriage return, and a character is a
    /// Unicode scalar value, so `.` matches `"😀"` whole.
    #[must_use]
    pub fn matches(&self, input: &str) -> bool {
        self.matches_costing(input).0
    }

    /// As [`matches`](Self::matches) for bytes, which match nothing if they are not UTF-8.
    ///
    /// A text with an invalid sequence has no characters to match, as a text of another language
    /// that holds a lone surrogate has none. It is judged before anything is matched, so a source
    /// of categories is asked nothing of it.
    #[must_use]
    pub fn matches_bytes(&self, input: &[u8]) -> bool {
        core::str::from_utf8(input).is_ok_and(|text| self.matches(text))
    }

    /// The pattern, exactly as it was passed.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// As `matches`, and what the match cost.
    pub(crate) fn matches_costing(&self, input: &str) -> (bool, Cost) {
        matcher::run(&self.program, self.source.as_ref().map(|s| &*s.0), input)
    }

    /// The number of instructions of the program, the one that accepts included.
    #[cfg(test)]
    pub(crate) fn program_len(&self) -> usize {
        self.program.insts.len()
    }
}

impl fmt::Debug for IRegex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IRegex")
            .field("pattern", &self.pattern)
            .field("source", &self.source.as_ref().map(|_| "custom"))
            .finish()
    }
}

impl fmt::Display for IRegex {
    /// The pattern.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.pattern)
    }
}

/// Two are equal when their texts are, and they ask the same source of categories. That is so of
/// two patterns with the library's own table, and of two read by one parser or by clones of it,
/// which share the parser's source, and of a pattern and its clones. It is not so of two read by
/// two parsers, or by two calls of `parse_with`, given a source each, even where the sources are
/// the same function: a source is a function, and functions have no equality to ask.
impl PartialEq for IRegex {
    fn eq(&self, other: &Self) -> bool {
        self.pattern == other.pattern
            && match (&self.source, &other.source) {
                (None, None) => true,
                (Some(a), Some(b)) => Arc::ptr_eq(&a.0, &b.0),
                _ => false,
            }
    }
}

impl Eq for IRegex {}

impl FromStr for IRegex {
    type Err = IRegexParserError;

    /// As [`IRegex::parse`].
    fn from_str(pattern: &str) -> Result<Self, Self::Err> {
        Self::parse(pattern)
    }
}

impl Hash for IRegex {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.pattern.hash(state);
    }
}

/// Reads patterns of lengths and with a category source that the caller has chosen.
///
/// It is immutable, and `Send` and `Sync`, `UnwindSafe` and `RefUnwindSafe`, and reads any number
/// of patterns. What it was made with is no part of what a pattern answers: two patterns of one
/// text and one source are equal whatever lengths they were read under. The patterns of one
/// parser, and of its clones, share its source, so they are equal where their texts are. Two
/// parsers each given a source make patterns that are not equal, even where the sources are one
/// function.
#[derive(Clone)]
pub struct IRegexParser {
    min_length: usize,
    max_length: usize,
    source: Option<Source>,
}

impl IRegexParser {
    /// Starts the options of a parser: no least length, a greatest of 1,024 code points, and the
    /// library's own general categories.
    pub const fn builder() -> IRegexParserBuilder {
        IRegexParserBuilder {
            min_length: 0,
            max_length: DEFAULT_MAX_LENGTH,
            source: None,
        }
    }

    /// Reads a pattern.
    ///
    /// The length is judged first, in code points, before any of the pattern is read, so that
    /// a pattern of a refused length is refused for that whatever it holds. Then the grammar is
    /// judged, from the left, and last the limit of 200,000 instructions that the pattern expands
    /// to.
    ///
    /// # Errors
    ///
    /// [`IRegexParserError::Constraint`] where the pattern is shorter than the least length or
    /// longer than the greatest. [`IRegexParserError::Syntax`] where it is no I-Regexp.
    /// [`IRegexParserError::Limit`] where it expands to more than 200,000 instructions, nests
    /// groups more than 1,000 deep, or holds a quantifier's count past 2,147,483,647.
    pub fn parse(&self, pattern: &str) -> Result<IRegex, IRegexParserError> {
        if is_shorter_than_code_points(pattern, self.min_length) {
            return Err(ConstraintError::new(Constraint::MinLength, self.min_length).into());
        }
        if is_longer_than_code_points(pattern, self.max_length) {
            return Err(ConstraintError::new(Constraint::MaxLength, self.max_length).into());
        }
        let parsed = parse::parse(pattern)?;
        let program = compile::compile(parsed)?;
        Ok(IRegex {
            pattern: String::from(pattern),
            program: Arc::new(program),
            source: self.source.clone(),
        })
    }
}

impl Default for IRegexParser {
    /// A parser of the defaults: patterns of at most 1,024 code points, and the library's own
    /// general categories.
    fn default() -> Self {
        Self {
            min_length: 0,
            max_length: DEFAULT_MAX_LENGTH,
            source: None,
        }
    }
}

impl fmt::Debug for IRegexParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IRegexParser")
            .field("min_length", &self.min_length)
            .field("max_length", &self.max_length)
            .field("source", &self.source.as_ref().map(|_| "custom"))
            .finish()
    }
}

/// The options of an [`IRegexParser`]. Parsers built from clones of one builder share its source.
#[derive(Clone)]
#[must_use]
pub struct IRegexParserBuilder {
    min_length: usize,
    max_length: usize,
    source: Option<Source>,
}

impl fmt::Debug for IRegexParserBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IRegexParserBuilder")
            .field("min_length", &self.min_length)
            .field("max_length", &self.max_length)
            .field("source", &self.source.as_ref().map(|_| "custom"))
            .finish()
    }
}

impl IRegexParserBuilder {
    /// The least length of a pattern, in code points: 0 by default, which is every length.
    pub const fn min_length(mut self, code_points: usize) -> Self {
        self.min_length = code_points;
        self
    }

    /// The greatest length of a pattern, in code points: 1,024 by default, and from 1 to 8,192.
    pub const fn max_length(mut self, code_points: usize) -> Self {
        self.max_length = code_points;
        self
    }

    /// What answers a code point's general category while matching, in place of the library's own
    /// table: a function or closure from a `char` to a [`GeneralCategory`], as
    /// [`IRegex::parse_with`] takes, whose documentation says what is asked of it and how to share
    /// one. Every pattern the parser reads shares this one source.
    pub fn general_category(
        mut self,
        source: impl Fn(char) -> GeneralCategory + Send + Sync + 'static,
    ) -> Self {
        self.source = Some(Source(Arc::new(source)));
        self
    }

    /// Makes the parser.
    ///
    /// # Errors
    ///
    /// A [`BuildError`] where `max_length` is below 1 or above 8,192, or `min_length` is above
    /// `max_length`, set or by default: a `min_length` of 1,025 needs a `max_length` too.
    pub fn build(self) -> Result<IRegexParser, BuildError> {
        if self.max_length < 1 {
            return Err(BuildError::MaxLengthBelowOne);
        }
        if self.max_length > UPPER_BOUND {
            return Err(BuildError::MaxLengthAboveUpperBound);
        }
        if self.min_length > self.max_length {
            return Err(BuildError::MinLengthAboveMaxLength);
        }
        Ok(IRegexParser {
            min_length: self.min_length,
            max_length: self.max_length,
            source: self.source,
        })
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::String;
    use std::println;

    use super::IRegex;
    use crate::compile::MAX_INSTRUCTIONS;

    fn work(regex: &IRegex, input: &str) -> u64 {
        regex.matches_costing(input).1.work
    }

    /// No clock is read: a match counts the instructions it visits, which is what its time is in
    /// line with, and each is visited once at most for each character.
    #[test]
    fn a_match_takes_at_most_the_program_for_each_character() {
        let at_the_limit = [
            ("a{199999}", 'a'),
            ("[ab]{199999}", 'a'),
            ("\\p{L}{199999}", 'a'),
            ("(a?){99999}", 'a'),
            ("(a*){66666}", 'a'),
            ("(a|b){49999}", 'a'),
            ("(a+){39999}", 'a'),
            ("(a|aa){0,33332}", 'a'),
            ("((a?){3}){33333}", 'a'),
            ("(a{1,2}){0,49999}", 'a'),
            ("(a|){1,49999}", 'a'),
            ("(|){99999}", 'a'),
            ("(.*a){49999}", 'a'),
        ];
        for (pattern, character) in at_the_limit {
            let regex = IRegex::parse(pattern).unwrap_or_else(|e| panic!("{pattern}: {e}"));
            let program = regex.program_len() as u64;
            assert!(
                program <= MAX_INSTRUCTIONS,
                "{pattern} is {program} instructions"
            );
            for length in [1, 10, 100] {
                let input: String = core::iter::repeat_n(character, length).collect();
                let visited = work(&regex, &input);
                // The start, and for each character each instruction once to try it and once to
                // reach it.
                let bound = (length as u64 + 1) * 2 * program;
                assert!(
                    visited <= bound,
                    "{pattern}: {visited} visits for {length} characters"
                );
            }
        }
    }

    /// Where a pattern would take a backtracking engine exponential time, it takes a few steps.
    #[test]
    fn a_pattern_that_backtracks_badly_does_not() {
        for pattern in [
            "(a*)*b",
            "(a|aa)+b",
            "(a|a)*b",
            "(a+)+b",
            "(.*a){30}b",
            "((a?){30}a{30})",
        ] {
            let regex = IRegex::parse(pattern).expect("a pattern");
            let program = regex.program_len() as u64;
            let input: String = core::iter::repeat_n('a', 30_000).collect();
            let (matched, cost) = regex.matches_costing(&input);
            let visited = cost.work;
            println!("{pattern}: {matched}, {visited} visits for 30000 characters");
            assert!(visited <= 30_001 * 2 * program, "{pattern}: {visited}");
        }
    }

    /// Past the first step the live states repeat, so the work of each character is the same, and
    /// three lengths in a row lie on a line.
    #[test]
    fn the_work_of_a_character_is_the_same_whatever_the_length() {
        for (pattern, unit) in [
            ("(a|b)*c", "ab"),
            ("(a*)*b", "a"),
            ("(a|aa)+b", "a"),
            ("[a-c]{0,50}d", "ab"),
        ] {
            let regex = IRegex::parse(pattern).expect("a pattern");
            let of = |repeats: usize| -> u64 { work(&regex, &unit.repeat(repeats)) };
            let (one, two, three) = (of(1000), of(2000), of(3000));
            assert_eq!(two - one, three - two, "{pattern}");
        }
    }

    /// The memory of a match is its buffers, which the length of the program bounds, and the input
    /// is read as it comes: a long input takes what sixteen characters do.
    #[test]
    fn a_match_holds_memory_in_line_with_the_pattern_and_not_the_input() {
        for pattern in [
            "(a|b)*c",
            "[a-z]{1,10}x",
            "(a?){5000}",
            "(a|b){49999}",
            "a{199999}",
            "(a?){99999}",
            "(a*){66666}",
            "(|){99999}",
        ] {
            let regex = IRegex::parse(pattern).expect("a pattern");
            let program = regex.program_len();
            // A long input, as long as a match of a large pattern takes a moment to read.
            let large_length = if program < 1000 { 2_000_000 } else { 2_000 };
            let (_, small) = regex.matches_costing(&"a".repeat(16));
            let (_, large) = regex.matches_costing(&"a".repeat(large_length));
            println!(
                "{pattern}: {} bytes for 16 characters, {} for {large_length}",
                small.bytes, large.bytes
            );
            // The marks for each instruction, and three lists, which grow by doubling at most.
            assert!(
                large.bytes <= 4 * (program + 3 * 2 * program),
                "{pattern}: {}",
                large.bytes
            );
            assert!(large.bytes <= small.bytes.max(4 * program * 7), "{pattern}");
        }
    }
}
