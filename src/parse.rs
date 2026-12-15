//! Reads a pattern, by RFC 9485's grammar, into a tree.
//!
//! The grammar is Figure 1 of section 3 of the RFC, which `NOTICE` gives the terms of:
//!
//! ```text
//! i-regexp = branch *( "|" branch )
//! branch = *piece
//! piece = atom [ quantifier ]
//! quantifier = ( "*" / "+" / "?" ) / range-quantifier
//! range-quantifier = "{" QuantExact [ "," [ QuantExact ] ] "}"
//! QuantExact = 1*%x30-39 ; '0'-'9'
//!
//! atom = NormalChar / charClass / ( "(" i-regexp ")" )
//! NormalChar = ( %x00-27 / "," / "-" / %x2F-3E ; '/'-'>'
//!  / %x40-5A ; '@'-'Z'
//!  / %x5E-7A ; '^'-'z'
//!  / %x7E-D7FF ; skip surrogate code points
//!  / %xE000-10FFFF )
//! charClass = "." / SingleCharEsc / charClassEsc / charClassExpr
//! SingleCharEsc = "\" ( %x28-2B ; '('-'+'
//!  / "-" / "." / "?" / %x5B-5E ; '['-'^'
//!  / %s"n" / %s"r" / %s"t" / %x7B-7D ; '{'-'}'
//!  )
//! charClassEsc = catEsc / complEsc
//! charClassExpr = "[" [ "^" ] ( "-" / CCE1 ) *CCE1 [ "-" ] "]"
//! CCE1 = ( CCchar [ "-" CCchar ] ) / charClassEsc
//! CCchar = ( %x00-2C / %x2E-5A ; '.'-'Z'
//!  / %x5E-D7FF ; skip surrogate code points
//!  / %xE000-10FFFF ) / SingleCharEsc
//! catEsc = %s"\p{" charProp "}"
//! complEsc = %s"\P{" charProp "}"
//! charProp = IsCategory
//! IsCategory = Letters / Marks / Numbers / Punctuation / Separators /
//!     Symbols / Others
//! Letters = %s"L" [ ( %s"l" / %s"m" / %s"o" / %s"t" / %s"u" ) ]
//! Marks = %s"M" [ ( %s"c" / %s"e" / %s"n" ) ]
//! Numbers = %s"N" [ ( %s"d" / %s"l" / %s"o" ) ]
//! Punctuation = %s"P" [ ( %x63-66 ; 'c'-'f'
//!  / %s"i" / %s"o" / %s"s" ) ]
//! Separators = %s"Z" [ ( %s"l" / %s"p" / %s"s" ) ]
//! Symbols = %s"S" [ ( %s"c" / %s"k" / %s"m" / %s"o" ) ]
//! Others = %s"C" [ ( %s"c" / %s"f" / %s"n" / %s"o" ) ]
//! ```
//!
//! The RFC adds that a class may not be `[^]`, which the grammar would read as the class of `^`.
//! XML Schema, whose subset I-Regexp is, makes a range whose start is above its end and a
//! quantifier of a least above its greatest invalid, and so does the project.
//!
//! The reader keeps its open groups on a list of its own and never calls itself, so a pattern that
//! nests deeply uses no more of the stack than one that does not. Nothing it refuses is read
//! again: it stops at the first fault, from the left.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::error::{Reason, SyntaxError};
use crate::set::{CharSet, category_bits, complement};
use crate::show;
use crate::tree::{Kind, NONE, Tree};

/// Groups may nest this deep, and no deeper.
pub(crate) const MAX_DEPTH: usize = 1000;

/// A quantity is at most this.
const MAX_QUANTITY: u64 = 2_147_483_647;

/// A pattern read: its tree, with its root, and the sets that its nodes name.
pub(crate) struct Parsed {
    pub(crate) tree: Tree,
    pub(crate) root: u32,
    pub(crate) sets: Vec<CharSet>,
}

/// A group that is open, or the pattern itself.
struct Frame {
    /// Where the `(` is, which a group left open is reported at.
    open: usize,
    /// The last item of the branch that is being read, and the items before it by `previous`.
    items: u32,
    /// The last branch finished, and the branches before it by `previous`.
    branches: u32,
    branch_count: usize,
}

impl Frame {
    const fn new(open: usize) -> Self {
        Self {
            open,
            items: NONE,
            branches: NONE,
            branch_count: 0,
        }
    }
}

struct Reader<'a> {
    pattern: &'a str,
    chars: Vec<char>,
    at: usize,
    tree: Tree,
    sets: Vec<CharSet>,
}

