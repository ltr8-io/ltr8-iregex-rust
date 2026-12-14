use alloc::sync::Arc;
use core::fmt;

/// A Unicode general category that a scalar value can have: the 29 that RFC 9485 names, which are
/// all of Unicode's but `Cs`, the category of the surrogates.
///
/// A [`GeneralCategorySource`] answers with one of these, so that it cannot answer with a
/// surrogate's category, or with a string that names no category: neither can be written.
///
/// The variants are the two-letter aliases of the Unicode Character Database. The list is the
/// RFC's and Unicode's own, which add no category to the general category, so the enum is not
/// `#[non_exhaustive]` and a `match` over it needs no arm for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum GeneralCategory {
    /// Uppercase_Letter.
    Lu,
    /// Lowercase_Letter.
    Ll,
    /// Titlecase_Letter.
    Lt,
    /// Modifier_Letter.
    Lm,
    /// Other_Letter.
    Lo,
    /// Nonspacing_Mark.
    Mn,
    /// Spacing_Mark.
    Mc,
    /// Enclosing_Mark.
    Me,
    /// Decimal_Number.
    Nd,
    /// Letter_Number.
    Nl,
    /// Other_Number.
    No,
    /// Connector_Punctuation.
    Pc,
    /// Dash_Punctuation.
    Pd,
    /// Open_Punctuation.
    Ps,
    /// Close_Punctuation.
    Pe,
    /// Initial_Punctuation.
    Pi,
    /// Final_Punctuation.
    Pf,
    /// Other_Punctuation.
    Po,
    /// Space_Separator.
    Zs,
    /// Line_Separator.
    Zl,
    /// Paragraph_Separator.
    Zp,
    /// Math_Symbol.
    Sm,
    /// Currency_Symbol.
    Sc,
    /// Modifier_Symbol.
    Sk,
    /// Other_Symbol.
    So,
    /// Control.
    Cc,
    /// Format.
    Cf,
    /// Unassigned.
    Cn,
    /// Private_Use.
    Co,
}

impl GeneralCategory {
    /// Every category, in the order of the hub's conformance suite, which is the order of the
    /// variants. The generated table indexes this array.
    pub(crate) const ALL: [Self; 29] = {
        use GeneralCategory::*;
        [
            Lu, Ll, Lt, Lm, Lo, Mn, Mc, Me, Nd, Nl, No, Pc, Pd, Ps, Pe, Pi, Pf, Po, Zs, Zl, Zp, Sm,
            Sc, Sk, So, Cc, Cf, Cn, Co,
        ]
    };

    /// The two-letter alias, as the Unicode Character Database writes it: `"Lu"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        const NAMES: [&str; 29] = [
            "Lu", "Ll", "Lt", "Lm", "Lo", "Mn", "Mc", "Me", "Nd", "Nl", "No", "Pc", "Pd", "Ps",
            "Pe", "Pi", "Pf", "Po", "Zs", "Zl", "Zp", "Sm", "Sc", "Sk", "So", "Cc", "Cf", "Cn",
            "Co",
        ];
        NAMES[self as usize]
    }

    /// The bit of this category in a set of categories.
    pub(crate) const fn bit(self) -> u32 {
        1 << self as u32
    }
}

impl fmt::Display for GeneralCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What answers a code point's general category while a pattern is matched, in place of the
/// library's own table: `\p{Lu}` and `\P{Lu}`, alone or in a class, ask it.
///
/// A function or a closure from a [`char`] to a [`GeneralCategory`] is one, so a caller who needs
/// two programs to agree on one Unicode version passes both the same:
///
/// ```
/// use ltr8_iregex::{GeneralCategory, IRegex};
///
/// let digits_are_letters = |c: char| {
///     if c.is_ascii_digit() { GeneralCategory::Lu } else { GeneralCategory::Cn }
/// };
/// let regex = IRegex::parse_with(r"\p{Lu}+", digits_are_letters)?;
/// assert!(regex.matches("2026"));
/// # Ok::<(), ltr8_iregex::IRegexError>(())
/// ```
///
/// The source is asked only while matching, and about a [`char`], which is never a surrogate. It
/// may be asked more than once for one character, and in no set order. It must be pure and total,
/// and it is shared between threads that share the pattern. A source that panics makes `matches`
/// panic: that is the source's, and the library does not catch it.
pub trait GeneralCategorySource: Send + Sync {
    /// The general category of `c`.
    fn general_category(&self, c: char) -> GeneralCategory;
}

impl<F> GeneralCategorySource for F
where
    F: Fn(char) -> GeneralCategory + Send + Sync,
{
    fn general_category(&self, c: char) -> GeneralCategory {
        self(c)
    }
}

impl<S: GeneralCategorySource + ?Sized> GeneralCategorySource for Arc<S> {
    fn general_category(&self, c: char) -> GeneralCategory {
        (**self).general_category(c)
    }
}

