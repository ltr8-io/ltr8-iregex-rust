//! Reads the hub's conformance suite to the contract of its `conformance/cases/README.md`.
//!
//! Nothing here knows what a case asks of a regular expression: it reads files, finds each fault
//! that the contract names, and gives the cases. `main.rs` judges them.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::{Map, Value};

/// A text value: a string, or the code points of a text that holds a lone surrogate, which no `str`
/// of Rust's can hold.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Str(String),
    LoneSurrogates(Vec<u32>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
    Syntax {
        description: String,
        position: u64,
        message: String,
    },
    Constraint {
        constraint: String,
        description: String,
        message: String,
    },
    Options,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Refused(Refused),
    Accepted {
        matches: Vec<Text>,
        rejects: Vec<Text>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub id: String,
    pub family: String,
    pub pattern: Text,
    pub shared: bool,
    /// Each option the case states, as the integer it is.
    pub min_length: Option<i64>,
    pub max_length: Option<i64>,
    pub verdict: Verdict,
}

pub struct Suite {
    pub files: usize,
    pub cases: Vec<Case>,
    /// What breaks the contract, each with its file.
    pub faults: Vec<String>,
}

/// The suite to read: the directory `LTR8_IREGEX_SUITE` names, which holds a hub's
/// `conformance/cases`, or the one that `scripts/fetch-suite.sh` fetched, at the commit
/// `SUITE_PIN` names. A suite that is not there is a failure, and never a skip.
pub fn directory() -> PathBuf {
    if let Some(other) = env::var_os("LTR8_IREGEX_SUITE") {
        let cases = PathBuf::from(other);
        assert!(cases.is_dir(), "{} is not a directory", cases.display());
        return cases;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pin = fs::read_to_string(root.join("SUITE_PIN")).expect("SUITE_PIN");
    let fetched = fs::read_to_string(root.join(".suite/PIN")).unwrap_or_default();
    assert_eq!(
        fetched.trim(),
        pin.trim(),
        ".suite/ is not at the commit SUITE_PIN names: run scripts/fetch-suite.sh"
    );
    let cases = root.join(".suite/cases");
    assert!(
        cases.is_dir(),
        "{} is not there: run scripts/fetch-suite.sh",
        cases.display()
    );
    cases
}

pub fn read(directory: &Path) -> Suite {
    let mut suite = Suite {
        files: 0,
        cases: Vec::new(),
        faults: Vec::new(),
    };
    let mut names: Vec<(String, PathBuf)> = fs::read_dir(directory)
        .expect("the suite's directory")
        .map(|entry| entry.expect("an entry of the suite"))
        // The name is matched as it is, in case: `.JSON` is no part of the suite.
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            name.ends_with(".json").then(|| (name, entry.path()))
        })
        .collect();
    names.sort();
    let mut ids = BTreeSet::new();
    for (name, path) in names {
        suite.files += 1;
        if let Err(fault) = read_file(&name, &path, &mut ids, &mut suite.cases) {
            suite.faults.push(format!("{name}: {fault}"));
        }
    }
    if suite.files == 0 {
        suite.faults.push("the suite holds no file".into());
    } else if suite.cases.is_empty() {
        suite.faults.push("the suite holds no case".into());
    }
    suite
}

