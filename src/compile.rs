//! Turns the tree into the instructions that the matcher runs, and refuses a pattern that expands
//! past the limit.
//!
//! A bounded quantifier is compiled by repeating its atom, so a short pattern can ask for a
//! program of any size: `a{2147483647}` is twelve characters. The size of every node is worked out
//! from its children first, and nothing is built until the whole fits. Then the first copy of an
//! atom is built from the tree, and every other copy is made by moving that copy's instructions, so
//! that building costs the tree and the instructions and never the quantity: `(){2147483647}`
//! builds nothing. No step of it calls itself.

use alloc::vec::Vec;

use crate::error::{Reason, SyntaxError};
use crate::parse::Parsed;
use crate::set::CharSet;
use crate::tree::{Kind, Tree};

/// The program has at most this many instructions, the one that accepts included.
pub(crate) const MAX_INSTRUCTIONS: u64 = 200_000;

/// What the program may hold before the instruction that accepts.
const MAX_BODY: u64 = MAX_INSTRUCTIONS - 1;

/// A size past this is kept as this, which is above every size that is allowed and far below an
/// overflow.
const CAP: u64 = 1 << 40;

/// An instruction of the program. Every address is an index into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inst {
    /// Consumes this character.
    Char(char),
    /// Consumes a character that is no line feed and no carriage return.
    Any,
    /// Consumes a character of the set that has this index.
    Set(u32),
    /// Goes to both addresses.
    Split(u32, u32),
    /// Goes to the address.
    Jmp(u32),
    /// The text read so far is in the language, if it is all of the input.
    Match,
}

/// A pattern compiled.
#[derive(Debug)]
pub(crate) struct Program {
    pub(crate) insts: Vec<Inst>,
    pub(crate) sets: Vec<CharSet>,
}

/// The number of instructions each node makes, by node index.
fn sizes(tree: &Tree) -> Vec<u64> {
    let mut sizes: Vec<u64> = Vec::with_capacity(tree.nodes.len());
    for (index, node) in tree.nodes.iter().enumerate() {
        let size = match node.kind {
            Kind::Char(_) | Kind::Any | Kind::Set(_) => 1,
            Kind::Seq => tree
                .children_backward(index as u32)
                .fold(0u64, |sum, child| sum.saturating_add(sizes[child as usize])),
            Kind::Alt => {
                let (sum, count) = tree
                    .children_backward(index as u32)
                    .fold((0u64, 0u64), |(sum, count), child| {
                        (sum.saturating_add(sizes[child as usize]), count + 1)
                    });
                sum.saturating_add(2 * (count - 1))
            }
            Kind::Repeat { min, max } => repeat_size(
                sizes[node.last as usize],
                u64::from(min),
                max.map(u64::from),
            ),
        };
        sizes.push(size.min(CAP));
    }
    sizes
}

/// The instructions of a body of `body` instructions repeated `min` to `max` times: the copies it
/// must have, then for each that it may have a split and a copy, or for no `max` a loop. So `x+`
/// is `xx*`.
fn repeat_size(body: u64, min: u64, max: Option<u64>) -> u64 {
    match max {
        Some(max) => min
            .saturating_mul(body)
            .saturating_add((max - min).saturating_mul(body.saturating_add(1))),
        // The loop of no copy is the body between a split and a jump, and follows the copies.
        None => min.saturating_add(1).saturating_mul(body).saturating_add(2),
    }
}

/// Compiles a pattern that was read.
pub(crate) fn compile(parsed: Parsed, pattern: &str) -> Result<Program, SyntaxError> {
    let Parsed { tree, root, sets } = parsed;
    let sizes = sizes(&tree);
    let total = sizes[root as usize];
    if total > MAX_BODY {
        let position = crossing(&tree, &sizes, root);
        return Err(SyntaxError::new(
            Reason::TooManyStates,
            "pattern expands to too many states to compile".into(),
            position,
            pattern,
        ));
    }
    let insts = emit(&tree, &sizes, root, total);
    Ok(Program { insts, sets })
}

