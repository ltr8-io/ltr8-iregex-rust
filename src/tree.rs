//! The syntax tree of a pattern, in an arena.
//!
//! A node's children come before it in the arena, so a pass over the nodes in order sees every
//! child first, and nothing walks the tree by recursion: a pattern cannot make a deep tree walk a
//! deep stack, and dropping the arena drops no tree.

use alloc::vec::Vec;

/// No node.
pub(crate) const NONE: u32 = u32::MAX;

/// What a node matches.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    /// One character.
    Char(char),
    /// `.`: any character but a line feed and a carriage return.
    Any,
    /// A class or a category escape, by its index in the table of sets.
    Set(u32),
    /// Its children, one after the other. It has none for an empty branch or group.
    Seq,
    /// Its children, which are all `Seq`, one or the other.
    Alt,
    /// Its one child, from `min` to `max` times, as many as you like with no `max`.
    Repeat { min: u32, max: Option<u32> },
}

/// A node of the tree.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Node {
    pub(crate) kind: Kind,
    /// Where the node starts in the pattern, in code points. For a `Repeat` it is the quantifier's,
    /// which the instructions of its copies and its jumps are reported at. For the branch of an
    /// `Alt`, which is a `Seq`, it is the `|` that ends the branch, and the last has none.
    pub(crate) position: u32,
    /// The node before this one among the children of its parent.
    pub(crate) previous: u32,
    /// The last child. A `Repeat` has one.
    pub(crate) last: u32,
}

/// The nodes of a pattern.
#[derive(Debug, Default)]
pub(crate) struct Tree {
    pub(crate) nodes: Vec<Node>,
}

impl Tree {
    /// Adds a node without a parent, and gives its index.
    pub(crate) fn add(&mut self, kind: Kind, position: usize, last: u32) -> u32 {
        let index = self.nodes.len() as u32;
        self.nodes.push(Node {
            kind,
            position: position as u32,
            previous: NONE,
            last,
        });
        index
    }

    pub(crate) fn node(&self, index: u32) -> &Node {
        &self.nodes[index as usize]
    }

    /// The children of a node, last first.
    pub(crate) fn children_backward(&self, parent: u32) -> Children<'_> {
        Children {
            tree: self,
            next: self.node(parent).last,
        }
    }
}

/// The children of a node, last first.
pub(crate) struct Children<'a> {
    tree: &'a Tree,
    next: u32,
}

impl Iterator for Children<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.next == NONE {
            return None;
        }
        let this = self.next;
        self.next = self.tree.node(this).previous;
        Some(this)
    }
}