pub(crate) fn parse(pattern: &str) -> Result<Parsed, SyntaxError> {
    let mut reader = Reader {
        pattern,
        chars: pattern.chars().collect(),
        at: 0,
        tree: Tree::default(),
        sets: Vec::new(),
    };
    let root = reader.read()?;
    Ok(Parsed {
        tree: reader.tree,
        root,
        sets: reader.sets,
    })
}

type Fault<T> = Result<T, SyntaxError>;

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.at + offset).copied()
    }

    fn fail(&self, reason: Reason, description: String, position: usize) -> SyntaxError {
        SyntaxError::new(reason, description, position, self.pattern)
    }

    /// `'c'`, the code point written as a message writes it.
    fn quoted(c: char) -> String {
        let mut text = String::from("'");
        text.push_str(&show::piece(c.encode_utf8(&mut [0; 4])));
        text.push('\'');
        text
    }

    fn read(&mut self) -> Fault<u32> {
        let mut frames: Vec<Frame> = Vec::new();
        frames.push(Frame::new(0));
        loop {
            let at = self.at;
            let Some(c) = self.peek() else {
                if frames.len() > 1 {
                    let open = frames.last().map_or(0, |frame| frame.open);
                    return Err(self.fail(Reason::UnclosedGroup, "expected ')'".into(), open));
                }
                break;
            };
            match c {
                '|' => {
                    self.at += 1;
                    if let Some(frame) = frames.last_mut() {
                        self.end_branch(frame, at);
                    }
                }
                '(' => {
                    if frames.len() > MAX_DEPTH {
                        return Err(self.fail(
                            Reason::NestedTooDeeply,
                            "groups are nested too deeply".into(),
                            at,
                        ));
                    }
                    self.at += 1;
                    frames.push(Frame::new(at));
                }
                ')' => {
                    if frames.len() == 1 {
                        return Err(self.fail(
                            Reason::UnmatchedCloseParenthesis,
                            "unexpected ')'".into(),
                            at,
                        ));
                    }
                    self.at += 1;
                    let Some(mut frame) = frames.pop() else {
                        break;
                    };
                    let group = self.end_group(&mut frame);
                    let piece = self.quantified(group)?;
                    if let Some(parent) = frames.last_mut() {
                        self.append(parent, piece);
                    }
                }
                '*' | '+' | '?' | '{' | '}' | ']' => {
                    return Err(self.fail(
                        Reason::AtomExpected,
                        format!("unexpected {} where an atom was expected", Self::quoted(c)),
                        at,
                    ));
                }
                _ => {
                    let atom = self.atom()?;
                    let piece = self.quantified(atom)?;
                    if let Some(frame) = frames.last_mut() {
                        self.append(frame, piece);
                    }
                }
            }
        }
        let Some(mut frame) = frames.pop() else {
            return Ok(NONE);
        };
        Ok(self.end_group(&mut frame))
    }

    fn append(&mut self, frame: &mut Frame, item: u32) {
        self.tree.nodes[item as usize].previous = frame.items;
        frame.items = item;
    }

    /// Ends the branch that is being read, at the `|` at `bar`, or at the end of the group.
    fn end_branch(&mut self, frame: &mut Frame, bar: usize) {
        let branch = self.tree.add(Kind::Seq, bar, frame.items);
        self.tree.nodes[branch as usize].previous = frame.branches;
        frame.branches = branch;
        frame.branch_count += 1;
        frame.items = NONE;
    }

    /// Ends the group, or the pattern, and gives its node.
    fn end_group(&mut self, frame: &mut Frame) -> u32 {
        self.end_branch(frame, frame.open);
        if frame.branch_count == 1 {
            frame.branches
        } else {
            self.tree.add(Kind::Alt, frame.open, frame.branches)
        }
    }

    /// Reads a quantifier that follows `atom`, if one does, and gives the piece.
    fn quantified(&mut self, atom: u32) -> Fault<u32> {
        let at = self.at;
        let (min, max) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => return self.quantity(atom),
            _ => return Ok(atom),
        };
        self.at += 1;
        Ok(self.tree.add(Kind::Repeat { min, max }, at, atom))
    }

    /// Reads `{n}`, `{n,}` or `{n,m}`, which starts at the `{`.
    fn quantity(&mut self, atom: u32) -> Fault<u32> {
        let start = self.at;
        self.at += 1;
        let Some(min) = self.number(start)? else {
            return Err(self.expected_quantity(start));
        };
        let max = if self.peek() == Some(',') {
            self.at += 1;
            if self.peek() == Some('}') {
                None
            } else {
                let Some(max) = self.number(start)? else {
                    return Err(self.expected_quantity(start));
                };
                if min > max {
                    return Err(self.fail(
                        Reason::QuantityOutOfOrder,
                        format!("quantifier {{{min},{max}}} is out of order"),
                        start,
                    ));
                }
                Some(max)
            }
        } else {
            Some(min)
        };
        if self.peek() != Some('}') {
            return Err(self.fail(
                Reason::QuantityCloseBraceExpected,
                "expected '}'".into(),
                start,
            ));
        }
        self.at += 1;
        Ok(self.tree.add(Kind::Repeat { min, max }, start, atom))
    }

    fn expected_quantity(&self, start: usize) -> SyntaxError {
        self.fail(
            Reason::QuantityExpected,
            "expected a decimal quantity".into(),
            start,
        )
    }

    /// Reads the digits at the cursor as a quantity, or gives none where there are no digits.
    fn number(&mut self, start: usize) -> Fault<Option<u32>> {
        let mut value: u64 = 0;
        let mut digits = 0;
        while let Some(digit) = self.peek().and_then(|c| c.to_digit(10)) {
            // Past the greatest quantity the value stops growing, and the digits are still read.
            value = (value * 10 + u64::from(digit)).min(MAX_QUANTITY + 1);
            digits += 1;
            self.at += 1;
        }
        if digits == 0 {
            return Ok(None);
        }
        if value > MAX_QUANTITY {
            return Err(self.fail(
                Reason::QuantityTooLarge,
                "quantifier is too large".into(),
                start,
            ));
        }
        Ok(Some(value as u32))
    }

    /// Reads an atom that is no group: a character, `.`, an escape or a class.
    fn atom(&mut self) -> Fault<u32> {
        let at = self.at;
        let Some(c) = self.peek() else {
            return Err(self.fail(Reason::AtomExpected, "expected an atom".into(), at));
        };
        match c {
            '.' => {
                self.at += 1;
                Ok(self.tree.add(Kind::Any, at, NONE))
            }
            '[' => self.class(),
            '\\' => self.escape(),
            _ => {
                self.at += 1;
                Ok(self.tree.add(Kind::Char(c), at, NONE))
            }
        }
    }

    fn add_set(&mut self, set: CharSet, at: usize) -> u32 {
        let index = self.sets.len() as u32;
        self.sets.push(set);
        self.tree.add(Kind::Set(index), at, NONE)
    }

    /// Reads the escape outside a class that starts at the `\`.
    fn escape(&mut self) -> Fault<u32> {
        let at = self.at;
        match self.peek_at(1) {
            None => Err(self.fail(Reason::TrailingBackslash, "trailing '\\' escape".into(), at)),
            Some('p' | 'P') => {
                let (bits, negated) = self.category()?;
                let bits = if negated { complement(bits) } else { bits };
                Ok(self.add_set(CharSet::new(Vec::new(), bits, false), at))
            }
            Some(c) => match single_escape(c) {
                Some(literal) => {
                    self.at += 2;
                    Ok(self.tree.add(Kind::Char(literal), at, NONE))
                }
                None => Err(self.invalid_escape(at, c)),
            },
        }
    }

    fn invalid_escape(&self, at: usize, c: char) -> SyntaxError {
        let mut escape = String::from("\\");
        escape.push(c);
        self.fail(
            Reason::InvalidEscape,
            format!("'{}' is not a valid I-Regexp escape", show::piece(&escape)),
            at,
        )
    }

    /// Reads `\p{..}` or `\P{..}` at the cursor, and gives its categories, and whether it is the
    /// complement.
    fn category(&mut self) -> Fault<(u32, bool)> {
        let at = self.at;
        let negated = self.peek_at(1) == Some('P');
        if self.peek_at(2) != Some('{') {
            return Err(self.fail(Reason::CategoryOpenBraceExpected, "expected '{'".into(), at));
        }
        let name_start = at + 3;
        let Some(close) = (name_start..self.chars.len()).find(|&i| self.chars[i] == '}') else {
            return Err(self.fail(
                Reason::CategoryCloseBraceExpected,
                "expected '}'".into(),
                at,
            ));
        };
        let name: String = self.chars[name_start..close].iter().collect();
        self.at = close + 1;
        match category_bits(&name) {
            Some(bits) => Ok((bits, negated)),
            None => {
                let mut shown: String = self.chars[name_start..close].iter().take(16).collect();
                if close - name_start > 16 {
                    shown.push_str("...");
                }
                let shown = show::piece(&shown);
                let letter = if negated { 'P' } else { 'p' };
                Err(self.fail(
                    Reason::UnknownCategory,
                    format!("'\\{letter}{{{shown}}}' is not a valid I-Regexp Unicode category"),
                    at,
                ))
            }
        }
    }

    /// Reads a class, which starts at the `[`.
    fn class(&mut self) -> Fault<u32> {
        let start = self.at;
        self.at += 1;
        let negated = self.peek() == Some('^');
        if negated {
            self.at += 1;
        }
        if self.peek() == Some(']') {
            return Err(self.fail(Reason::EmptyClass, "empty character class".into(), start));
        }
        let unterminated = |reader: &Self| {
            reader.fail(
                Reason::UnterminatedClass,
                "unterminated character class".into(),
                start,
            )
        };
        let mut ranges: Vec<(u32, u32)> = Vec::new();
        let mut categories = 0;
        let mut first = true;
        loop {
            let at = self.at;
            let Some(c) = self.peek() else {
                return Err(unterminated(self));
            };
            match c {
                ']' => {
                    self.at += 1;
                    break;
                }
                '-' => {
                    // A `-` is a member as the first or the last in a class, and nowhere else.
                    if !first {
                        match self.peek_at(1) {
                            Some(']') => {}
                            None => return Err(unterminated(self)),
                            Some(_) => return Err(self.class_character(at, '-')),
                        }
                    }
                    self.at += 1;
                    ranges.push((u32::from('-'), u32::from('-')));
                    first = false;
                    continue;
                }
                '[' => return Err(self.class_character(at, '[')),
                _ => {}
            }
            first = false;
            // A member: a category escape, or a character that a range may start from.
            if c == '\\' && matches!(self.peek_at(1), Some('p' | 'P')) {
                let (bits, negated) = self.category()?;
                categories |= if negated { complement(bits) } else { bits };
                continue;
            }
            let low = self.class_character_or_escape()?;
            if self.peek() == Some('-') {
                match self.peek_at(1) {
                    // A trailing `-` is a member of its own, which the next turn reads.
                    Some(']') => {
                        ranges.push((u32::from(low), u32::from(low)));
                        continue;
                    }
                    None => return Err(unterminated(self)),
                    Some(_) => {}
                }
                self.at += 1;
                let high = self.class_range_end()?;
                if low > high {
                    let mut shown = show::piece(low.encode_utf8(&mut [0; 4]));
                    shown.push('-');
                    shown.push_str(&show::piece(high.encode_utf8(&mut [0; 4])));
                    return Err(self.fail(
                        Reason::RangeOutOfOrder,
                        format!("character range '{shown}' is out of order"),
                        at,
                    ));
                }
                ranges.push((u32::from(low), u32::from(high)));
            } else {
                ranges.push((u32::from(low), u32::from(low)));
            }
        }
        Ok(self.add_set(CharSet::new(ranges, categories, negated), start))
    }

    fn class_character(&self, at: usize, c: char) -> SyntaxError {
        self.fail(
            Reason::ClassCharacter,
            format!("{} is not valid inside a character class", Self::quoted(c)),
            at,
        )
    }

    /// Reads the end of a range, which is a character or a single-character escape.
    fn class_range_end(&mut self) -> Fault<char> {
        let at = self.at;
        match self.peek() {
            None => Err(self.fail(
                Reason::UnterminatedClass,
                "unterminated character class".into(),
                at,
            )),
            Some(c @ ('-' | '[')) => Err(self.class_character(at, c)),
            Some(_) => self.class_character_or_escape(),
        }
    }

    /// Reads a character of a class, which is not `-`, `[` or `]`, or a single-character escape.
    fn class_character_or_escape(&mut self) -> Fault<char> {
        let at = self.at;
        let Some(c) = self.peek() else {
            return Err(self.fail(
                Reason::UnterminatedClass,
                "unterminated character class".into(),
                at,
            ));
        };
        if c != '\\' {
            self.at += 1;
            return Ok(c);
        }
        match self.peek_at(1) {
            None => Err(self.fail(
                Reason::TrailingBackslashInClass,
                "trailing '\\' in character class".into(),
                at,
            )),
            Some(escaped) => match single_escape(escaped) {
                Some(literal) => {
                    self.at += 2;
                    Ok(literal)
                }
                None => Err(self.invalid_escape(at, escaped)),
            },
        }
    }
}

/// The character that `\` and `c` stand for, if they are a `SingleCharEsc`.
const fn single_escape(c: char) -> Option<char> {
    match c {
        '(' | ')' | '*' | '+' | '-' | '.' | '?' | '[' | '\\' | ']' | '^' | '{' | '|' | '}' => {
            Some(c)
        }
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::Reader;

    /// A character a refusal names is written as every message writes it, though only printable
    /// ASCII reaches it today.
    #[test]
    fn a_character_a_description_names_is_escaped_as_a_message_escapes() {
        assert_eq!(Reader::quoted('*'), "'*'");
        assert_eq!(Reader::quoted('\\'), "'\\'");
        assert_eq!(Reader::quoted('"'), "'\\u0022'");
        assert_eq!(Reader::quoted('\u{0}'), "'\\u0000'");
        assert_eq!(Reader::quoted('\u{E0020}'), "'\\u{E0020}'");
    }
}
