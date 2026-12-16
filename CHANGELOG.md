# Changelog

What each version of `ltr8-iregex` changed. Its `MAJOR.MINOR` is the project's, the same in every
port; its patch is this port's own.

## Unreleased

Refs ltr8-io/ltr8-iregex#38. A limit is its own kind of refusal.

- Changed: the enum of a refusal is `IRegexParserError`, the base of a parse's three kinds, and was
  `IRegexError`. It gains `Limit(LimitError)`.
- Changed: the expansion past 200,000 instructions, the nesting past 1,000 groups and a quantifier's
  count past 2,147,483,647 are refused as a `LimitError`, of `Limit::Expansion`, `Nesting` and
  `Quantity`, with `limit()`, `bound()`, `description()` and `position()`, the description and the
  position as before. They were `Reason::TooManyStates`, `NestedTooDeeply` and `QuantityTooLarge`
  of a `SyntaxError`, which are removed.
- Changed: `ConstraintError::limit()` is `bound()`, an `Option<usize>`: the figure the length was
  held to.

- Added: I-Regexp, RFC 9485, in Rust. `IRegex::parse` reads a pattern against the RFC's grammar,
  refusing what is no I-Regexp at the position, with the description and the message that every
  port of the project gives, and `IRegex::matches` says whether a whole string is in its language,
  in time linear in the string, by an automaton of the library's own.
- Added: the length of a pattern, 1,024 code points by default and at most 8,192, set by
  `IRegexParser`; the limits of 200,000 instructions of expansion and 1,000 groups of nesting.
- Added: Unicode general categories for `\p{..}` and `\P{..}` from a table of the library's own,
  made from Unicode 18.0.0 (`UNICODE_VERSION`), or from a function of the caller's from a
  `char` to one of the 29 categories of a scalar value.
- Added: `IRegex::matches_bytes`, which takes bytes and matches nothing where they are no UTF-8.
- Added: **a pattern's length counts code points**, however many octets of UTF-8 each takes, and
  the figures are 1,024 by default, at most 8,192, and 0 at least. A pattern of 1,024 times U+1F600
  is within the default, as 1,024 times `a` is. A refusal for the length says "in code points"
  ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
- Added: **a refusal holds nothing of the pattern**, so that it is safe to log whatever the pattern
  holds. A syntax error's message is its description and its position, as in
  `invalid I-Regexp escape (at position 0)`, and a constraint error's is its description alone.
  Neither error has a `pattern()`. A description names the kind of fault and no character. A caller
  that shows the pattern with the refusal quotes it itself, with `ltr8_unicode_units::quote`
  ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
- Added: a dependency on ltr8-unicode-units 1.0, which counts a pattern's code points ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
