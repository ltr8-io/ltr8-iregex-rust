use alloc::string::String;
use core::error::Error;
use core::fmt::{self, Write};

use crate::show;

/// The first fault of a pattern that is no I-Regexp, as a code the program can match on.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// The [`description`](SyntaxError::description) says the same in words, and quotes the code points
/// at fault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A character that no atom starts with: `*`, `+`, `?`, `{`, `}` or `]`, or a quantifier where
    /// one has just been read.
    AtomExpected,
    /// A `)` with no `(` open.
    UnmatchedCloseParenthesis,
    /// A `(` that the pattern ends before closing.
    UnclosedGroup,
    /// A `\` that ends the pattern.
    TrailingBackslash,
    /// A `\` followed by a character that no I-Regexp escape starts with.
    InvalidEscape,
    /// `\p` or `\P` that is not followed by `{`.
    CategoryOpenBraceExpected,
    /// `\p{` or `\P{` that no `}` follows.
    CategoryCloseBraceExpected,
    /// A category name that RFC 9485 does not list: `\p{IsGreek}`, `\p{Cs}`, `\p{l}`.
    UnknownCategory,
    /// A `[` that the pattern ends before closing.
    UnterminatedClass,
    /// A class with no member: `[]` and `[^]`.
    EmptyClass,
    /// A character that no class holds there: a `[`, or a `-` that is no range and neither first
    /// nor last.
    ClassCharacter,
    /// A `\` that ends the pattern inside a class.
    TrailingBackslashInClass,
    /// A range whose first character is above its last: `[z-a]`.
    RangeOutOfOrder,
    /// A `{` that no digits follow, or a `,` that no digits and no `}` follow.
    QuantityExpected,
    /// A quantity that no `}` closes.
    QuantityCloseBraceExpected,
    /// A quantity above 2,147,483,647.
    QuantityTooLarge,
    /// A quantity whose least is above its greatest: `{2,1}`.
    QuantityOutOfOrder,
    /// A pattern that expands to more than 200,000 instructions.
    TooManyStates,
    /// More than 1,000 groups open at once.
    NestedTooDeeply,
}

/// A pattern that is no I-Regexp, or is one that this library does not compile.
///
/// It holds the pattern, so that a caller can show it, and its message is safe to log: it quotes
/// 40 code points of the pattern at most, and escapes every control character and invisible
/// character, as ltr8-unicode-units writes them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SyntaxError {
    reason: Reason,
    description: String,
    position: usize,
    pattern: String,
}

impl SyntaxError {
    pub(crate) fn new(reason: Reason, description: String, position: usize, pattern: &str) -> Self {
        Self {
            reason,
            description,
            position,
            pattern: String::from(pattern),
        }
    }

    /// What is wrong, as a code that is stable.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in words: the reason alone, as every port of the project says it.
    #[must_use]
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Where, as an index in code points into the pattern, and no offset in bytes: `"é\\d"` is
    /// refused at 1 though its `\` is at byte 2. It is the first code point of the construct
    /// refused: the `\` of an escape, the `[` of a class, the `(` of a group, the first character
    /// of a range, the quantifier of a piece. A construct that the pattern's end cuts short is
    /// reported at its start.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// The pattern refused, exactly as it was passed.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// The message, as every port of the project writes it: the description, the position and the
    /// pattern quoted. It is what `to_string` gives.
    #[must_use]
    pub fn message(&self) -> String {
        alloc::string::ToString::to_string(self)
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (at position {} in {})",
            self.description,
            self.position,
            show::quotation(&self.pattern, Some(self.position))
        )
    }
}

impl Error for SyntaxError {}

/// The option of a length that a pattern is refused for.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The pattern is shorter than `min_length`.
    MinLength,
    /// The pattern is longer than `max_length`.
    MaxLength,
}

/// A pattern whose length the parser declines: it may be a fine I-Regexp, and none of it was read.
///
/// It has no position, since no character is at fault.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConstraintError {
    constraint: Constraint,
    limit: usize,
    pattern: String,
}

impl ConstraintError {
    pub(crate) fn new(constraint: Constraint, limit: usize, pattern: &str) -> Self {
        Self {
            constraint,
            limit,
            pattern: String::from(pattern),
        }
    }

    /// The option that refused the pattern.
    #[must_use]
    pub const fn constraint(&self) -> Constraint {
        self.constraint
    }

    /// The limit of that option, in code points: what was set, or its default.
    #[must_use]
    pub const fn limit(&self) -> usize {
        self.limit
    }

    /// What is wrong, in words: the reason alone, as every port of the project says it.
    #[must_use]
    pub fn description(&self) -> String {
        let mut text = String::new();
        // Writing to a `String` cannot fail.
        let _ = match self.constraint {
            Constraint::MinLength => write!(
                text,
                "pattern is shorter than the minimum length of {} in code points",
                self.limit
            ),
            Constraint::MaxLength => write!(
                text,
                "pattern is longer than the maximum length of {} in code points",
                self.limit
            ),
        };
        text
    }

    /// The pattern refused, exactly as it was passed.
    #[must_use]
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// The message, as every port of the project writes it: the description and the pattern
    /// quoted. It is what `to_string` gives.
    #[must_use]
    pub fn message(&self) -> String {
        alloc::string::ToString::to_string(self)
    }
}

impl fmt::Display for ConstraintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} (in {})",
            self.description(),
            show::quotation(&self.pattern, None)
        )
    }
}

impl Error for ConstraintError {}

/// Why a pattern is not read: it is no I-Regexp, or it is of a length that the parser declines.
///
/// The two are different things, so a caller tells them apart.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IRegexError {
    /// The pattern is no I-Regexp, or expands or nests past the library's limits.
    Syntax(SyntaxError),
    /// The pattern is shorter than `min_length` or longer than `max_length`.
    Constraint(ConstraintError),
}

impl fmt::Display for IRegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(error) => error.fmt(f),
            Self::Constraint(error) => error.fmt(f),
        }
    }
}

// `Display` shows the inner error whole, so `source` returns none: a chain that printed both would
// print it twice.
impl Error for IRegexError {}

impl From<SyntaxError> for IRegexError {
    fn from(error: SyntaxError) -> Self {
        Self::Syntax(error)
    }
}

impl From<ConstraintError> for IRegexError {
    fn from(error: ConstraintError) -> Self {
        Self::Constraint(error)
    }
}

/// Options that make no parser. It is a caller's error, found before any pattern is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BuildError {
    /// `max_length` is 0: the greatest length is from 1.
    MaxLengthBelowOne,
    /// `max_length` is above 8,192, which is eight times the default.
    MaxLengthAboveUpperBound,
    /// `min_length` is above `max_length`, set or by default. A `min_length` above 1,024 takes a
    /// `max_length` beside it.
    MinLengthAboveMaxLength,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MaxLengthBelowOne => "max_length is below 1",
            Self::MaxLengthAboveUpperBound => "max_length is above 8192",
            Self::MinLengthAboveMaxLength => "min_length is above max_length",
        })
    }
}

impl Error for BuildError {}
