# Changelog

What each version of `ltr8-iregex` changed. The versions are the project's, the same in every port.

## Unreleased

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
- Changed: **a pattern's length counts code points**, however many octets of UTF-8 each takes, and
  the figures are unchanged: 1,024 by default, at most 8,192, and 0 at least. A pattern of
  1,024 times U+1F600 is within the default, as 1,024 times `a` is, where its 4,096 octets were
  past it. No pattern that a length admitted is refused by one now, and the description of a
  refusal for the length says "in code points" where it said "in UTF-8 bytes"
  ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
- Changed: **a refusal's message quotes the pattern as every ltr8 library quotes text it
  refused**, by ltr8-unicode-units: at most 40 code points, the 40 around the position, where it
  showed 64, and `"` and the invisible characters escaped as well, as `\uXXXX`, or `\u{XXXXX}`
  beyond the Basic Multilingual Plane. A backslash is written as itself but before a `u`,
  where it is `\u005C`, and a description quotes the pattern's pieces alike
  ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
- Added: a dependency on ltr8-unicode-units, which counts a pattern's code points and quotes a
  refused pattern. It is not yet released, so it is a git dependency at a commit
  ([#31](https://github.com/ltr8-io/ltr8-iregex/issues/31)).
