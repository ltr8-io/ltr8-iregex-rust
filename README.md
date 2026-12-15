# ltr8-iregex

`ltr8-iregex` is a Rust implementation of I-Regexp, the interoperable regular expression format of
[RFC 9485](https://www.rfc-editor.org/rfc/rfc9485). It parses a pattern against the RFC's grammar
and tests whether a whole string matches it, in time linear in the string.

I-Regexp is a deliberately small dialect: literals, `.`, character classes, Unicode general
categories (`\p{Lu}`), grouping, alternation and quantifiers. It has no captures, back-references,
lookaround or anchors, so every pattern is a regular language, and no backtracking is needed to
match it.

It is not the `regex` crate and does not wrap it. This library has its own automaton and its own
reader of the grammar, and refuses everything outside the RFC's: it never reinterprets a pattern
as a laxer dialect would. It does not search within a string, capture groups or replace text.

It is the Rust port of the ltr8-iregex project, whose hub is
[ltr8-io/ltr8-iregex](https://github.com/ltr8-io/ltr8-iregex). Every port refuses and matches
alike, by RFC 9485 and the project's conformance suite. The other ports are the Java library
[ltr8-iregex](https://github.com/ltr8-io/ltr8-iregex-java), the TypeScript library
[@ltr8/iregex](https://github.com/ltr8-io/ltr8-iregex-typescript) and the Python library
[ltr8-iregex](https://github.com/ltr8-io/ltr8-iregex-python). The documentation of the ltr8
libraries is published at https://ltr8.io.

Nothing is released yet.

## Requirements

- Rust 1.85 or later, edition 2024.
- One dependency, [ltr8-unicode-units](https://github.com/ltr8-io/ltr8-unicode-units-rust), which
  counts a pattern's code points and quotes a refused pattern. It is not yet released, so it is
  taken from its repository at a commit. The library is `#![no_std]` and needs `alloc`.
- No unsafe code: `Cargo.toml` forbids it.

## A first look

```rust
use ltr8_iregex::{IRegex, IRegexError};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sku = IRegex::parse("[A-Z]{3}-[0-9]{4}")?;
    assert!(sku.matches("ABC-1234"));
    assert!(!sku.matches("ABC-1234 ")); // the whole string must match
    assert!(!sku.matches("ref ABC-1234"));

    // A pattern outside I-Regexp is refused when it is parsed.
    let Err(IRegexError::Syntax(error)) = IRegex::parse(r"\d{4}") else { panic!("read") };
    assert_eq!(error.position(), 0);
    assert_eq!(error.description(), r"'\d' is not a valid I-Regexp escape");
    assert_eq!(
        error.to_string(),
        r#"'\d' is not a valid I-Regexp escape (at position 0 in "\d{4}")"#
    );
    Ok(())
}
```

## The public surface

| Task | Name |
|---|---|
| Parse a pattern | `IRegex::parse(pattern)`, giving `Result<IRegex, IRegexError>` |
| Parse, judging `\p{..}` by your data | `IRegex::parse_with(pattern, source)` |
| Parse with a least or a greatest length | `IRegexParser::builder().min_length(n).max_length(n).build()?`, then `parser.parse(pattern)` |
| Test a whole string | `IRegex::matches(&str)`, and `IRegex::matches_bytes(&[u8])` |
| Get the source back | `IRegex::pattern()` |
| Where and why a pattern was refused | `SyntaxError::position()`, `description()`, `reason()`, `message()` |
| The pattern refused, whole | `SyntaxError::pattern()`, `ConstraintError::pattern()` |
| Why a pattern's length was refused | `ConstraintError::constraint()`, `limit()`, `description()`, `message()` |
| Options that make no parser | `BuildError`, from `build()` |
| What answers a category | a function `Fn(char) -> GeneralCategory + Send + Sync + 'static`, and the 29 `GeneralCategory` it answers with |
| The Unicode version of the library's table | `UNICODE_VERSION` |

That is the whole of it. The syntax tree, the automaton and the table of categories are private.

What Rust asks of a value besides:

- `IRegexError` is the one error of a parse, and is `#[non_exhaustive]`: `Syntax` holds a
  `SyntaxError` and `Constraint` a `ConstraintError`. They are two types, so that a caller tells a
  pattern the library declines from text that is no I-Regexp. Each, and `BuildError`, implements
  `std::error::Error`. `IRegexError` shows the inner error whole, so its `source()` is none. The
  `message()` of an error is safe to log whatever the pattern; `pattern()` is the raw text, and is
  not.
- An `IRegex` is immutable, `Send`, `Sync`, `UnwindSafe` and `RefUnwindSafe`, and cheap to clone.
  `"a+".parse::<IRegex>()` is `IRegex::parse`. Two are equal when their texts are and they ask the
  same source of categories: the library's own table, or the source of one `IRegexParser`, which
  its patterns and its clones' share. Two parsers given a source each make patterns that are not
  equal, though the sources are one function, and nor are two read by two calls of `parse_with`.
  It is hashable, and its `Display` is its pattern.
- An `IRegexParser` is made once, is immutable, and reads any number of patterns.
- A pattern or an input is a `&str`. Nothing in the library panics, on any pattern or input; only a
  source of categories that panics makes `matches` do so.

## The length of a pattern

| What is parsed | Greatest length by default | Upper bound |
|---|---:|---:|
| A pattern | 1,024 | 8,192 |

The limit is this library's, and not RFC 9485's, which gives a pattern no greatest length. It
protects a program that takes patterns from elsewhere and sets no limit of its own. **A length is
the pattern's in code points**, and is the same in every port so that every port refuses the same
patterns: `a` is one, `é` is one, and so is U+1F600, whatever the octets of UTF-8 it takes. A
caller who needs longer patterns says so where a parser is made:

```rust
use ltr8_iregex::{BuildError, Constraint, IRegexError, IRegexParser};

let skus = IRegexParser::builder().max_length(4_096).build().unwrap();
assert!(skus.parse(&"a".repeat(4_096)).is_ok()); // up to 4,096 code points
assert!(skus.parse(&"\u{1F600}".repeat(4_096)).is_ok()); // of any width

let Err(IRegexError::Constraint(error)) = skus.parse(&"a".repeat(4_097)) else { panic!("read") };
assert_eq!(error.constraint(), Constraint::MaxLength);
assert_eq!(
    error.description(),
    "pattern is longer than the maximum length of 4096 in code points"
);

// A `max_length` above 8,192 makes no parser.
let too_long = IRegexParser::builder().max_length(8_193).build();
assert_eq!(too_long.unwrap_err(), BuildError::MaxLengthAboveUpperBound);
```

- `max_length` is from 1 to 8,192, and `min_length`, 0 by default, from 0 to the `max_length`: a
  `min_length` above 1,024 needs a `max_length` beside it. Any other value is a `BuildError`, found
  when the parser is built and before any pattern is read.
- **A pattern of a refused length is not malformed**, so its refusal is another error:
  `ConstraintError` names the option that refused it, `MinLength` or `MaxLength`, and has no
  position.
- A minor version may add a reason or a constraint; a caller that matches every one keeps a default
  arm.
- **The length is judged first**, then the grammar, and then the limit of 200,000 instructions that
  the pattern expands to, which no option raises.
- **A pattern past 8,192 is not read by this library**, and no value lifts the limit. It takes a
  parser of one's own.
- **The check reads at most four octets for each code point of the limit**, and not the limit's
  octets alone: a pattern of at most `max_length` octets is within it, and one of more than four
  times that is past it, and neither is read. Only a pattern between is counted, and no further than
  the limit. So it reads at most 4,096 octets by default and 32,768 at the upper bound. Measured on
  one development machine in a release build, on a quiet machine: a pattern of 1,024 octets,
  1,024 times `a`, takes under a nanosecond to judge, and one of 1,025 takes 0.87 microseconds;
  1,024 times U+1F600, 4,096 octets, 1.6; and 8,192 times U+1F600, the dearest at the upper bound,
  32,768 octets, 11. U+20AC is as dear as U+1F600. Reading a pattern of `a` takes 12 to 25
  nanoseconds an octet, and the check is a small part of it. A pattern of wide code points parses at
  2 to 7 nanoseconds an octet, and there the check is 7% to 27% of the parse. A pattern of more than
  4,096 octets is refused at the default in about 80 nanoseconds, most of it the error's copy of
  the pattern.
- An input to `matches` has no limit.

## Conformance to RFC 9485

- **The grammar is RFC 9485's**, and every pattern is checked against it, which the RFC calls a
  checking implementation. Everything outside the grammar is a syntax error, never reinterpreted:
  the escapes `\d`, `\w`, `\s` and their complements, `\b`, back-references, `(?:` and lookaround,
  non-greedy quantifiers, character-class subtraction (`[a-z-[aeiou]]`), Unicode blocks
  (`\p{IsGreek}`), the short form `\pL`, and an empty class `[]`.
- **A range or quantifier out of order is refused too.** The grammar alone admits `[z-a]` and
  `a{2,1}`, but the RFC gives a pattern the meaning XML Schema gives its regular expressions, and
  XML Schema makes a range whose start is above its end invalid and defines a quantifier `{n,m}`
  only where `n` is at most `m`.
- **The categories are the 36 names the RFC's grammar lists**, case-sensitive: `L`, `M`, `N`, `P`,
  `Z`, `S`, `C` and their two-letter subcategories, except `Cs`, which the RFC does not admit.
- **Matching is whole-string.** The RFC defines one operation, whether a whole string matches a
  pattern, so a pattern is never searched for within the input, and `^` and `$` are ordinary
  characters.
- **`.` matches any character except a line feed and a carriage return.**
- **Matching is by Unicode scalar value**, which is what a Rust `char` is, so `.` matches one
  supplementary character.
- **An input that holds no scalar values matches nothing.** A Rust `&str` cannot hold a lone
  surrogate, and `matches_bytes` takes bytes that are no UTF-8 for text that has none: it answers
  `false`, whatever the pattern, and asks the source of categories nothing.
- **The grammar's limits are the project's**: groups nest at most 1,000 deep, a quantity is at most
  2,147,483,647, and a pattern expands to at most 200,000 instructions (below).

The project's conformance suite, kept at the hub, holds 16,605 cases. This library runs 13,288 and
passes them all. It skips the 3,317 whose pattern or input is an array of code points, which holds a
lone surrogate: the suite lets a port whose strings cannot hold one skip those, and no other. The
tests assert both counts.

## Unicode general categories

`\p{Name}` matches a character in the category, `\P{Name}` one outside it, and either may stand in
a class. These are the 36 names admitted. A one-letter group covers the subcategories it lists.

| Name | Covers |
|---|---|
| `L` | `Lu` `Ll` `Lt` `Lm` `Lo` |
| `M` | `Mn` `Mc` `Me` |
| `N` | `Nd` `Nl` `No` |
| `P` | `Pc` `Pd` `Ps` `Pe` `Pi` `Pf` `Po` |
| `Z` | `Zs` `Zl` `Zp` |
| `S` | `Sm` `Sc` `Sk` `So` |
| `C` | `Cc` `Cf` `Cn` `Co` |

The 29 two-letter names are the variants of `GeneralCategory`. `Cs` (Surrogate) is not admitted:
RFC 9485's character ranges leave the surrogates out, and a `char` is never one. So `C` covers
`Cc`, `Cf`, `Cn` and `Co`, and no `\p{..}` or `\P{..}` meets a surrogate. Nor is `LC` admitted. Any
other name, a script such as `\p{Greek}` included, is refused.

## The Unicode version and its table

Rust's standard library has no general category. This library carries a table of its own, made from
`DerivedGeneralCategory.txt` of **Unicode 18.0.0**, and answers `\p{..}` from it unless the caller
passes a source. The version is a public constant:

```rust
assert_eq!(ltr8_iregex::UNICODE_VERSION, "18.0.0");
```

- **The table is 4,201 runs of code points, 16,804 bytes.** Each run is a `u32`: the first code
  point shifted left by five, or-ed with its category. A lookup is a binary search.
- **It is made by a script that is kept here.** `scripts/generate-categories.py` reads the data file
  from the hub of [ltr8-unicode-identifier](https://github.com/ltr8-io/ltr8-unicode-identifier) at
  the commit `scripts/fetch-references.sh` pins, checks its SHA-256, and writes `src/table.rs`. CI
  runs it with `--check`, so that the committed table is what the script makes.
- **It is held to the data.** A test reads the data file with a reader of its own and checks every
  scalar value, and another checks every code point of the conformance suite's stable set, the code
  points on which every host the project's ports run on agrees, against the category the set
  states. None differs.
- **It moves with the library, and not with the Rust.** A pattern is judged by 18.0.0 on every
  Rust. A version of the library for a later Unicode gives some code points another category: one
  assigned since is `Cn` in this one. Where two programs must agree on a pattern that holds
  `\p{..}`, run them on one version of the library, or give both the same source.
- **Its terms travel with it.** The Unicode data files are under the Unicode License V3.
  `LICENSE-unicode.txt` is its notice, in the repository and in the package, and `NOTICE` says so.
- **It is private.** It may move to a library of its own later, and no signature names it.

### Supplying the categories

`IRegex::parse_with(pattern, source)` and `IRegexParser::builder().general_category(source)` take
a function or closure `Fn(char) -> GeneralCategory + Send + Sync + 'static`. A function, a boxed
closure (`Box<dyn Fn(char) -> GeneralCategory + Send + Sync>`) and a reference to one are sources
already, and a closure that captures an `Arc` shares what the `Arc` holds.

```rust
use ltr8_iregex::{GeneralCategory, IRegex};

// Unicode 3.2 knew no U+0237, so a source from then calls it unassigned.
let old = |c: char| match c {
    '\u{237}' => GeneralCategory::Cn,
    c if c.is_ascii_lowercase() => GeneralCategory::Ll,
    _ => GeneralCategory::Cn,
};
let letter = IRegex::parse_with(r"\p{L}", old).unwrap();
assert!(letter.matches("a"));
assert!(!letter.matches("\u{237}"));
assert!(IRegex::parse(r"\p{L}").unwrap().matches("\u{237}")); // the library's own table
```

A source of state that two parsers, or a parser and the rest of a program, share is an `Arc`
captured by a closure for each:

```rust
use std::sync::Arc;
use ltr8_iregex::{GeneralCategory, IRegexParser};

struct Table(Vec<GeneralCategory>);
let table = Arc::new(Table(vec![GeneralCategory::Lu; 128]));
let at = |table: &Table, c: char| table.0.get(c as usize).copied().unwrap_or(GeneralCategory::Cn);
let (for_a, for_b) = (Arc::clone(&table), table);
let a = IRegexParser::builder().general_category(move |c| at(&for_a, c)).build().unwrap();
let b = IRegexParser::builder().general_category(move |c| at(&for_b, c)).build().unwrap();
assert!(a.parse(r"\p{Lu}+").unwrap().matches("ABC"));
assert!(b.parse(r"\p{Lu}+").unwrap().matches("ABC"));
```

- **The answer is a `GeneralCategory`, and it cannot be wrong.** The enum has the 29 categories a
  scalar value can have and no `Cs`, so a source that answers a surrogate's category, or a string
  that is no category, or a group such as `L`, does not compile. A `char` is never a surrogate, so
  the source is never asked about one.
- It is asked only while matching, only when a `\p{..}` or `\P{..}`, alone or in a class, is tested
  against a character of the input, and perhaps more than once for one character, in no set order.
  A pattern with no category escape never asks it.
- It must be pure, total and safe to call from any thread a pattern is shared with, so it is
  `Send + Sync`. A source that panics makes `matches` panic, and the library does not catch it. The
  next match of the pattern is right: a match keeps nothing in the pattern.

## Rules a newcomer meets

- **Parse once, match many.** `parse` validates the pattern and compiles it to an automaton that
  every `matches` reuses. An `IRegex` holds nothing a match changes.
- **Errors come only from parsing.** `matches` returns a `bool` and never an error.
- **`position` is an index of code points into the pattern, and no offset in bytes**: `"é\\d"` is
  refused at 1, though its `\` is at byte 2. It is the first code point of the construct refused:
  the `\` of an escape, the `[` of a class, the `(` of a group, the first character of a class
  range, the quantifier of a piece. A construct cut short by the end of the pattern is reported at
  its start.
- **A refusal's message can be logged whatever the pattern.** It quotes the pattern as every ltr8
  library quotes a text it refused, by ltr8-unicode-units, in double quotes. Of a pattern longer
  than 40 code points it quotes the 40 around the position refused, from `max(0, min(position - 20,
  length - 40))`, and writes `...` inside the quotes at each end that is cut. A refusal for the
  length quotes the first 40. Every control character, `"`, U+2028, U+2029 and invisible character,
  the bidirectional controls among them, is written `\uXXXX`, or `\u{XXXXX}` beyond the Basic
  Multilingual Plane, in the pattern and in the description alike, so that a pattern cannot break,
  forge or reorder a line of a log. One rule is this library's own: a backslash is written as
  itself, and as `\u005C` only where a `u` follows, since an I-Regexp has no `\u` escape and every
  `\u` in a message is the quotation's. `\d` is refused as `'\d' is not a valid I-Regexp escape (at
  position 0 in "\d")`, and `\u` as `'\u005Cu' is not a valid I-Regexp escape (at position 0 in
  "\u005Cu")`. `pattern()` is the pattern exactly as passed. Placing the window counts the pattern's
  code points once, about 0.8 nanoseconds an octet: 17 microseconds for a fault in the middle of
  8,192 code points of mixed width. A message is 141 to 145 octets for a window of ordinary text and
  a short description, and 391 for a window of 40 code points of U+E0020, each written as
  `\u{E0020}`, which is near the most a window makes.
- **A pattern that expands too far is refused at parse.** A bounded quantifier is compiled by
  repeating its atom, and the automaton may hold at most 200,000 instructions, the final accepting
  one included; RFC 9485 allows an implementation to limit bounded quantifiers. A character, `.`, a
  class or a category escape is one instruction, so `a{199999}` is the longest run of one
  character, and `a{200000}`, `a{0,1000000}` and `(a{1000}){1000}` are refused ("pattern expands to
  too many states to compile") at the quantifier whose repetition crosses the limit. An `x+` is an
  `x` and an `x*`, so it copies its atom. What each construct costs, in what order, and where a
  refusal is placed are the suite's README's, in
  [The size of a pattern](https://github.com/ltr8-io/ltr8-iregex/blob/main/conformance/cases/README.md#the-size-of-a-pattern).
  The limit is fixed, and a quantity above 2,147,483,647 is refused too.
- **A pattern that nests too deeply is refused at parse.** Groups nest at most 1,000 deep; a deeper
  pattern is refused ("groups are nested too deeply") at the `(` that passes the limit. Nothing the
  library does recurses over a pattern, so a short stack is enough for any: the tests run it on
  96 KiB.
- **Matching is linear in the input, at a cost per character that the expansion limit bounds.**
  There is no backtracking: each character takes one step through the live states, each of the
  automaton's instructions visited at most once, so no pattern makes matching worse than linear.
  But a character may take a step through all 200,000 instructions. On one development machine in a
  release build, `(a?){99999}` took about half a millisecond for each character of input, and
  `[A-Z]{3}-[0-9]{4}` matched `ABC-1234` in about 0.11 microseconds. The figures are indicative. A
  program that takes both patterns and inputs from untrusted sources bounds the length of the
  input too.
- **A match holds memory in line with the pattern and not the input.** It allocates a mark for each
  instruction and three lists that the program's length bounds, whatever the length of the input,
  which it reads as it goes and keeps nowhere. A pattern of 200,000 instructions takes under four
  megabytes, and `(a?){99999}`, which keeps a hundred thousand states alive, took 1.8 in the tests.
- **Nothing is remembered between matches**, and a source that panicked leaves the next match
  answering correctly.
- **A pattern is `&str`, so it holds no lone surrogate**, which the grammar refuses wherever it
  would stand.

## Building

```sh
./scripts/fetch-suite.sh         # the conformance suite, at the commit SUITE_PIN names
./scripts/fetch-references.sh    # the Unicode data and the stable set the tests read
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
python3 scripts/generate-categories.py --check      # the table is what the generator makes
```

The build is for a target that has no standard library. `rustup target add thumbv7m-none-eabi`
installs it. CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest
released.

The tests include the project's conformance suite, which `scripts/fetch-suite.sh` copies from the
hub into `.suite/`, at the hub commit the file `SUITE_PIN` names. **A suite that is not fetched
fails the tests**, and is never skipped. `LTR8_IREGEX_SUITE` names another hub's `conformance/cases`
to run the tests on, as a change to the suite is tried before the pin moves.

## Issues and contributions

Every port of the project answers the same questions, and the same version number means the same
answers in each. Alike is defined by the project's conformance suite, kept at the hub: this library
passes every case of it that it runs, at the hub commit its file `SUITE_PIN` names.

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-iregex/issues), whichever port it concerns. Pull requests
are not accepted here: the ports must answer alike, so a change is made by the project across
every port at once, from an issue at the hub, which a pull request to one port cannot do. The
hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-iregex/blob/main/CONTRIBUTING.md) gives the
policy in full.

## Origin

`ltr8-iregex` was written for [TSON](https://tson.io) (Typed Schema Object Notation), whose schemas
constrain text with I-Regexp patterns. Like every port of the project, it knows nothing of TSON and
is useful without it.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](LICENSE).

The grammar is [RFC 9485](https://www.rfc-editor.org/rfc/rfc9485)'s, and the documentation of
`src/parse.rs` quotes ABNF productions from its section 3. Those productions carry the RFC's own
terms, which [NOTICE](NOTICE) holds:

> Copyright (c) 2023 IETF Trust and the persons identified as authors of the code. All rights
> reserved.
>
> Redistribution and use in source and binary forms, with or without modification, is permitted
> pursuant to, and subject to the license terms contained in, the Revised BSD License set forth in
> Section 4.c of the IETF Trust's Legal Provisions Relating to IETF Documents
> (https://trustee.ietf.org/license-info).

The table of general categories is derived from the Unicode Character Database, under the
[Unicode License V3](LICENSE-unicode.txt).
