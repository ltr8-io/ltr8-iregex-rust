//! I-Regexp, the interoperable regular expression format of RFC 9485: parse a pattern, and match
//! whole strings against it in time linear in the string.
//!
//! - [`IRegex::parse`] reads a pattern, refusing what is no I-Regexp, and [`IRegex::matches`]
//!   says whether a whole string is in its language.
//! - [`IRegexParser`] reads patterns of a length the caller sets, and with a category source of
//!   the caller's.
//! - [`IRegexError`] says why a pattern is refused, and where.
//! - [`GeneralCategory`] and [`GeneralCategorySource`] are how a caller supplies the Unicode
//!   general categories that `\p{..}` asks for, in place of the library's own table of
//!   [`UNICODE_VERSION`].
//!
//! ```
//! use ltr8_iregex::IRegex;
//!
//! let sku = IRegex::parse("[A-Z]{3}-[0-9]{4}")?;
//! assert!(sku.matches("ABC-1234"));
//! assert!(!sku.matches("ABC-1234 ")); // the whole string must match
//! assert!(!sku.matches("ref ABC-1234"));
//! # Ok::<(), ltr8_iregex::IRegexError>(())
//! ```

#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod category;
mod compile;
mod error;
mod matcher;
mod parse;
mod regex;
mod set;
mod show;
mod table;
mod tree;

pub use category::{GeneralCategory, GeneralCategorySource};
pub use error::{BuildError, Constraint, ConstraintError, IRegexError, Reason, SyntaxError};
pub use regex::{IRegex, IRegexParser, IRegexParserBuilder};

/// The version of Unicode that the library's own table of general categories is made from, which
/// answers `\p{..}` where the caller passes no source.
pub const UNICODE_VERSION: &str = table::VERSION;

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
