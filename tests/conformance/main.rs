//! Asks the library every case of the hub's conformance suite, which `suite.rs` reads.

mod suite;

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use ltr8_iregex::{
    Constraint, GeneralCategory, IRegex, IRegexParser, IRegexParserBuilder, IRegexParserError,
};
use suite::{Case, Refused, Suite, Text, Verdict};

/// What asking a case came to.
#[derive(Debug, PartialEq)]
enum Asked {
    Judged,
    /// A text that holds a lone surrogate, which no `str` of Rust's holds.
    Skipped,
    /// An option below zero, which no `usize` holds, so that no program can ask it. The case says
    /// that the options make no parser.
    Unspeakable,
}

const CATEGORIES: [GeneralCategory; 29] = {
    use GeneralCategory::*;
    [
        Lu, Ll, Lt, Lm, Lo, Mn, Mc, Me, Nd, Nl, No, Pc, Pd, Ps, Pe, Pi, Pf, Po, Zs, Zl, Zp, Sm, Sc,
        Sk, So, Cc, Cf, Cn, Co,
    ]
};

/// The suite's shared source: a category by arithmetic, the same on every host.
fn shared(c: char) -> GeneralCategory {
    let code_point = u64::from(c);
    CATEGORIES[((code_point * 7919 + code_point / 13) % 29) as usize]
}

/// How a case's pattern is read.
enum Reading {
    /// The call that takes no option and no source.
    Plain,
    Shared,
    Parser(IRegexParser),
}

/// Makes the reader of a case, or says that its options make none.
fn make(case: &Case) -> Result<Result<Reading, ltr8_iregex::BuildError>, String> {
    if case.min_length.is_none() && case.max_length.is_none() {
        return Ok(Ok(if case.shared {
            Reading::Shared
        } else {
            Reading::Plain
        }));
    }
    let mut builder: IRegexParserBuilder = IRegexParser::builder();
    for (name, option) in [
        ("min_length", case.min_length),
        ("max_length", case.max_length),
    ] {
        let Some(value) = option else { continue };
        let value = usize::try_from(value).map_err(|_| format!("{name} {value} is below zero"))?;
        builder = if name == "min_length" {
            builder.min_length(value)
        } else {
            builder.max_length(value)
        };
    }
    if case.shared {
        builder = builder.general_category(shared);
    }
    Ok(builder.build().map(Reading::Parser))
}

fn read(reading: &Reading, pattern: &str) -> Result<IRegex, IRegexParserError> {
    match reading {
        Reading::Plain => IRegex::parse(pattern),
        Reading::Shared => IRegex::parse_with(pattern, shared),
        Reading::Parser(parser) => parser.parse(pattern),
    }
}

fn is_array(text: &Text) -> bool {
    matches!(text, Text::LoneSurrogates(_))
}

fn holds_array(case: &Case) -> bool {
    is_array(&case.pattern)
        || match &case.verdict {
            Verdict::Accepted { matches, rejects } => matches.iter().chain(rejects).any(is_array),
            Verdict::Refused(_) => false,
        }
}

/// The limits that the hub's README lists, which is read once.
fn limits() -> &'static std::collections::BTreeSet<String> {
    static LIMITS: std::sync::OnceLock<std::collections::BTreeSet<String>> =
        std::sync::OnceLock::new();
    LIMITS.get_or_init(|| {
        let contract = std::fs::read_to_string(suite::directory().join("README.md"))
            .expect("the suite's README");
        suite::limits_of(&contract)
    })
}

/// The figure of the limit a description names, as the README's table states it.
fn limit_bound(description: &str) -> Result<i64, String> {
    match description {
        "pattern expands to too many states to compile" => Ok(200_000),
        "groups are nested too deeply" => Ok(1_000),
        "quantifier is too large" => Ok(2_147_483_647),
        other => Err(format!("{other} is no limit this reader knows")),
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "MIN_LENGTH",
        Constraint::MaxLength => "MAX_LENGTH",
        _ => "another constraint",
    }
}

