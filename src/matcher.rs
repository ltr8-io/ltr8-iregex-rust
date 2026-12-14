//! Matches a whole input against a program, by keeping every state it could be in as it reads.
//!
//! There is no backtracking: each character takes one step through the live states, each visited
//! at most once, so the work is at most the length of the program for each character. The memory
//! is in line with the program, whatever the length of the input.

use alloc::vec;
use alloc::vec::Vec;

use crate::category::SourceFn;
use crate::compile::{Inst, Program};

/// Which instructions a step has visited.
struct Marks {
    /// For each instruction, the step at which it was last visited.
    seen: Vec<u32>,
    step: u32,
}

impl Marks {
    /// Starts a step: no instruction has been visited in it.
    fn advance(&mut self) {
        self.step = self.step.wrapping_add(1);
        if self.step == 0 {
            // The counter has been round, so that an old mark could be taken for this step's.
            self.seen.fill(0);
            self.step = 1;
        }
    }

    /// Marks an instruction, and says whether it was unmarked.
    fn mark(&mut self, at: u32) -> bool {
        let seen = &mut self.seen[at as usize];
        let fresh = *seen != self.step;
        *seen = self.step;
        fresh
    }
}

/// What a match keeps, which the length of the program bounds.
struct Threads {
    marks: Marks,
    /// The instructions the closure has yet to visit.
    pending: Vec<u32>,
    /// The work done, in instructions visited.
    work: u64,
}

impl Threads {
    /// Adds to `list` every instruction that consumes a character, or accepts, that `start` can
    /// reach without consuming one, but those that this step has visited.
    fn close(&mut self, insts: &[Inst], start: u32, list: &mut Vec<u32>) {
        if self.marks.mark(start) {
            self.pending.push(start);
        }
        while let Some(at) = self.pending.pop() {
            self.work += 1;
            match insts[at as usize] {
                Inst::Jmp(target) => self.go(target),
                // The order of the visits is the order a source is asked in, which every port keeps
                // alike: the first branch is marked first, and the last is read first.
                Inst::Split(a, b) => {
                    self.go(a);
                    self.go(b);
                }
                Inst::Char(_) | Inst::Any | Inst::Set(_) | Inst::Match => list.push(at),
            }
        }
    }

    fn go(&mut self, target: u32) {
        if self.marks.mark(target) {
            self.pending.push(target);
        }
    }
}

/// What a match cost, which tests hold to what the length of the program allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cost {
    /// The instructions visited, which is what its time is in line with.
    pub(crate) work: u64,
    /// The bytes its buffers held at their greatest, which is all the memory it takes: the input is
    /// read as it is and kept nowhere.
    pub(crate) bytes: usize,
}

/// Whether the whole of `input` is in the language of `program`, and what the match cost.
pub(crate) fn run(program: &Program, source: Option<&SourceFn>, input: &str) -> (bool, Cost) {
    let insts = program.insts.as_slice();
    let mut threads = Threads {
        marks: Marks {
            seen: vec![0; insts.len()],
            step: 0,
        },
        pending: Vec::new(),
        work: 0,
    };
    let mut current: Vec<u32> = Vec::new();
    let mut next: Vec<u32> = Vec::new();
    threads.marks.advance();
    threads.close(insts, 0, &mut current);
    let cost = |threads: &Threads, current: &Vec<u32>, next: &Vec<u32>| Cost {
        work: threads.work,
        bytes: size_of::<u32>()
            * (threads.marks.seen.len()
                + threads.pending.capacity()
                + current.capacity()
                + next.capacity()),
    };
    for c in input.chars() {
        if current.is_empty() {
            return (false, cost(&threads, &current, &next));
        }
        threads.marks.advance();
        next.clear();
        for &at in &current {
            threads.work += 1;
            let consumes = match insts[at as usize] {
                Inst::Char(expected) => expected == c,
                Inst::Any => c != '\n' && c != '\r',
                Inst::Set(set) => program.sets[set as usize].contains(c, source),
                Inst::Match | Inst::Split(..) | Inst::Jmp(_) => false,
            };
            if consumes {
                threads.close(insts, at + 1, &mut next);
            }
        }
        core::mem::swap(&mut current, &mut next);
    }
    let accepted = current.iter().any(|&at| insts[at as usize] == Inst::Match);
    (accepted, cost(&threads, &current, &next))
}
