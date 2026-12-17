# ltr8-iregex-rust — RFC 9485 I-Regexp

A Rust library, `ltr8-iregex`: `src/parse.rs` reads a pattern into a tree (`src/tree.rs`),
`src/compile.rs` compiles the tree to instructions, and `src/matcher.rs` matches whole strings
against them without backtracking. Its one dependency is ltr8-unicode-units, which counts a pattern's
code points. Never delegate to the `regex` crate or any other engine, not even for a helper
scan or to parse: they are laxer than I-Regexp.

`README.md` is the account a consumer reads. Outstanding work is the hub's issues, and this
repository keeps no list of its own.

This repository is the Rust port of the ltr8-iregex project, one library in several languages,
managed from its hub, `../ltr8-iregex` ([ltr8-io/ltr8-iregex](https://github.com/ltr8-io/ltr8-iregex)),
whose `CLAUDE.md` describes the flow across repositories. The Java, TypeScript and Python libraries
are the other ports, and every port refuses and matches alike. The hub holds what every port
shares:

- the issues, for every port: this repository takes none;
- `conformance/` — the project's conformance suite, `conformance/cases/`, which the tests here read
  at the hub commit `SUITE_PIN` names, and the differential harness that compares two ports'
  answers, `conformance/differential/`;
- `docs/differences.md` — the differences between ports that are deliberate, in one list;
- `docs/surface.md` — each public name in each language;
- `docs/adding-a-port.md` — how a port joins the project;
- `docs/releasing.md` — the rules every release keeps.

Of the project's rules, four bear on every change here:

- **No port is the reference; RFC 9485 is.** Two ports that differ are settled by reading the RFC,
  and never by what another port answers. The conformance suite finds a disagreement; it does not
  say which port is wrong.
- **A change starts from an issue at the hub**, which a commit and a pull request name as
  `Refs ltr8-io/ltr8-iregex#N` and never close: the hub closes an issue. A change of prose alone,
  the README, `CLAUDE.md` or a comment, needs no issue. Issues are off in this repository, and
  third parties cannot open pull requests here (`CONTRIBUTING.md`): a change is made in every port
  at once.
- **The ports agree on `MAJOR.MINOR`, and the patch is this port's own.** `Cargo.toml` holds the
  version last agreed for release; publishing is the owner's act (Releasing), and no version is set,
  tagged or put in a changelog heading before the owner agrees it.
- **The library's runtime dependencies are of the ltr8 family alone.** It has one,
  ltr8-unicode-units 1.0, from crates.io.

The library was written to RFC 9485 and to the hub's `conformance/cases/README.md`, which is the
contract, at the hub commit in `SUITE_PIN`. It was not written from another port's code. It follows
the layout of [ltr8-number-rust](https://github.com/ltr8-io/ltr8-number-rust), the first Rust port.
That is its history; what it answers is held to the RFC and the suite.

## ltr8-unicode-units

A pattern's length in code points is ltr8-unicode-units' (ltr8-io/ltr8-unicode-units-rust), and this
library holds no copy of it: `is_longer_than_code_points` and `is_shorter_than_code_points` judge
the length. A `&str` is a text, so no octet that is no UTF-8 reaches the length. Where the host
answers exactly, the library does not go round it: `chars()` steps the matcher. The units library
does no quoting here, since a refusal holds nothing of the pattern.

`Cargo.toml` names the dependency as `ltr8-unicode-units = "1.0"`, the released crate, and
`Cargo.lock` holds its version from the registry. A move to another major version is a change of
its own, with the tests run at the new version. The hub's differential harness builds the crate
the port names (`rust_units` in the hub's `conformance/differential/run.py`).

## Build

**This list is the CI job, in order** (`.github/workflows/ci.yml`).

```bash
./scripts/fetch-suite.sh         # the conformance suite, into .suite/, at SUITE_PIN
./scripts/fetch-references.sh    # the Unicode data and the stable set, into .references/
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi    # a target with no standard library
python3 scripts/generate-categories.py --check      # src/table.rs is what the generator makes
```

CI runs the job on Rust 1.85, the oldest `Cargo.toml` admits, and on the newest released, the jobs
named `Rust 1.85` and `Rust stable`. The toolchains come from the `rustup` on the runner, and no
action but the checkout is used. A toolchain is named on the command line to run another than the
default: `cargo +1.85 test`. `clippy` differs between the two, so both run every step.

`Cargo.lock` is committed. `scripts/fetch-suite.sh` copies the suite, from `../ltr8-iregex` when it
holds the commit and otherwise from GitHub, and **a suite that is not fetched fails the tests**, and
is never skipped. `LTR8_IREGEX_SUITE` names another hub's `conformance/cases` to run the reader on.

## Shipping a change

All work goes through a pull request: a branch off `main`, a pull request against `main`, and
nothing committed to `main` directly. `main` is protected: it requires a pull request and the checks
`Rust 1.85` and `Rust stable`. A commit to a branch waits for nothing. A pull request of code is
assessed by an agent that did not write it, and the manager merges it when the assessment is clean.

Before a pull request, run these and report the results:

1. **The CI job, every step and in its order** (Build), on both versions of Rust. Count the tests
   that ran, and the suite's cases run and skipped.
2. **A fix's test fails without the fix.** Undo the change in the working tree, run the new test,
   watch it fail, restore.
3. **Comments in every edited file say why, never what** (Conventions).
4. **`README.md` and `CHANGELOG.md` say what the library now does**, where a caller can see the
   change, with every figure in them true of the branch.
5. **Each invariant below still names the test that holds it.**
6. **A change to the surface** is a change to the hub's `docs/surface.md` too.

A commit ends with `Refs ltr8-io/ltr8-iregex#N`, where the hub has an issue, then the co-author
line. CI is matched to the head commit: `gh run list --commit "$(git rev-parse HEAD)"`.

## Releasing

A release waits for the owner's word, and publishing is the owner's own act. A published version is
permanent: crates.io makes a version public at once and holds nothing for a review, and a yank
stops new dependents and deletes nothing. So the owner approves before it is published. A minor or
major version is the project's, released in every port together under the hub's
`docs/releasing.md`; a patch is this port's alone.

1. A pull request sets `version` in `Cargo.toml` and `Cargo.lock` to the release, removes
   `publish = false`, gives `CHANGELOG.md`'s section its version and day, and takes from the README
   that nothing is released, with the `cargo add ltr8-iregex` line in its place. `homepage` is the
   port's page on the website, `https://ltr8.io/iregex/rust/`, and is already set. Once CI is green
   for its merge commit on `main`, matched by SHA, that commit is tagged `v<version>`, on the
   owner's word.
2. The owner reviews `cargo package --list`, which names the files of the archive, and the archive
   itself in `target/package/`, which `cargo package --locked` writes.
3. From the tagged commit, the owner runs `cargo publish --locked` by hand, with a token of their
   own. crates.io has no pending publisher, so the first version cannot be published by a workflow,
   and nothing but publishing takes the name.
4. Trusted publishing and a `release.yml` on a pushed tag `v*` follow for the second version, as
   the standards' `docs/port-setup.md` lists under Rust, Release.

## Conventions

- One runtime dependency, ltr8-unicode-units. Dev-dependencies are few: `serde_json` reads the
  suite.
- No unsafe code, which `Cargo.toml` forbids for the tests too, so no test counts allocations. No
  use of the standard library in `src/`, but in `#[cfg(test)]`.
- **A comment says why, never what.** Present tense, current contract: no dates, no "used to", no
  "no longer". An edit deletes the comments it makes untrue. The public surface is the one place a
  doc comment says what.
- A behaviour is pinned by a test that asserts results exactly.
- No literal control, BOM, NEL, LS or PS character in source or tests: an escape.
- Prose wraps at 100 columns, tables and URLs apart. `rustfmt` wraps no comment, so the length of
  one is checked by hand.
- No panic that a pattern or an input can reach. Outside the test modules `src/` has no `unwrap`,
  `expect` or `panic!`; the test modules unwrap freely. An index into the arena or the program is
  into what the library made itself.

## Invariants

Each is easy to break silently; the test that holds it is named.

- **Every case of the hub's suite that a `&str` can hold runs and passes**: 13,292 of 16,609, and
  the 3,317 whose pattern or input is an array of code points are skipped, which the contract allows
  for a string type that holds no lone surrogate. Both counts are asserted by family, so a change of
  the pin shows what it brings. Five of the cases run give an option below zero, which no `usize`
  holds: the case says the options make no parser, and the reader takes that for the verdict
  (`the_library_answers_every_case`). The reader fails on each fault the contract names, and a
  verdict stated wrongly fails
  (`a_suite_that_breaks_the_contract_is_a_fault`, `a_planted_wrong_answer_fails`).
- **The ports give the same reason and index for the same text.** The position is an index in code
  points, and no byte offset. The description and the message are the contract's text, built in
  `src/parse.rs`, `src/compile.rs` and `src/error.rs` (`tests/conformance`, `tests/surface.rs`).
- **A refusal holds nothing of the pattern.** A message is the description and the position, a
  length's the description alone, and no field of `SyntaxError` or `ConstraintError` holds a
  character of the pattern. A description is `&'static str` from the contract's set, so it can hold
  none (`tests/refusal.rs` reaches each `Reason` with characters planted in the pattern, and checks
  the message and `Debug`).
- **The length is judged first, in code points, by units' `is_longer_than_code_points` and
  `is_shorter_than_code_points`**, then the grammar, then the expansion limit. A pattern of a
  refused length is refused for that whatever it holds. That a text of at most the limit's octets,
  or of more than four times them, is judged unread is units' promise, and no test here holds it.
  The tests here hold the answers at each band (`tests/length.rs`;
  `a_length_is_judged_first_and_is_no_syntax_error`, the suite's `lengths` family).
- **The only dependency is ltr8-unicode-units**, which brings nothing
  (`the_library_depends_on_ltr8_unicode_units_alone`).
- **The expansion is counted as the matcher's program is built, and the refusal is at the
  instruction that passes 200,000**, its position that of the atom, the `|` or the quantifier it
  belongs to. `sizes` and `emit` in `src/compile.rs` count alike (the suite's `limits` family; the
  debug assertion in `emit`). A copy of an atom is made by moving the first copy's instructions, and
  one of an atom that emits nothing adds nothing, so building costs the tree and the instructions
  and never a quantity (`a_program_at_the_limit_is_built_matched_and_dropped_on_a_small_stack`).
- **Nothing recurses over the pattern or the tree.** The reader keeps its open groups on a list,
  the tree is an arena whose nodes come after their children, and `sizes`, `crossing` and `emit`
  iterate. Dropping the tree drops a `Vec`. The tests run each on a 96 KiB stack
  (`tests/resources.rs`).
- **Matching is linear in the input, with no backtracking**, and the work is counted, not timed: at
  most twice the program's length for each character
  (`a_match_takes_at_most_the_program_for_each_character`,
  `a_pattern_that_backtracks_badly_does_not`,
  `the_work_of_a_character_is_the_same_whatever_the_length`).
- **A match holds memory in line with the program and none with the input**: the marks and three
  lists, which the program bounds
  (`a_match_holds_memory_in_line_with_the_pattern_and_not_the_input`, which reads the matcher's own
  buffers, since a counting allocator is unsafe code).
- **The library agrees with a matcher written in the test**, over 20,000 random patterns, each tried
  on twelve inputs, and no text panics (`tests/random.rs`).
- **`\p{..}` is answered by the table of `src/table.rs`, Unicode 18.0.0, unless the caller passes a
  source.** The table is what `scripts/generate-categories.py` makes from the pinned data (CI runs
  it with `--check`), holds the category of every scalar value that the data file does, and every
  code point of the suite's stable set has its stated category
  (`the_table_is_the_unicode_data_for_every_scalar_value`,
  `every_code_point_of_the_suites_stable_set_has_its_stated_category`). The table has no `Cs`: the
  surrogates are `Cn` in it, and a `char` is never one. It is private, so that it can move.
- **The licence of the Unicode data travels with the crate**: `LICENSE-unicode.txt` is the data
  files' `license.txt` byte for byte, is in `include`, and `NOTICE` names it
  (`the_licence_the_crate_carries_is_the_data_files`).
- **A source is a function to a `GeneralCategory`**, which has no `Cs` and no group, so a bad answer
  is not written. There is no trait: a boxed closure and a reference are sources already
  (`a_source_may_be_any_function_a_boxed_closure_or_a_reference`). It is asked only while matching,
  and only when a category test is reached, and a pattern with none never asks it
  (`a_source_is_asked_only_while_matching_and_only_when_a_test_needs_it`). Its questions come in the
  order every port keeps, branch after branch of a `Split`
  (`the_order_of_a_sources_questions_is_the_order_of_the_program`).
- **Two patterns are equal where their texts are and they share a source**: the library's table,
  or one parser's, which its patterns and its clones' share. Two parsers given a source each make
  unequal patterns, even from one function
  (`patterns_of_one_parser_are_equal_where_their_texts_are_and_those_of_two_are_not`).
- **Bytes that are no UTF-8 match nothing**, and are judged before the source is asked anything
  (`bytes_that_are_no_utf8_match_nothing`).
- **`IRegex`, `IRegexParser` and the errors are `Send` and `Sync`**, immutable, and `matches` keeps
  nothing (`the_types_are_send_and_sync`, `one_pattern_is_shared_between_threads`). `IRegex` and
  `IRegexParser` are `UnwindSafe` and `RefUnwindSafe` on the word of `Source` in `src/category.rs`,
  which a source that panics does not break (`a_panicking_source_leaves_the_next_match_right`).
- **`IRegexParserError` shows its inner error through `Display` and so has no `source()`**, or a
  chain would print it twice (`a_syntax_error_says_what_where_and_of_which_pattern`).
- **The expansion limit is refused where the hub states**: `(a{150000}){2}` at 11, `a{199999}b*` at
  10 (`the_expansion_is_refused_at_the_position_the_hub_states`).
- **The errors and the enums that may gain a member are `#[non_exhaustive]`**: `IRegexParserError`,
  `Reason`, `Constraint`, `Limit` and `BuildError`. `GeneralCategory` is not: the 29 are the RFC's
  grammar and Unicode's general category, and a `match` over them needs no arm for the rest.
