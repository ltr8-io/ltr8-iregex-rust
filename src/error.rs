use alloc::string::String;
use core::error::Error;
use core::fmt::{self, Write};

/// The first fault of a pattern that is no I-Regexp, as a code the program can match on.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// The [`description`](SyntaxError::description) says the same in words, and names no character of
/// the pattern.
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
    /// A quantity whose least is above its greatest: `{2,1}`.
    QuantityOutOfOrder,
}

/// A pattern that is no I-Regexp, or is one that this library does not compile.
///
/// It holds nothing of the pattern, in its message or in any field, so it is safe to log whatever
/// the pattern holds. A caller that shows the pattern with the refusal quotes it itself, with
/// `ltr8_unicode_units::quote`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SyntaxError {
    reason: Reason,
    description: &'static str,
    position: usize,
}

impl SyntaxError {
    pub(crate) const fn new(reason: Reason, description: &'static str, position: usize) -> Self {
        Self {
            reason,
            description,
            position,
        }
    }

    /// What is wrong, as a code that is stable.
    #[must_use]
    pub const fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in words: the reason alone, as every port of the project says it.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        self.description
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

    /// The message, as every port of the project writes it: the description and the position, as in
    /// `invalid I-Regexp escape (at position 0)`. It is what `to_string` gives.
    #[must_use]
    pub fn message(&self) -> String {
        alloc::string::ToString::to_string(self)
    }
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at position {})", self.description, self.position)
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

/// The limit that a pattern passes: a bound of the library that no option moves, so that its
/// receiver must read the pattern another way.
///
/// A minor version may add a limit; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Limit {
    /// A pattern that expands to more than 200,000 instructions.
    Expansion,
    /// More than 1,000 groups open at once.
    Nesting,
    /// A quantifier's count above 2,147,483,647.
    Quantity,
}

impl Limit {
    /// The figure of the limit: 200,000, 1,000 or 2,147,483,647.
    #[must_use]
    pub const fn bound(self) -> i64 {
        match self {
            Self::Expansion => 200_000,
            Self::Nesting => 1_000,
            Self::Quantity => 2_147_483_647,
        }
    }
}

/// A pattern that passes a limit of the library, though it may be a fine I-Regexp.
///
/// It holds nothing of the pattern, in its message or in any field. It has the description and the
/// position that the same refusal had as a [`SyntaxError`], with its [`Limit`] and the limit's
/// figure.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LimitError {
    limit: Limit,
    description: &'static str,
    position: usize,
}

impl LimitError {
    pub(crate) const fn new(limit: Limit, description: &'static str, position: usize) -> Self {
        Self {
            limit,
            description,
            position,
        }
    }

    /// The limit passed.
    #[must_use]
    pub const fn limit(&self) -> Limit {
        self.limit
    }

    /// The figure of the limit: 200,000 instructions, 1,000 groups, or a count of 2,147,483,647.
    #[must_use]
    pub const fn bound(&self) -> i64 {
        self.limit.bound()
    }

    /// What is wrong, in words: the reason alone, as every port of the project says it.
    #[must_use]
    pub const fn description(&self) -> &'static str {
        self.description
    }

    /// Where, as an index in code points into the pattern, as a syntax error's is.
    #[must_use]
    pub const fn position(&self) -> usize {
        self.position
    }

    /// The message: the description and the position. It is what `to_string` gives.
    #[must_use]
    pub fn message(&self) -> String {
        alloc::string::ToString::to_string(self)
    }
}

impl fmt::Display for LimitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at position {})", self.description, self.position)
    }
}

impl Error for LimitError {}

/// A pattern whose length the parser declines: it may be a fine I-Regexp, and none of it was read.
///
/// It has no position, since no character is at fault, and holds nothing of the pattern.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConstraintError {
    constraint: Constraint,
    bound: usize,
}

impl ConstraintError {
    pub(crate) const fn new(constraint: Constraint, bound: usize) -> Self {
        Self { constraint, bound }
    }

    /// The option that refused the pattern.
    #[must_use]
    pub const fn constraint(&self) -> Constraint {
        self.constraint
    }

    /// The figure the pattern was held to, in code points: what was set, or its default. It is
    /// `Some` for each option of length, and was `limit()`.
    #[must_use]
    pub const fn bound(&self) -> Option<usize> {
        Some(self.bound)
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
                self.bound
            ),
            Constraint::MaxLength => write!(
                text,
                "pattern is longer than the maximum length of {} in code points",
                self.bound
            ),
        };
        text
    }

    /// The message, as every port of the project writes it: the description alone, which states
    /// the limit. It is what `to_string` gives.
    #[must_use]
    pub fn message(&self) -> String {
        alloc::string::ToString::to_string(self)
    }
}

impl fmt::Display for ConstraintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.description())
    }
}

impl Error for ConstraintError {}

/// Every refusal of a parse: the pattern is no I-Regexp, or it is of a length that the parser
/// declines, or it passes a limit of the library.
///
/// The three are different things, so a caller tells them apart. A minor version may add a kind; a
/// caller that matches every one keeps a default arm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum IRegexParserError {
    /// The pattern is no I-Regexp.
    Syntax(SyntaxError),
    /// The pattern is shorter than `min_length` or longer than `max_length`.
    Constraint(ConstraintError),
    /// The pattern expands, nests or counts past a limit of the library.
    Limit(LimitError),
}

impl fmt::Display for IRegexParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(error) => error.fmt(f),
            Self::Constraint(error) => error.fmt(f),
            Self::Limit(error) => error.fmt(f),
        }
    }
}

// `Display` shows the inner error whole, so `source` returns none: a chain that printed both would
// print it twice.
impl Error for IRegexParserError {}

impl From<SyntaxError> for IRegexParserError {
    fn from(error: SyntaxError) -> Self {
        Self::Syntax(error)
    }
}

impl From<ConstraintError> for IRegexParserError {
    fn from(error: ConstraintError) -> Self {
        Self::Constraint(error)
    }
}

impl From<LimitError> for IRegexParserError {
    fn from(error: LimitError) -> Self {
        Self::Limit(error)
    }
}

/// What the parser and the compiler refuse, before it is known which kind of the public error it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    Syntax(SyntaxError),
    Limit(LimitError),
}

impl From<SyntaxError> for Refusal {
    fn from(error: SyntaxError) -> Self {
        Self::Syntax(error)
    }
}

impl From<Refusal> for IRegexParserError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Syntax(error) => Self::Syntax(error),
            Refusal::Limit(error) => Self::Limit(error),
        }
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