/// Where in the pattern the program first has more instructions than it may.
///
/// The instructions are counted in the order they are built, and the first that is past the limit
/// is the one reported, at its own position: the character of an atom, the `|` of an alternation,
/// and for a repeated atom the quantifier, whose copies are all but the first.
fn crossing(tree: &Tree, sizes: &[u64], root: u32) -> usize {
    let size = |node: u32| sizes[node as usize];
    let mut node = root;
    let mut base: u64 = 0;
    'descend: loop {
        let this = tree.node(node);
        let position = this.position as usize;
        match this.kind {
            Kind::Char(_) | Kind::Any | Kind::Set(_) => return position,
            Kind::Seq => {
                let mut children: Vec<u32> = tree.children_backward(node).collect();
                children.reverse();
                for child in children {
                    if base + size(child) > MAX_BODY {
                        node = child;
                        continue 'descend;
                    }
                    base += size(child);
                }
                return position;
            }
            Kind::Alt => {
                let mut branches: Vec<u32> = tree.children_backward(node).collect();
                branches.reverse();
                let last = branches.len() - 1;
                for (index, &branch) in branches.iter().enumerate() {
                    let bar = tree.node(branch).position as usize;
                    if index < last {
                        base += 1;
                        if base > MAX_BODY {
                            return bar;
                        }
                    }
                    if base + size(branch) > MAX_BODY {
                        node = branch;
                        continue 'descend;
                    }
                    base += size(branch);
                    if index < last {
                        base += 1;
                        if base > MAX_BODY {
                            return bar;
                        }
                    }
                }
                return position;
            }
            Kind::Repeat { min, max } => {
                let body = this.last;
                let s = size(body);
                let min = u64::from(min);
                match max.map(u64::from) {
                    None if min == 0 => {
                        if base + 1 > MAX_BODY {
                            return position;
                        }
                        if base + 1 + s > MAX_BODY {
                            node = body;
                            base += 1;
                            continue 'descend;
                        }
                        return position;
                    }
                    max => {
                        let copies = min.saturating_mul(s);
                        if base.saturating_add(copies) > MAX_BODY {
                            // `s` is above zero here, since the copies are.
                            let first_over = (MAX_BODY - base) / s;
                            if first_over == 0 {
                                node = body;
                                continue 'descend;
                            }
                            return position;
                        }
                        let after = base + copies;
                        // What follows the copies of an unbounded quantifier is a loop, whose
                        // every instruction is at the quantifier.
                        if max.is_none() {
                            return position;
                        }
                        // Each optional copy is a split and a copy of the body.
                        let fits = MAX_BODY - after;
                        let (index, offset) = (fits / (s + 1), fits % (s + 1));
                        if offset != 0 && min == 0 && index == 0 {
                            node = body;
                            base = after + 1;
                            continue 'descend;
                        }
                        return position;
                    }
                }
            }
        }
    }
}

/// What the builder is to do next.
enum Step {
    /// Build a node from the tree.
    Node(u32),
    /// Add an instruction.
    Inst(Inst),
    /// Add `count` copies of the `len` instructions from `from`.
    Copies { from: u32, len: u32, count: u64 },
    /// Add `count` times a split to `end` and a copy of the `len` instructions from `from`.
    Optionals {
        from: u32,
        len: u32,
        count: u64,
        end: u32,
    },
}

/// Adds a copy of the instructions from `from`, `len` of them, at the end of the program.
fn copy(insts: &mut Vec<Inst>, from: u32, len: u32) {
    let delta = insts.len() as u32 - from;
    for at in from..from + len {
        let moved = match insts[at as usize] {
            Inst::Split(a, b) => Inst::Split(a + delta, b + delta),
            Inst::Jmp(a) => Inst::Jmp(a + delta),
            other => other,
        };
        insts.push(moved);
    }
}