fn differs<T: std::fmt::Debug + PartialEq>(
    what: &str,
    expected: &T,
    actual: &T,
) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err(format!("{what}: expected {expected:?}, got {actual:?}"))
    }
}

/// Holds the library to one case. Any panic of the library is the case's failure.
fn ask(case: &Case) -> Result<Asked, String> {
    if holds_array(case) {
        return Ok(Asked::Skipped);
    }
    let Text::Str(pattern) = &case.pattern else {
        return Ok(Asked::Skipped);
    };
    catch_unwind(AssertUnwindSafe(|| judge(case, pattern)))
        .unwrap_or_else(|_| Err("the library panicked".into()))
}

fn judge(case: &Case, pattern: &str) -> Result<Asked, String> {
    let reading = match make(case) {
        Ok(made) => made,
        Err(fault) => {
            return match case.verdict {
                Verdict::Refused(Refused::Options) => Ok(Asked::Unspeakable),
                _ => Err(fault),
            };
        }
    };
    if let Verdict::Refused(Refused::Options) = case.verdict {
        return match reading {
            Err(_) => Ok(Asked::Judged),
            Ok(_) => Err("the options made a parser".into()),
        };
    }
    let reading = reading.map_err(|error| format!("the options made no parser: {error}"))?;
    let outcome = read(&reading, pattern);
    match (&case.verdict, outcome) {
        (Verdict::Refused(Refused::Options), _) => Err("unreachable".into()),
        (
            Verdict::Refused(Refused::Constraint {
                constraint,
                description,
                message,
            }),
            outcome,
        ) => {
            let Err(IRegexParserError::Constraint(error)) = outcome else {
                return Err(format!("expected the constraint error, got {outcome:?}"));
            };
            differs(
                "constraint",
                &constraint.as_str(),
                &constraint_name(error.constraint()),
            )?;
            differs("description", description, &error.description())?;
            differs("message", message, &error.to_string())?;
            differs("message()", message, &error.message())?;
            Ok(Asked::Judged)
        }
        (
            Verdict::Refused(Refused::Syntax {
                description,
                position,
                message,
            }),
            outcome,
        ) => {
            // A case refused for a listed limit passes only if the refusal is of the limit kind.
            if limits().contains(description.as_str()) {
                let Err(IRegexParserError::Limit(error)) = outcome else {
                    return Err(format!("expected the limit error, got {outcome:?}"));
                };
                differs("description", description, &error.description().to_owned())?;
                differs("position", position, &(error.position() as u64))?;
                differs("bound", &limit_bound(description)?, &error.bound())?;
                differs("message", message, &error.to_string())?;
                differs("message()", message, &error.message())?;
                return Ok(Asked::Judged);
            }
            let Err(IRegexParserError::Syntax(error)) = outcome else {
                return Err(format!("expected the syntax error, got {outcome:?}"));
            };
            differs("description", description, &error.description().to_owned())?;
            differs("position", position, &(error.position() as u64))?;
            differs("message", message, &error.to_string())?;
            differs("message()", message, &error.message())?;
            Ok(Asked::Judged)
        }
        (Verdict::Accepted { matches, rejects }, outcome) => {
            let regex = outcome.map_err(|error| format!("expected it accepted, got {error}"))?;
            differs(
                "pattern()",
                &pattern.to_owned(),
                &regex.pattern().to_owned(),
            )?;
            for (texts, expected) in [(matches, true), (rejects, false)] {
                for text in texts {
                    let Text::Str(input) = text else { continue };
                    if regex.matches(input) != expected {
                        return Err(format!(
                            "{input:?} should {}match",
                            if expected { "" } else { "not " }
                        ));
                    }
                    if regex.matches_bytes(input.as_bytes()) != expected {
                        return Err(format!(
                            "{input:?} as bytes should {}match",
                            if expected { "" } else { "not " }
                        ));
                    }
                }
            }
            Ok(Asked::Judged)
        }
    }
}