fn read_file(
    name: &str,
    path: &Path,
    ids: &mut BTreeSet<String>,
    cases: &mut Vec<Case>,
) -> Result<(), String> {
    if !fs::symlink_metadata(path).is_ok_and(|found| found.is_file()) {
        return Err("is no regular file".into());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    if !bytes
        .iter()
        .all(|&byte| byte == b'\n' || (b' '..=b'~').contains(&byte))
    {
        return Err("holds a byte that is neither printable ASCII nor a line feed".into());
    }
    let mut file = object(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)?;
    let family = string(take(&mut file, "family")?)?;
    if name.strip_suffix(".json") != Some(&family) {
        return Err(format!("is of the family {family}"));
    }
    string(take(&mut file, "about")?)?;
    let Value::Array(stated) = take(&mut file, "cases")? else {
        return Err("`cases` is no array".into());
    };
    nothing_left(&file)?;
    for (at, case) in stated.into_iter().enumerate() {
        let case = read_case(&family, case).map_err(|fault| format!("case {at}: {fault}"))?;
        if !ids.insert(case.id.clone()) {
            return Err(format!("{} appears twice", case.id));
        }
        cases.push(case);
    }
    Ok(())
}

fn read_case(family: &str, case: Value) -> Result<Case, String> {
    let mut case = object(case)?;
    let id = string(take(&mut case, "id")?)?;
    let in_family = id
        .strip_prefix(family)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(is_name);
    if !in_family {
        return Err(format!("{id} is no id of the family {family}"));
    }
    let located = |fault: String| format!("{id}: {fault}");
    let pattern = text(take(&mut case, "pattern").map_err(located)?).map_err(located)?;
    let shared = match case.remove("categories") {
        None => false,
        Some(Value::String(name)) if name == "shared" => true,
        Some(other) => return Err(located(format!("`categories` is {other}"))),
    };
    let (mut min_length, mut max_length) = (None, None);
    if let Some(options) = case.remove("options") {
        let mut options = object(options).map_err(located)?;
        min_length = options
            .remove("min_length")
            .map(integer)
            .transpose()
            .map_err(located)?;
        max_length = options
            .remove("max_length")
            .map(integer)
            .transpose()
            .map_err(located)?;
        nothing_left(&options).map_err(located)?;
        if min_length.is_none() && max_length.is_none() {
            return Err(located("`options` holds no key".into()));
        }
    }
    let verdict = match (case.remove("refused"), case.remove("accepted")) {
        (Some(refused), None) => Verdict::Refused(
            read_refusal(refused, min_length.is_some() || max_length.is_some()).map_err(located)?,
        ),
        (None, Some(accepted)) => {
            let mut accepted = object(accepted).map_err(located)?;
            let matches =
                texts(take(&mut accepted, "matches").map_err(located)?).map_err(located)?;
            let rejects =
                texts(take(&mut accepted, "rejects").map_err(located)?).map_err(located)?;
            nothing_left(&accepted).map_err(located)?;
            Verdict::Accepted { matches, rejects }
        }
        _ => {
            return Err(located(
                "holds both or neither of `refused` and `accepted`".into(),
            ));
        }
    };
    nothing_left(&case).map_err(located)?;
    Ok(Case {
        id,
        family: family.to_owned(),
        pattern,
        shared,
        min_length,
        max_length,
        verdict,
    })
}

fn read_refusal(refused: Value, has_options: bool) -> Result<Refused, String> {
    let mut refused = object(refused)?;
    let refusal = if refused.contains_key("position") {
        let description = string(take(&mut refused, "description")?)?;
        let position = take(&mut refused, "position")?;
        let position = position
            .as_u64()
            .ok_or_else(|| format!("`position` is no index: {position}"))?;
        let message = string(take(&mut refused, "message")?)?;
        Refused::Syntax {
            description,
            position,
            message,
        }
    } else if refused.contains_key("constraint") {
        let constraint = string(take(&mut refused, "constraint")?)?;
        if constraint != "MIN_LENGTH" && constraint != "MAX_LENGTH" {
            return Err(format!("`constraint` is {constraint}"));
        }
        let description = string(take(&mut refused, "description")?)?;
        let message = string(take(&mut refused, "message")?)?;
        Refused::Constraint {
            constraint,
            description,
            message,
        }
    } else {
        if take(&mut refused, "options")? != Value::Bool(true) {
            return Err("`options` of a refusal is not true".into());
        }
        if !has_options {
            return Err("refuses its options and states none".into());
        }
        Refused::Options
    };
    nothing_left(&refused)?;
    Ok(refusal)
}

fn is_name(name: &str) -> bool {
    name.split('.').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn text(value: Value) -> Result<Text, String> {
    match value {
        Value::String(text) => Ok(Text::Str(text)),
        Value::Array(points) => {
            let points: Vec<u32> = points
                .iter()
                .map(|point| {
                    point
                        .as_u64()
                        .filter(|&point| point <= 0x10_FFFF)
                        .map(|point| point as u32)
                        .ok_or_else(|| format!("{point} is no code point"))
                })
                .collect::<Result<_, _>>()?;
            if !points.iter().any(|point| (0xD800..0xE000).contains(point)) {
                return Err("an array of code points holds no lone surrogate".into());
            }
            if points.windows(2).any(|pair| {
                (0xD800..0xDC00).contains(&pair[0]) && (0xDC00..0xE000).contains(&pair[1])
            }) {
                return Err("an array holds a high surrogate followed by a low one".into());
            }
            Ok(Text::LoneSurrogates(points))
        }
        other => Err(format!("{other} is no text value")),
    }
}

fn texts(value: Value) -> Result<Vec<Text>, String> {
    match value {
        Value::Array(values) => values.into_iter().map(text).collect(),
        other => Err(format!("{other} is no array of text values")),
    }
}

fn integer(value: Value) -> Result<i64, String> {
    value
        .as_i64()
        .filter(|number| (-(1i64 << 31)..1i64 << 31).contains(number))
        .ok_or_else(|| format!("{value} is no option"))
}

fn take(object: &mut Map<String, Value>, key: &str) -> Result<Value, String> {
    object.remove(key).ok_or(format!("has no `{key}`"))
}

fn nothing_left(object: &Map<String, Value>) -> Result<(), String> {
    match object.keys().next() {
        Some(key) => Err(format!(
            "has the key `{key}`, which the contract does not name"
        )),
        None => Ok(()),
    }
}

fn object(value: Value) -> Result<Map<String, Value>, String> {
    match value {
        Value::Object(object) => Ok(object),
        other => Err(format!("{other} is no object")),
    }
}

fn string(value: Value) -> Result<String, String> {
    match value {
        Value::String(string) => Ok(string),
        other => Err(format!("{other} is no string")),
    }
}

/// The refusals that the README's `## The limits` lists: the first cell of each row of its table
/// of limits, and none of its table of the ceilings of `max_length`, which are constraints. A
/// refusal case that states one of them passes only if the port's refusal is of its limit kind.
pub fn limits_of(contract: &str) -> BTreeSet<String> {
    let mut limits = BTreeSet::new();
    let mut in_section = false;
    let mut listing = false;
    let mut header = true;
    for line in contract.lines() {
        if line.starts_with("## ") {
            in_section = line == "## The limits";
            listing = false;
            continue;
        }
        if !in_section {
            continue;
        }
        if !line.starts_with('|') {
            listing = false;
            header = true;
            continue;
        }
        let first = line
            .trim_start_matches('|')
            .split('|')
            .next()
            .unwrap_or("")
            .trim();
        if header {
            header = false;
            listing = !first.starts_with("`max_length`");
        } else if listing && !first.starts_with('-') && !first.starts_with(':') {
            limits.insert(first.trim_matches('`').to_owned());
        }
    }
    limits
}