/// The category of `c` in the library's own table, of [`UNICODE_VERSION`](crate::UNICODE_VERSION).
pub(crate) fn of(c: char) -> GeneralCategory {
    let code_point = c as u32;
    // The first run starts at U+0000, so at least one run starts at or before any code point.
    let at = crate::table::RUNS.partition_point(|&run| run >> 5 <= code_point);
    GeneralCategory::ALL[(crate::table::RUNS[at - 1] & 31) as usize]
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;
    use std::path::{Path, PathBuf};
    use std::{fs, println};

    use super::{GeneralCategory, of};
    use crate::table;

    fn references(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(".references")
            .join(path)
    }

    fn read(path: &str) -> String {
        let file = references(path);
        fs::read_to_string(&file).unwrap_or_else(|_| {
            panic!(
                "{} is not there: run scripts/fetch-references.sh",
                file.display()
            )
        })
    }

    fn category(name: &str) -> GeneralCategory {
        GeneralCategory::ALL
            .iter()
            .copied()
            .find(|category| category.as_str() == name)
            .unwrap_or_else(|| panic!("{name} is no category of a scalar value"))
    }

    /// The table is held to the data file by a reader that shares nothing with the script that
    /// makes it: every scalar value has the category the file gives it.
    #[test]
    fn the_table_is_the_unicode_data_for_every_scalar_value() {
        let text = read("ltr8-unicode-identifier/ucd/18.0.0/DerivedGeneralCategory.txt");
        assert!(text.starts_with("# DerivedGeneralCategory-18.0.0.txt"));
        let mut given: Vec<Option<&str>> = alloc::vec![None; 0x11_0000];
        for line in text
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        {
            let (range, rest) = line.split_once(';').expect("a range and a category");
            let name = rest.split('#').next().expect("a category").trim();
            let (first, last) = range
                .trim()
                .split_once("..")
                .unwrap_or((range.trim(), range.trim()));
            let first = usize::from_str_radix(first, 16).expect("a code point");
            let last = usize::from_str_radix(last, 16).expect("a code point");
            for slot in &mut given[first..=last] {
                assert!(slot.is_none(), "{line} repeats a code point");
                *slot = Some(name);
            }
        }
        let mut checked = 0;
        for (code_point, name) in given.iter().enumerate() {
            let name = name.unwrap_or_else(|| panic!("U+{code_point:04X} has no category"));
            let Some(c) = char::from_u32(code_point as u32) else {
                assert_eq!(name, "Cs", "U+{code_point:04X}");
                continue;
            };
            assert_eq!(of(c), category(name), "U+{code_point:04X}");
            checked += 1;
        }
        assert_eq!(checked, 0x11_0000 - 0x800, "every scalar value");
        assert_eq!(table::VERSION, "18.0.0");
        assert_eq!(crate::UNICODE_VERSION, "18.0.0");
    }

    /// Every code point that the suite's stable set gives a category has it in the table: the set
    /// is what every host the project's ports run on agrees on, from Unicode 14.0, so the table of
    /// 18.0 gives it too, or the set and the table differ.
    #[test]
    fn every_code_point_of_the_suites_stable_set_has_its_stated_category() {
        let text = read("ltr8-iregex/conformance/tools/stable-categories.json");
        let set: serde_json::Value = serde_json::from_str(&text).expect("the stable set");
        let runs = set["runs"].as_array().expect("runs");
        let (mut checked, mut wrong) = (0u32, Vec::new());
        for run in runs {
            let first = run[0].as_u64().expect("a first") as u32;
            let last = run[1].as_u64().expect("a last") as u32;
            let stated = category(run[2].as_str().expect("a category"));
            for code_point in first..=last {
                let c = char::from_u32(code_point).expect("a stable code point is no surrogate");
                checked += 1;
                if of(c) != stated {
                    wrong.push(format!(
                        "U+{code_point:04X}: stated {stated}, table {}",
                        of(c)
                    ));
                }
            }
        }
        println!(
            "{} runs, {checked} code points, {} differ",
            runs.len(),
            wrong.len()
        );
        assert_eq!(
            (runs.len(), checked),
            (4005, 1_083_951),
            "the set at the pinned commit"
        );
        assert!(
            wrong.is_empty(),
            "{} differ: {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(20)]
        );
    }

    #[test]
    fn the_table_is_small_and_ordered() {
        let runs = &table::RUNS;
        assert_eq!(runs[0] >> 5, 0, "the first run starts at U+0000");
        assert!(
            runs.windows(2).all(|pair| pair[0] >> 5 < pair[1] >> 5),
            "the runs are in order"
        );
        assert!(
            runs.windows(2).all(|pair| pair[0] & 31 != pair[1] & 31),
            "no run is a neighbour of one of its own category"
        );
        assert!(
            runs.iter().all(|run| (run & 31) < 29),
            "every index is a category"
        );
        // The README says 4,201 runs of four bytes: 16,804 bytes.
        assert_eq!((runs.len(), core::mem::size_of_val(runs)), (4201, 16_804));
    }

    /// The Unicode licence travels with the crate as the data files carry it.
    #[test]
    fn the_licence_the_crate_carries_is_the_data_files() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let carried = fs::read(root.join("LICENSE-unicode.txt")).expect("LICENSE-unicode.txt");
        let given =
            fs::read(references("ltr8-unicode-identifier/ucd/license.txt")).expect("license.txt");
        assert!(
            carried == given,
            "LICENSE-unicode.txt is not the data files' licence"
        );
        let manifest = fs::read_to_string(root.join("Cargo.toml")).expect("Cargo.toml");
        assert!(
            manifest.contains("\"/LICENSE-unicode.txt\""),
            "the package has the licence"
        );
        let notice = fs::read_to_string(root.join("NOTICE")).expect("NOTICE");
        assert!(notice.contains("Unicode License V3") && notice.contains("LICENSE-unicode.txt"));
    }

    #[test]
    fn a_category_is_named_by_its_two_letters() {
        for (index, category) in GeneralCategory::ALL.iter().enumerate() {
            assert_eq!(*category as usize, index);
            assert_eq!(format!("{category}"), category.as_str());
            assert_eq!(category.as_str().len(), 2);
        }
    }
}