/// What a run of the suite came to.
#[derive(Debug, Default)]
struct Run {
    /// Cases run, and cases failed, by family.
    run: BTreeMap<String, (usize, usize)>,
    /// Cases skipped, by family.
    skipped: BTreeMap<String, usize>,
    unspeakable: usize,
    failures: Vec<String>,
}

fn run(suite: &Suite) -> Run {
    let mut done = Run::default();
    for case in &suite.cases {
        match ask(case) {
            Ok(Asked::Skipped) => *done.skipped.entry(case.family.clone()).or_default() += 1,
            Ok(asked) => {
                done.run.entry(case.family.clone()).or_default().0 += 1;
                if asked == Asked::Unspeakable {
                    done.unspeakable += 1;
                }
            }
            Err(what) => {
                let entry = done.run.entry(case.family.clone()).or_default();
                entry.0 += 1;
                entry.1 += 1;
                done.failures.push(format!("{}: {what}", case.id));
            }
        }
    }
    done
}

#[test]
fn the_library_answers_every_case() {
    let suite = suite::read(&suite::directory());
    let done = run(&suite);
    let ran: usize = done.run.values().map(|(ran, _)| ran).sum();
    println!(
        "{} files, {} cases, {ran} run, {} passed, {} skipped for an array of code points, \
         {} faults; {} of those run give an option below zero, which a usize cannot hold",
        suite.files,
        suite.cases.len(),
        ran - done.failures.len(),
        done.skipped.values().sum::<usize>(),
        suite.faults.len(),
        done.unspeakable
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        done.failures.is_empty(),
        "{} failed: {:#?}",
        done.failures.len(),
        done.failures
    );
    // The counts are of the commit that the suite is pinned to, so that a case that is no longer
    // asked, or is skipped, is not unseen.
    if std::env::var_os("LTR8_IREGEX_SUITE").is_none() {
        let counts: Vec<(&str, usize, usize)> = EXPECTED
            .iter()
            .map(|&(family, ..)| {
                let ran = done.run.get(family).map_or(0, |&(ran, _)| ran);
                (family, ran, done.skipped.get(family).copied().unwrap_or(0))
            })
            .collect();
        assert_eq!(counts, EXPECTED);
        assert_eq!(
            done.run.len(),
            EXPECTED.len(),
            "a family that is not in EXPECTED"
        );
        assert_eq!(suite.files, 11);
        assert_eq!(suite.cases.len(), 16_609);
        assert_eq!(done.unspeakable, 5, "the cases with an option below zero");
    }
}

/// For each family at the pinned commit, the cases run and the cases skipped, which together are
/// the family's count in the suite's README. A case is skipped only for an array of code points,
/// which holds a lone surrogate, and no `str` of Rust's does.
const EXPECTED: [(&str, usize, usize); 11] = [
    ("categories-default", 176, 0),
    ("categories-shared", 363, 0),
    ("classes", 94, 0),
    ("code-points", 18, 30),
    ("corpus", 10258, 3266),
    ("grammar", 154, 0),
    ("lengths", 200, 11),
    ("limits", 465, 0),
    ("quamina", 997, 0),
    ("quantifiers", 92, 0),
    ("refusals", 475, 10),
];

/// The first case of the suite for which `pick` answers yes.
fn first(suite: &Suite, pick: impl Fn(&Case) -> bool) -> Case {
    suite
        .cases
        .iter()
        .find(|case| pick(case) && !holds_array(case))
        .cloned()
        .expect("the suite has a case of every kind")
}

/// The failures of a run of this one case.
fn failures(case: Case) -> Vec<String> {
    let done = run(&Suite {
        files: 1,
        cases: vec![case],
        faults: Vec::new(),
    });
    assert_eq!(done.run.values().map(|(ran, _)| ran).sum::<usize>(), 1);
    done.failures
}

