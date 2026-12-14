use alloc::vec::Vec;

use crate::category::{self, GeneralCategory, GeneralCategorySource};

/// A class, or a category escape, as the characters it holds.
#[derive(Debug, Clone)]
pub(crate) struct CharSet {
    /// Sorted, disjoint and not adjacent: each a first and a last code point.
    ranges: Vec<(u32, u32)>,
    /// The categories whose every character is held, one bit each.
    categories: u32,
    /// Whether the set is the characters that it does not hold, a `[^...]`.
    negated: bool,
}

impl CharSet {
    pub(crate) fn new(mut ranges: Vec<(u32, u32)>, categories: u32, negated: bool) -> Self {
        ranges.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
        for (first, last) in ranges {
            match merged.last_mut() {
                Some(previous) if first <= previous.1.saturating_add(1) => {
                    previous.1 = previous.1.max(last);
                }
                _ => merged.push((first, last)),
            }
        }
        Self {
            ranges: merged,
            categories,
            negated,
        }
    }

    /// Whether the set holds `c`. It asks for a category once at most, and only when the ranges do
    /// not decide.
    pub(crate) fn contains(&self, c: char, source: Option<&dyn GeneralCategorySource>) -> bool {
        let code_point = c as u32;
        let at = self.ranges.partition_point(|&(_, last)| last < code_point);
        let in_ranges = self
            .ranges
            .get(at)
            .is_some_and(|&(first, _)| first <= code_point);
        let held = in_ranges || (self.categories != 0 && self.has_category(c, source));
        held != self.negated
    }

    fn has_category(&self, c: char, source: Option<&dyn GeneralCategorySource>) -> bool {
        let found = match source {
            Some(source) => source.general_category(c),
            None => category::of(c),
        };
        self.categories & found.bit() != 0
    }
}

/// The categories a `\p{..}` names, one bit each, or `None` for a name RFC 9485 does not list.
///
/// A name of one letter is every category that begins with it. `Cs` is not listed, and nor is `LC`.
pub(crate) fn category_bits(name: &str) -> Option<u32> {
    use GeneralCategory::*;
    let of = |list: &[GeneralCategory]| list.iter().fold(0, |bits, category| bits | category.bit());
    Some(match name {
        "L" => of(&[Lu, Ll, Lt, Lm, Lo]),
        "M" => of(&[Mn, Mc, Me]),
        "N" => of(&[Nd, Nl, No]),
        "P" => of(&[Pc, Pd, Ps, Pe, Pi, Pf, Po]),
        "Z" => of(&[Zs, Zl, Zp]),
        "S" => of(&[Sm, Sc, Sk, So]),
        "C" => of(&[Cc, Cf, Cn, Co]),
        two if two.len() == 2 => {
            let found = GeneralCategory::ALL
                .iter()
                .find(|category| category.as_str() == two)?;
            found.bit()
        }
        _ => return None,
    })
}

/// The categories no category of `bits` has, which is what `\P{..}` holds.
pub(crate) const fn complement(bits: u32) -> u32 {
    !bits & ((1 << 29) - 1)
}
