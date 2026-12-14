# Changelog

What each version of `ltr8-iregex` changed. The versions are the project's, the same in every port.

## Unreleased

- Added: I-Regexp, RFC 9485, in Rust. `IRegex::parse` reads a pattern against the RFC's grammar,
  refusing what is no I-Regexp at the position, with the description and the message that every
  port of the project gives, and `IRegex::matches` says whether a whole string is in its language,
  in time linear in the string, by an automaton of the library's own.
- Added: the length of a pattern, 1,024 bytes of UTF-8 by default and at most 8,192, set by
  `IRegexParser`; the limits of 200,000 instructions of expansion and 1,000 groups of nesting.
- Added: Unicode general categories for `\p{..}` and `\P{..}` from a table of the library's own,
  made from Unicode 18.0.0 (`UNICODE_VERSION`), or from a `GeneralCategorySource` of the caller's,
  which answers with one of the 29 categories of a scalar value.
- Added: `IRegex::matches_bytes`, which takes bytes and matches nothing where they are no UTF-8.