/// A reader that passes whatever a case says is no reader: each kind of verdict, stated wrongly,
/// fails.
#[test]
fn a_planted_wrong_answer_fails() {
    let suite = suite::read(&suite::directory());
    let accepted = first(
        &suite,
        |case| matches!(&case.verdict, Verdict::Accepted { matches, rejects } if !matches.is_empty() && !rejects.is_empty()),
    );
    let syntax = first(&suite, |case| {
        matches!(case.verdict, Verdict::Refused(Refused::Syntax { .. }))
    });
    let length = first(
        &suite,
        |case| matches!(&case.verdict, Verdict::Refused(Refused::Constraint { constraint, .. }) if constraint == "MIN_LENGTH"),
    );
    let options = first(&suite, |case| {
        matches!(case.verdict, Verdict::Refused(Refused::Options))
            && case.min_length.is_none_or(|n| n >= 0)
            && case.max_length.is_none_or(|n| n >= 0)
    });
    for case in [&accepted, &syntax, &length, &options] {
        assert_eq!(
            failures(case.clone()),
            [""; 0],
            "{} is not answered as stated",
            case.id
        );
    }
    let mut planted: Vec<(&str, Case)> = Vec::new();
    let with = |case: &Case, verdict: Verdict| Case {
        verdict,
        ..case.clone()
    };
    let Verdict::Accepted { matches, rejects } = &accepted.verdict else {
        unreachable!()
    };
    planted.push((
        "a match said to be a reject",
        with(
            &accepted,
            Verdict::Accepted {
                matches: matches[1..].to_vec(),
                rejects: [rejects.clone(), matches[..1].to_vec()].concat(),
            },
        ),
    ));
    planted.push((
        "a reject said to be a match",
        with(
            &accepted,
            Verdict::Accepted {
                matches: [matches.clone(), rejects[..1].to_vec()].concat(),
                rejects: rejects[1..].to_vec(),
            },
        ),
    ));
    planted.push((
        "an accepted pattern said to be refused",
        with(&accepted, syntax.verdict.clone()),
    ));
    planted.push((
        "an accepted pattern said to be refused for its length",
        with(&accepted, length.verdict.clone()),
    ));
    let Verdict::Refused(Refused::Syntax {
        description,
        position,
        message,
    }) = &syntax.verdict
    else {
        unreachable!()
    };
    let wrong = |description: &str, position: u64, message: &str| {
        with(
            &syntax,
            Verdict::Refused(Refused::Syntax {
                description: description.to_owned(),
                position,
                message: message.to_owned(),
            }),
        )
    };
    planted.push((
        "a position one off",
        wrong(description, position + 1, message),
    ));
    planted.push((
        "a description one off",
        wrong(&format!("{description}."), *position, message),
    ));
    planted.push((
        "a message one off",
        wrong(description, *position, &format!("{message}.")),
    ));
    planted.push((
        "a refusal said to be accepted",
        with(&syntax, accepted.verdict.clone()),
    ));
    planted.push((
        "a refusal said to be for its length",
        with(&syntax, length.verdict.clone()),
    ));
    let Verdict::Refused(Refused::Constraint {
        constraint,
        description,
        message,
    }) = &length.verdict
    else {
        unreachable!()
    };
    let wrong = |constraint: &str, description: &str, message: &str| {
        with(
            &length,
            Verdict::Refused(Refused::Constraint {
                constraint: constraint.to_owned(),
                description: description.to_owned(),
                message: message.to_owned(),
            }),
        )
    };
    planted.push((
        "a constraint of the other option",
        wrong("MAX_LENGTH", description, message),
    ));
    planted.push((
        "a length description one off",
        wrong(constraint, &format!("{description}."), message),
    ));
    planted.push((
        "a length message one off",
        wrong(constraint, description, &format!("{message}.")),
    ));
    planted.push((
        "a refusal for its length said to be accepted",
        with(&length, accepted.verdict.clone()),
    ));
    planted.push((
        "a length said to be a syntax error",
        with(&length, syntax.verdict.clone()),
    ));
    planted.push((
        "options that make a parser, said to make none",
        with(&accepted, Verdict::Refused(Refused::Options)),
    ));
    planted.push((
        "options that make no parser, said to make one",
        with(&options, accepted.verdict.clone()),
    ));
    for (what, case) in planted {
        assert_eq!(failures(case).len(), 1, "the reader passed {what}");
    }
}