/// Builds the program for a tree that fits, `total` instructions before the one that accepts.
fn emit(tree: &Tree, sizes: &[u64], root: u32, total: u64) -> Vec<Inst> {
    let mut insts: Vec<Inst> = Vec::with_capacity(total as usize + 1);
    // Steps are pushed in the reverse of the order they are taken.
    let mut steps: Vec<Step> = Vec::new();
    steps.push(Step::Node(root));
    while let Some(step) = steps.pop() {
        match step {
            Step::Inst(inst) => insts.push(inst),
            Step::Copies { from, len, count } => {
                if len > 0 {
                    for _ in 0..count {
                        copy(&mut insts, from, len);
                    }
                }
            }
            Step::Optionals {
                from,
                len,
                count,
                end,
            } => {
                for _ in 0..count {
                    insts.push(Inst::Split(insts.len() as u32 + 1, end));
                    copy(&mut insts, from, len);
                }
            }
            Step::Node(node) => {
                let here = insts.len() as u32;
                let this = tree.node(node);
                match this.kind {
                    Kind::Char(c) => insts.push(Inst::Char(c)),
                    Kind::Any => insts.push(Inst::Any),
                    Kind::Set(set) => insts.push(Inst::Set(set)),
                    Kind::Seq => {
                        for child in tree.children_backward(node) {
                            steps.push(Step::Node(child));
                        }
                    }
                    Kind::Alt => {
                        let end = here + sizes[node as usize] as u32;
                        let mut branches = tree.children_backward(node);
                        let Some(last) = branches.next() else {
                            continue;
                        };
                        steps.push(Step::Node(last));
                        let mut next = end - sizes[last as usize] as u32;
                        for branch in branches {
                            steps.push(Step::Inst(Inst::Jmp(end)));
                            let start = next - 1 - sizes[branch as usize] as u32;
                            steps.push(Step::Node(branch));
                            steps.push(Step::Inst(Inst::Split(start, next)));
                            next = start - 1;
                        }
                    }
                    Kind::Repeat { min, max } => {
                        let body = this.last;
                        let len = sizes[body as usize] as u32;
                        let end = here + sizes[node as usize] as u32;
                        repeat(&mut steps, body, here, len, end, min, max);
                    }
                }
            }
        }
    }
    insts.push(Inst::Match);
    // The size that was judged is the size that was built, or the limit was judged wrongly.
    debug_assert_eq!(insts.len() as u64, total + 1);
    insts
}

/// Pushes the steps that build a repeated body that starts at `here`, in reverse.
fn repeat(
    steps: &mut Vec<Step>,
    body: u32,
    here: u32,
    len: u32,
    end: u32,
    min: u32,
    max: Option<u32>,
) {
    match (min, max) {
        (_, Some(0)) => {}
        (0, None) => {
            steps.push(Step::Inst(Inst::Jmp(here)));
            steps.push(Step::Node(body));
            steps.push(Step::Inst(Inst::Split(here + 1, end)));
        }
        (min, None) => {
            // The copies, and then a loop of one more.
            let split = here + min * len;
            steps.push(Step::Inst(Inst::Jmp(split)));
            steps.push(Step::Copies {
                from: here,
                len,
                count: 1,
            });
            steps.push(Step::Inst(Inst::Split(split + 1, end)));
            steps.push(Step::Copies {
                from: here,
                len,
                count: u64::from(min) - 1,
            });
            steps.push(Step::Node(body));
        }
        (0, Some(max)) => {
            steps.push(Step::Optionals {
                from: here + 1,
                len,
                count: u64::from(max) - 1,
                end,
            });
            steps.push(Step::Node(body));
            steps.push(Step::Inst(Inst::Split(here + 1, end)));
        }
        (min, Some(max)) => {
            steps.push(Step::Optionals {
                from: here,
                len,
                count: u64::from(max - min),
                end,
            });
            steps.push(Step::Copies {
                from: here,
                len,
                count: u64::from(min) - 1,
            });
            steps.push(Step::Node(body));
        }
    }
}