/// A suite that breaks the contract is a fault of the suite, and never passes unseen.
#[test]
fn a_suite_that_breaks_the_contract_is_a_fault() {
    use std::fs;
    use std::path::PathBuf;

    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("faulty-suites");
    let case = r#"{"id": "f.a", "pattern": "a", "accepted": {"matches": ["a"], "rejects": []}}"#;
    let file = |family: &str, cases: &str| {
        format!("{{\"family\": \"{family}\", \"about\": \"x\", \"cases\": [\n{cases}\n]}}\n")
    };
    type Files = Vec<(&'static str, Vec<u8>)>;
    let scenarios: Vec<(&str, Files, &str)> = vec![
        ("clean", vec![("f.json", file("f", case).into_bytes())], ""),
        (
            "no-file",
            vec![("F.JSON", file("f", case).into_bytes())],
            "the suite holds no file",
        ),
        (
            "no-case",
            vec![("f.json", file("f", "").into_bytes())],
            "the suite holds no case",
        ),
        (
            "wrong-family",
            vec![("f.json", file("g", case).into_bytes())],
            "is of the family g",
        ),
        (
            "non-ascii",
            vec![(
                "f.json",
                file(
                    "f",
                    &case.replace("[\"a\"], \"rejects", "[\"\u{e9}\"], \"rejects"),
                )
                .into_bytes(),
            )],
            "neither printable ASCII",
        ),
        (
            "unknown-key",
            vec![(
                "f.json",
                file(
                    "f",
                    &case.replace("\"pattern\"", "\"extra\": 1, \"pattern\""),
                )
                .into_bytes(),
            )],
            "the contract does not name",
        ),
        (
            "both-verdicts",
            vec![(
                "f.json",
                file(
                    "f",
                    &case.replace("}}", "}, \"refused\": {\"options\": true}}"),
                )
                .into_bytes(),
            )],
            "both or neither",
        ),
        (
            "array-without-a-lone-surrogate",
            vec![(
                "f.json",
                file(
                    "f",
                    &case.replace("\"pattern\": \"a\"", "\"pattern\": [97]"),
                )
                .into_bytes(),
            )],
            "holds no lone surrogate",
        ),
        (
            "id-of-another-family",
            vec![(
                "f.json",
                file("f", &case.replace("f.a", "g.a")).into_bytes(),
            )],
            "is no id of the family",
        ),
        (
            "repeated-id",
            vec![(
                "f.json",
                file("f", &format!("{case},\n{case}")).into_bytes(),
            )],
            "f.a appears twice",
        ),
        (
            "categories-null",
            vec![(
                "f.json",
                file(
                    "f",
                    &case.replace("\"pattern\"", "\"categories\": null, \"pattern\""),
                )
                .into_bytes(),
            )],
            "`categories` is null",
        ),
    ];
    for (name, files, fault) in scenarios {
        let directory = root.join(name);
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        for (file, bytes) in files {
            fs::write(directory.join(file), bytes).unwrap();
        }
        let suite = suite::read(&directory);
        if fault.is_empty() {
            assert!(suite.faults.is_empty(), "{name}: {:?}", suite.faults);
        } else {
            assert!(
                suite.faults.iter().any(|found| found.contains(fault)),
                "{name}: no fault holds {fault:?}: {:?}",
                suite.faults
            );
        }
    }
    // An entry named like a file that is none.
    let directory = root.join("a-directory");
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(directory.join("d.json")).unwrap();
    fs::write(directory.join("f.json"), file("f", case)).unwrap();
    let suite = suite::read(&directory);
    assert!(
        suite
            .faults
            .iter()
            .any(|found| found.contains("is no regular file")),
        "{:?}",
        suite.faults
    );
}
